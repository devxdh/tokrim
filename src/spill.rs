//! Raw output persistence and error-focused size capping (`Tier-1` and `Tier-2`).
//!
//! - **Tier-1**: When `raw >= 4 KB` and compaction saved `>= 1 KB`, `tkr` saves `raw`
//!   to a private `0600` `.raw` file so the agent can inspect trimmed details with `grep`/`head`.
//! - **Tier-2**: When `compacted > max_output_bytes` (16 KB default), `tkr` also caps
//!   the returned output around any middle-of-log error lines and prints the `.raw` path.
//!
//! Expired `.raw` files (older than 24 hours) are pruned automatically on write.

use std::cell::Cell;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

/// Default inline output byte budget for harnesses with ~24 KB truncation limits (Claude Code, Codex).
pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 16_384;

/// Tighter inline output byte budget for Antigravity (~10 KB host truncation cliff).
pub const AGY_MAX_OUTPUT_BYTES: usize = 9_216;

const MIN_CLI_MAX_OUTPUT_BYTES: usize = 1_024;

static CLI_MAX_OUTPUT_BYTES: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static SCOPED_MAX_OUTPUT_BYTES: Cell<Option<usize>> = const { Cell::new(None) };
}

/// Sets the process-wide output byte budget from `--max-bytes <n>` (values below 1 KB are ignored).
/// Explicit `TOKRIM_MAX_BYTES` env overrides still take precedence.
pub fn set_cli_max_output_bytes(bytes: usize) {
    if bytes >= MIN_CLI_MAX_OUTPUT_BYTES {
        CLI_MAX_OUTPUT_BYTES.store(bytes, Ordering::Relaxed);
    }
}

/// Runs `f` with a thread-local output byte budget override (honoring explicit `TOKRIM_MAX_BYTES`).
pub fn with_max_output_bytes<R>(budget: usize, f: impl FnOnce() -> R) -> R {
    struct ResetGuard(Option<usize>);
    impl Drop for ResetGuard {
        fn drop(&mut self) {
            SCOPED_MAX_OUTPUT_BYTES.with(|c| c.set(self.0));
        }
    }
    let prev = SCOPED_MAX_OUTPUT_BYTES.with(|c| c.replace(Some(budget)));
    let _guard = ResetGuard(prev);
    f()
}

/// Settings controlling when `tkr` writes `.raw` files and caps oversized outputs.
#[derive(Debug, Clone)]
pub struct SpillConfig {
    /// Directory where `.raw` recovery files are stored.
    pub dir: PathBuf,
    /// Minimum raw size required to trigger a Tier-1 spill.
    pub min_raw_bytes: usize,
    /// Minimum bytes saved required to trigger a Tier-1 spill.
    pub min_saved_bytes: usize,
    /// Maximum output size before Tier-2 capping triggers (override with `TOKRIM_MAX_BYTES`).
    pub max_output_bytes: usize,
    /// Age in seconds after which `.raw` files are deleted.
    pub ttl_secs: u64,
    /// When false (e.g. JSON pipelines), `output` stays pure and the pointer is returned in `pointer`.
    pub pointer_on_stdout: bool,
    /// When true, oversized outputs (> `max_output_bytes`) are sliced around errors.
    /// Set to false for JSON pipelines so `stdout` stays valid JSON.
    pub cap_utf8_on_overflow: bool,
}

/// Resolves the output byte budget: explicit `TOKRIM_MAX_BYTES` env override (floored at 1 KB),
/// then thread-local host budget (from `PostToolUse`), then `--max-bytes`, else `16_384`.
pub fn default_max_output_bytes() -> usize {
    if let Ok(v) = std::env::var("TOKRIM_MAX_BYTES")
        && let Ok(parsed) = v.parse::<usize>()
    {
        return parsed.max(MIN_CLI_MAX_OUTPUT_BYTES);
    }
    if let Some(scoped) = SCOPED_MAX_OUTPUT_BYTES.with(Cell::get) {
        return scoped;
    }
    let cli = CLI_MAX_OUTPUT_BYTES.load(Ordering::Relaxed);
    if cli > 0 {
        cli
    } else {
        DEFAULT_MAX_OUTPUT_BYTES
    }
}

impl Default for SpillConfig {
    fn default() -> Self {
        Self {
            dir: resolve_spill_dir(),
            min_raw_bytes: 4096,
            min_saved_bytes: 1024,
            max_output_bytes: default_max_output_bytes(),
            ttl_secs: 86_400,
            pointer_on_stdout: true,
            cap_utf8_on_overflow: true,
        }
    }
}

/// Result returned by [`maybe_spill`].
#[derive(Debug, Clone)]
pub struct SpillOutcome {
    /// Final bytes to write to `stdout`.
    pub output: Vec<u8>,
    /// Path to the saved `.raw` file when a spill occurred.
    pub spill_path: Option<PathBuf>,
    /// One-line recovery pointer (`[tkr: compacted ... | raw: ...]`) when a spill occurred.
    pub pointer: Option<String>,
}

/// Resolves a user-isolated ephemeral runtime directory for raw output recovery.
pub fn resolve_spill_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("TOKRIM_SPILL_DIR")
        && !custom.is_empty()
    {
        return PathBuf::from(custom);
    }
    if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR")
        && !runtime_dir.is_empty()
    {
        return PathBuf::from(runtime_dir).join("tokrim");
    }
    #[cfg(unix)]
    {
        let uid = unsafe { libc::getuid() };
        std::env::temp_dir().join(format!("tokrim-{}", uid))
    }
    #[cfg(not(unix))]
    {
        std::env::temp_dir().join("tokrim")
    }
}

/// Persists `raw` to an isolated `0600` file when significant compaction occurred
/// or when `compacted` exceeds `max_output_bytes` (Tier-2 soft cap).
pub fn maybe_spill(
    raw: &[u8],
    compacted: &[u8],
    tool: &str,
    cfg: &SpillConfig,
) -> io::Result<SpillOutcome> {
    maybe_spill_with_hint(raw, compacted, tool, cfg, false)
}

/// Like [`maybe_spill`], but when `clean_pass_hint` is `true` and zero error-like
/// lines were omitted, emits a calm passing-lines pointer instead of a large `-N lines`
/// banner so agents don't speculatively read the full `.raw` file on green test runs.
pub fn maybe_spill_with_hint(
    raw: &[u8],
    compacted: &[u8],
    tool: &str,
    cfg: &SpillConfig,
    clean_pass_hint: bool,
) -> io::Result<SpillOutcome> {
    let saved = raw.len().saturating_sub(compacted.len());
    let tier1 = raw.len() >= cfg.min_raw_bytes && saved >= cfg.min_saved_bytes;
    let tier2 = compacted.len() > cfg.max_output_bytes;

    if !tier1 && !tier2 {
        return Ok(SpillOutcome {
            output: compacted.to_vec(),
            spill_path: None,
            pointer: None,
        });
    }

    ensure_private_dir(&cfg.dir)?;
    let _ = maybe_prune_expired(&cfg.dir, cfg.ttl_secs);

    let safe_tool: String = tool
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    // Content-addressed filename: identical raw payloads share one `.raw` file and emit
    // byte-identical recovery pointers (better disk dedup and LLM prompt-cache stability).
    let hash = fnv1a_64(raw);
    let path = cfg.dir.join(format!("{safe_tool}-{hash:016x}.raw"));
    let reuse_existing = fs::symlink_metadata(&path).ok().is_some_and(|m| {
        if !m.is_file() || m.len() != raw.len() as u64 {
            return false;
        }
        // Rewrite if older than half the TTL so reused spills aren't pruned right after printing.
        let age = m
            .modified()
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .unwrap_or_default();
        age < Duration::from_secs(cfg.ttl_secs / 2)
    });
    if !reuse_existing {
        let tmp_path = cfg
            .dir
            .join(format!(".tmp-{safe_tool}-{:016x}.raw", fastrand::u64(..)));
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        opts.mode(0o600);
        let mut file = opts.open(&tmp_path)?;
        if let Err(e) = file.write_all(raw) {
            drop(file);
            let _ = fs::remove_file(&tmp_path);
            return Err(e);
        }
        drop(file);
        if let Err(e) = fs::rename(&tmp_path, &path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(e);
        }
    }

    let mut out = if tier2 && cfg.cap_utf8_on_overflow {
        // Two-regime text overflow cap: when compacted text already exceeds an inline budget
        // >= 8 KB (including Antigravity's `--max-bytes 9216`), emit a tight 6 KB error-focused
        // slice + `.raw` path instead of carrying 9-20 KB across every subsequent turn.
        let cap_budget = if cfg.max_output_bytes >= 8_192 {
            6_144
        } else {
            cfg.max_output_bytes
        };
        error_focused_cap_utf8(compacted, cap_budget)
    } else {
        compacted.to_vec()
    };

    let saved_final = raw.len().saturating_sub(out.len());
    let pct = (saved_final * 100).checked_div(raw.len()).unwrap_or(0);
    // Only attach line/error drop metadata on text pipelines; JSON compaction is structural.
    let pointer = if cfg.pointer_on_stdout && clean_pass_hint {
        let (raw_lines, raw_errs) = count_lines_and_errors(raw);
        let (out_lines, out_errs) = count_lines_and_errors(&out);
        let dropped = raw_lines.saturating_sub(out_lines);
        let unshown_errs = raw_errs.saturating_sub(out_errs);
        if dropped > 0 && unshown_errs == 0 {
            format!(
                "[tkr: {dropped} passing lines hidden | raw: {}]",
                path.display()
            )
        } else {
            let drop_summary = format_drop_summary(raw, &out);
            format!(
                "[tkr: compacted {} -> {} ({}% saved{}) | raw: {} | grep/read raw if missing]",
                fmt_bytes(raw.len()),
                fmt_bytes(out.len()),
                pct,
                drop_summary,
                path.display()
            )
        }
    } else {
        let drop_summary = if cfg.pointer_on_stdout {
            format_drop_summary(raw, &out)
        } else {
            String::new()
        };
        format!(
            "[tkr: compacted {} -> {} ({}% saved{}) | raw: {} | grep/read raw if missing]",
            fmt_bytes(raw.len()),
            fmt_bytes(out.len()),
            pct,
            drop_summary,
            path.display()
        )
    };
    if cfg.pointer_on_stdout {
        if !out.ends_with(b"\n") {
            out.push(b'\n');
        }
        out.extend_from_slice(pointer.as_bytes());
        out.push(b'\n');
    }

    Ok(SpillOutcome {
        output: out,
        spill_path: Some(path),
        pointer: Some(pointer),
    })
}

/// Throttles `prune_expired` to run at most once per hour per spill directory.
fn maybe_prune_expired(dir: &Path, ttl_secs: u64) -> io::Result<usize> {
    let marker = dir.join(".last_prune");
    let now = SystemTime::now();
    if let Ok(meta) = fs::metadata(&marker)
        && let Ok(modified) = meta.modified()
        && now.duration_since(modified).unwrap_or_default() < Duration::from_secs(3_600)
    {
        return Ok(0);
    }
    let _ = fs::write(&marker, b"");
    prune_expired(dir, ttl_secs)
}

/// Removes `.raw` files in `dir` older than `ttl_secs`.
pub fn prune_expired(dir: &Path, ttl_secs: u64) -> io::Result<usize> {
    if !dir.exists() {
        return Ok(0);
    }
    let now = SystemTime::now();
    let ttl = Duration::from_secs(ttl_secs);
    let mut removed = 0;

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("raw") {
            continue;
        }
        if let Ok(meta) = entry.metadata()
            && let Ok(modified) = meta.modified()
            && now.duration_since(modified).unwrap_or_default() >= ttl
            && fs::remove_file(&path).is_ok()
        {
            removed += 1;
        }
    }
    Ok(removed)
}

/// Creates `dir` recursively with `0700` permissions on Unix and rejects symlinks
/// or directories owned by another user.
pub(crate) fn ensure_private_dir(dir: &Path) -> io::Result<()> {
    if let Ok(meta) = fs::symlink_metadata(dir) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!("spill path '{}' is not a real directory", dir.display()),
                ));
            }
            let uid = unsafe { libc::getuid() };
            if meta.uid() != uid {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!(
                        "spill directory '{}' is not owned by current user",
                        dir.display()
                    ),
                ));
            }
        }
        #[cfg(not(unix))]
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("spill path '{}' is not a real directory", dir.display()),
            ));
        }
        return Ok(());
    }
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    builder.mode(0o700);
    builder.create(dir)?;
    Ok(())
}

/// Atomically writes `bytes` to `path` with `0600` permissions on Unix inside an existing dir.
pub(crate) fn write_private_file_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(dir) = parent {
        ensure_private_dir(dir)?;
    }
    let tmp_name = format!(
        ".{}.tmp.{:016x}",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("tokrim"),
        fastrand::u64(..)
    );
    let tmp_path = path.with_file_name(tmp_name);
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(&tmp_path)?;
    if let Err(err) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    drop(file);
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
}

/// Caps oversized outputs at `max_bytes` while prioritizing distinct failure/error
/// clusters across the log (instead of only the first matching line) so later CI
/// failures aren't silently sliced out.
pub fn error_focused_cap_utf8(bytes: &[u8], max_bytes: usize) -> Vec<u8> {
    if bytes.len() <= max_bytes {
        return bytes.to_vec();
    }
    let text = String::from_utf8_lossy(bytes);
    let lines: Vec<&str> = text.lines().collect();

    let head_budget = max_bytes / 4;
    let err_budget = max_bytes / 2;
    let tail_budget = max_bytes.saturating_sub(head_budget + err_budget);

    let head_end = floor_char_boundary(&text, head_budget);
    let tail_start = ceil_char_boundary(&text, text.len().saturating_sub(tail_budget));

    // Map each line to its byte offset so we can skip errors already inside head or tail.
    let mut line_starts = Vec::with_capacity(lines.len());
    let mut offset = 0usize;
    for l in &lines {
        line_starts.push(offset);
        offset += l.len();
        if text.as_bytes().get(offset) == Some(&b'\r') {
            offset += 1;
        }
        if text.as_bytes().get(offset) == Some(&b'\n') {
            offset += 1;
        }
    }

    let head_lines = line_starts.partition_point(|&s| s < head_end);
    let tail_line = line_starts.partition_point(|&s| s < tail_start);

    // Collect error lines strictly between head and tail, grouping nearby ones into clusters.
    let mut clusters: Vec<(usize, usize)> = Vec::new();
    for (idx, line) in lines
        .iter()
        .enumerate()
        .take(tail_line.min(lines.len()))
        .skip(head_lines)
    {
        if is_error_line(line) {
            match clusters.last_mut() {
                Some((_, last_end)) if idx <= *last_end + 12 => {
                    *last_end = idx;
                }
                _ => clusters.push((idx, idx)),
            }
        }
    }

    if !clusters.is_empty() {
        let single = clusters.len() == 1;
        let ctx_before = if single { 5 } else { 2 };
        let ctx_after = if single { 12 } else { 4 };
        let mut windows = String::new();
        let mut last_emitted_end: usize = head_lines;
        let mut used = 0usize;
        let mut included_any = false;

        for (c_start, c_end) in clusters {
            let w_start = c_start.saturating_sub(ctx_before).max(last_emitted_end);
            let w_end = (c_end + 1 + ctx_after).min(tail_line).min(lines.len());
            if w_start >= w_end {
                continue;
            }
            let sep = if w_start > last_emitted_end {
                if included_any {
                    format!(
                        "... [tkr: skipped L{}-L{}] ...\n",
                        last_emitted_end + 1,
                        w_start
                    )
                } else {
                    "... [tkr: skipped to error context] ...\n".to_string()
                }
            } else {
                String::new()
            };

            // Inter-cluster skip markers count against `err_budget` so many tiny clusters
            // cannot blow past the cap with repeated separator lines.
            let sep_cost = if included_any { sep.len() } else { 0 };
            let mut chunk = String::new();
            for l in &lines[w_start..w_end] {
                if used + sep_cost + chunk.len() + l.len() + 1 > err_budget {
                    break;
                }
                chunk.push_str(l);
                chunk.push('\n');
            }
            // Only emit a cluster if at least one actual error line fits in the budget.
            if chunk.is_empty() || !chunk.lines().any(is_error_line) {
                continue;
            }
            windows.push_str(&sep);
            windows.push_str(&chunk);
            used += sep_cost + chunk.len();
            let emitted_lines = chunk.lines().count();
            last_emitted_end = w_start + emitted_lines;
            included_any = true;
            if used >= err_budget {
                break;
            }
        }

        if included_any {
            let mut out = Vec::with_capacity(max_bytes + 192);
            out.extend_from_slice(&text.as_bytes()[..head_end]);
            out.push(b'\n');
            out.extend_from_slice(windows.as_bytes());
            out.extend_from_slice(b"... [tkr: skipped to tail; inspect full raw file below] ...\n");
            out.extend_from_slice(&text.as_bytes()[tail_start..]);
            return out;
        }
    }

    let half = max_bytes / 2;
    let head_end = floor_char_boundary(&text, half);
    let tail_start = ceil_char_boundary(&text, text.len().saturating_sub(half));

    let mut out = Vec::with_capacity(max_bytes + 64);
    out.extend_from_slice(&text.as_bytes()[..head_end]);
    out.extend_from_slice(b"\n... [tkr: output capped; inspect full raw file below] ...\n");
    out.extend_from_slice(&text.as_bytes()[tail_start..]);
    out
}

/// Formats line-drop and unshown error-like counts for text spill pointers.
fn format_drop_summary(raw: &[u8], out: &[u8]) -> String {
    let (raw_lines, raw_errs) = count_lines_and_errors(raw);
    let (out_lines, out_errs) = count_lines_and_errors(out);
    let dropped = raw_lines.saturating_sub(out_lines);
    let unshown_errs = raw_errs.saturating_sub(out_errs);
    match (dropped > 0, unshown_errs > 0) {
        (true, true) => format!(", -{dropped} lines, {unshown_errs} err-like in raw not shown"),
        (true, false) => format!(", -{dropped} lines"),
        (false, true) => format!(", {unshown_errs} err-like in raw not shown"),
        (false, false) => String::new(),
    }
}

/// Counts total lines and error-like lines in a UTF-8 buffer (lossy).
fn count_lines_and_errors(bytes: &[u8]) -> (usize, usize) {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = 0usize;
    let mut errs = 0usize;
    for line in text.lines() {
        lines += 1;
        if is_error_line(line) {
            errs += 1;
        }
    }
    (lines, errs)
}

/// Matches common compiler, test-runner, and CI failure markers without allocating.
pub fn is_error_line(line: &str) -> bool {
    let b = line.as_bytes();
    contains_ascii_icase(b, b"error[")
        || contains_ascii_icase(b, b"error:")
        || contains_ascii_icase(b, b"##[error]")
        || contains_ascii_icase(b, b"panicked at")
        || contains_ascii_icase(b, b"panic:")
        || contains_ascii_icase(b, b"fatal:")
        || contains_ascii_icase(b, b"traceback (most recent")
        || line.contains("FAIL ")
        || line.contains("FAIL\t")
        || line.contains("--- FAIL:")
        || line.contains("FAILED")
        || line.contains("error TS")
}

fn contains_ascii_icase(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if haystack.len() < needle.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

/// Walks backward from `idx` to the nearest valid UTF-8 character boundary.
pub(crate) fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

/// Walks forward from `idx` to the nearest valid UTF-8 character boundary.
fn ceil_char_boundary(s: &str, mut idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    while idx < s.len() && !s.is_char_boundary(idx) {
        idx += 1;
    }
    idx
}

/// Formats a byte count as `B` or `KB` with one decimal place.
fn fmt_bytes(n: usize) -> String {
    if n >= 1024 {
        format!("{:.1}KB", n as f64 / 1024.0)
    } else {
        format!("{}B", n)
    }
}

/// Fast, zero-allocation token-weight estimate that weights dense punctuation, digits,
/// and JSON/code syntax higher than plain ASCII prose (where `bytes / 4` undercounts).
pub fn est_token_weight(bytes: &[u8]) -> usize {
    if bytes.is_empty() {
        return 0;
    }
    let mut weight = 0usize;
    for &b in bytes {
        weight += if b.is_ascii_alphabetic() || b == b' ' {
            1
        } else if b.is_ascii_digit() || b == b'\n' || b == b'\t' {
            2
        } else if b.is_ascii_punctuation() {
            3
        } else {
            // Non-ASCII UTF-8 bytes typically tokenize denser than ASCII letters.
            2
        };
    }
    weight.div_ceil(4)
}

/// Deterministic 64-bit FNV-1a hash used for content-addressed `.raw` filenames.
fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x00000100000001b3);
    }
    hash
}
