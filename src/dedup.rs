//! Session-scoped repeat-run deduplication and line-delta mode for deterministic local
//! checks (`cargo`, `go`, `pytest`, `ruff`, `mypy`, `golangci-lint`, `tsc`, `eslint`,
//! `oxlint`, `biome`, `prettier --check`, `oxfmt --check`, `vitest`, `jest`, `playwright`,
//! `node --test`, `bun test`, `mvn`, `gradle`, `ctest`, `make`, `ninja`).
//!
//! Always executes the real upstream command first, then hashes the freshly compacted
//! `(exit_code, stdout, stderr)` with volatile durations normalized so repeated failing
//! test/lint/typecheck runs collapse to either a tiny `unchanged` notice or a concise
//! line delta (fixed / new lines) while keeping `.raw` recovery intact.
//!
//! Enabled automatically when a session ID (`TOKRIM_SESSION_ID` or `CLAUDE_SESSION_ID`)
//! is present, or explicitly via `TOKRIM_DEDUP=1`. Disabled via `TOKRIM_DEDUP=0`.

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static CLI_SESSION_ID: OnceLock<String> = OnceLock::new();

/// Sets a process-wide session identifier passed via `tkr --session <id>`.
pub fn set_cli_session_id(session_id: String) {
    if !session_id.is_empty() {
        let _ = CLI_SESSION_ID.set(session_id);
    }
}

use crate::router::Pipeline;
use crate::spill;

/// Default TTL for repeat-run snapshots (10 minutes). Much shorter than `.raw`'s 24h TTL
/// so post-`/compact` or long-gap re-runs naturally emit full compacted output again.
pub const DEFAULT_TTL_SECS: u64 = 600;
/// Maximum consecutive `unchanged` replies before re-emitting the full compacted output.
pub const MAX_UNCHANGED_STREAK: u32 = 2;
/// Only trigger unchanged/delta replacement when combined raw bytes reach this floor.
pub const MIN_RAW_BYTES: usize = 512;
/// Maximum snapshot bytes stored per entry for line-delta comparison.
const MAX_SNAPSHOT_BYTES: usize = 64 * 1024;
/// Maximum added/removed lines emitted in a delta before falling back to full compacted output.
const MAX_DELTA_LINES: usize = 25;

/// Configuration for repeat-run deduplication and delta mode.
#[derive(Debug, Clone)]
pub struct DedupConfig {
    /// Directory where `.dedup` snapshot files are stored (`<spill_dir>/dedup`).
    pub dir: PathBuf,
    /// Session discriminator isolating parallel agent sessions sharing a `cwd`.
    pub session_id: String,
    /// Seconds before a cached snapshot expires.
    pub ttl_secs: u64,
    /// Max consecutive `unchanged` replies before emitting full output.
    pub max_streak: u32,
    /// Minimum combined raw bytes required to trigger dedup/delta.
    pub min_raw_bytes: usize,
}

impl DedupConfig {
    /// Returns `Some(DedupConfig)` when dedup is active for this process, or `None` otherwise.
    ///
    /// - `TOKRIM_DEDUP=0` always disables.
    /// - `TOKRIM_DEDUP=1` enables (defaulting session to `"default"` if no session ID env var is set).
    /// - Otherwise auto-enables only when `TOKRIM_SESSION_ID` or `CLAUDE_SESSION_ID` is set.
    pub fn from_env() -> Option<Self> {
        let toggle = std::env::var("TOKRIM_DEDUP").ok();
        if toggle.as_deref() == Some("0") {
            return None;
        }
        let session = CLI_SESSION_ID
            .get()
            .cloned()
            .or_else(|| {
                std::env::var("TOKRIM_SESSION_ID")
                    .or_else(|_| std::env::var("CLAUDE_SESSION_ID"))
                    .ok()
            })
            .filter(|s| !s.is_empty());
        let session_id = match (toggle.as_deref(), session) {
            (_, Some(id)) => id,
            (Some("1"), None) => "default".to_string(),
            _ => return None,
        };
        Self::for_session(session_id)
    }

    /// Builds a [`DedupConfig`] for an explicit session identifier (e.g. an MCP server
    /// process ID), still honoring `TOKRIM_DEDUP=0` and `TOKRIM_DEDUP_TTL_SECS`.
    pub fn for_session(session_id: String) -> Option<Self> {
        if std::env::var("TOKRIM_DEDUP").ok().as_deref() == Some("0") {
            return None;
        }
        let ttl_secs = std::env::var("TOKRIM_DEDUP_TTL_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(DEFAULT_TTL_SECS);
        Some(Self {
            dir: spill::resolve_spill_dir().join("dedup"),
            session_id,
            ttl_secs,
            max_streak: MAX_UNCHANGED_STREAK,
            min_raw_bytes: MIN_RAW_BYTES,
        })
    }
}

/// Returns true only for deterministic local check/build/test pipelines.
/// Never matches JSON, mutable remote/repo state, search/fs, or passthrough.
pub fn is_eligible_pipeline(pipeline: Pipeline) -> bool {
    matches!(
        pipeline,
        Pipeline::Cargo
            | Pipeline::Go
            | Pipeline::Infra
            | Pipeline::Build
            | Pipeline::Pytest
            | Pipeline::PyTool
            | Pipeline::JsTest
            | Pipeline::JsDiag
    )
}

/// Outcome of checking/updating the session dedup cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DedupOutcome {
    /// Emit the normal compacted stdout/stderr unchanged (cache was populated/refreshed).
    Full,
    /// Replace stdout with `message` and stderr with empty bytes (identical repeat run).
    Unchanged { message: String },
    /// Replace stdout with `message` and stderr with empty bytes (smaller line delta).
    Delta { message: String },
}

#[derive(Debug, Clone)]
struct DedupRecord {
    timestamp: u64,
    exit_code: i32,
    raw_bytes: usize,
    out_hash: u64,
    out_len: usize,
    streak: u32,
    snapshot: String,
}

/// Parameters describing a completed command invocation for repeat-run dedup comparison.
pub struct DedupInput<'a> {
    pub cwd: &'a str,
    pub tool: &'a str,
    pub args: &'a [String],
    pub exit_code: i32,
    pub raw_bytes: usize,
    pub compacted_stdout: &'a [u8],
    pub compacted_stderr: &'a [u8],
}

/// Checks the previous snapshot for `(session, cwd, tool, args)`, persists the current run,
/// and returns whether to emit the full output, an `unchanged` notice, or a concise line delta.
pub fn apply_dedup(cfg: &DedupConfig, input: &DedupInput<'_>) -> DedupOutcome {
    let DedupInput {
        cwd,
        tool,
        args,
        exit_code,
        raw_bytes,
        compacted_stdout,
        compacted_stderr,
    } = *input;
    if raw_bytes < cfg.min_raw_bytes {
        return DedupOutcome::Full;
    }
    if ensure_private_dir(&cfg.dir).is_err() {
        return DedupOutcome::Full;
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let combined = combine_streams(compacted_stdout, compacted_stderr);
    let stable: String = combined
        .lines()
        .filter(|l| !l.starts_with("[tkr: "))
        .collect::<Vec<_>>()
        .join("\n");
    let normalized = normalize_volatile_timings(&stable);
    let out_hash = fnv1a_64_multi(&[
        exit_code.to_string().as_bytes(),
        b"\0",
        normalized.as_bytes(),
    ]);
    let out_len = normalized.len();
    let sess_tag = session_tag(&cfg.session_id);
    let key_hash = fnv1a_64_multi(&[
        cfg.session_id.as_bytes(),
        b"\0",
        cwd.as_bytes(),
        b"\0",
        tool.as_bytes(),
        b"\0",
        args.join("\0").as_bytes(),
    ]);
    let entry_path = cfg.dir.join(format!("{sess_tag}-{key_hash:016x}.dedup"));

    let prev = read_fresh_record(&entry_path, now, cfg.ttl_secs);
    let combined_len = compacted_stdout.len() + compacted_stderr.len();

    let snapshot_to_store = if combined.len() <= MAX_SNAPSHOT_BYTES {
        combined.clone()
    } else {
        String::new()
    };

    let (outcome, next_streak) = match prev {
        Some(ref p)
            if p.exit_code == exit_code
                && p.out_hash == out_hash
                && p.out_len == out_len
                && p.streak < cfg.max_streak =>
        {
            let age = now.saturating_sub(p.timestamp);
            let msg =
                format!("[tkr: unchanged ({age}s ago, exit {exit_code}, {raw_bytes}B raw)]\n");
            if msg.len() < combined_len {
                (DedupOutcome::Unchanged { message: msg }, p.streak + 1)
            } else {
                (DedupOutcome::Full, 0)
            }
        }
        Some(ref p) if !p.snapshot.is_empty() && !snapshot_to_store.is_empty() => {
            let age = now.saturating_sub(p.timestamp);
            if let Some(delta) =
                build_line_delta(&p.snapshot, &combined, p.exit_code, exit_code, age)
                && delta.len() < combined_len
            {
                (DedupOutcome::Delta { message: delta }, 0)
            } else {
                (DedupOutcome::Full, 0)
            }
        }
        _ => (DedupOutcome::Full, 0),
    };

    let record = DedupRecord {
        timestamp: now,
        exit_code,
        raw_bytes,
        out_hash,
        out_len,
        streak: next_streak,
        snapshot: snapshot_to_store,
    };
    let _ = write_record_atomic(&cfg.dir, &entry_path, &record, cfg.ttl_secs);
    outcome
}

/// Invalidates all cached repeat-run shell snapshots for `session_id` (both direct
/// `PreToolUse` and `PostToolUse` `post-<session_id>` namespaces) in the default dedup dir.
/// Called when an agent edits or writes a file so subsequent checks emit fresh output.
pub fn invalidate_session(session_id: &str) -> usize {
    if session_id.is_empty() {
        return 0;
    }
    let dir = spill::resolve_spill_dir().join("dedup");
    invalidate_session_in_dir(&dir, session_id)
}

/// Same as [`invalidate_session`], operating on an explicit `dir` (for offline tests).
pub fn invalidate_session_in_dir(dir: &Path, session_id: &str) -> usize {
    if session_id.is_empty() {
        return 0;
    }
    let p1 = format!("{}-", session_tag(session_id));
    let p2 = format!("{}-", session_tag(&format!("post-{session_id}")));
    let Ok(rd) = fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0usize;
    for entry in rd.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if name_str.ends_with(".dedup")
            && (name_str.starts_with(&p1) || name_str.starts_with(&p2))
            && fs::remove_file(entry.path()).is_ok()
        {
            removed += 1;
        }
    }
    removed
}

fn session_tag(session_id: &str) -> String {
    let h = fnv1a_64_multi(&[session_id.as_bytes()]);
    format!("{:08x}", (h & 0xffff_ffff) as u32)
}

fn combine_streams(stdout: &[u8], stderr: &[u8]) -> String {
    let mut out = String::with_capacity(stdout.len() + stderr.len() + 1);
    if !stdout.is_empty() {
        out.push_str(&String::from_utf8_lossy(stdout));
    }
    if !stderr.is_empty() {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&String::from_utf8_lossy(stderr));
    }
    out
}

/// Strips volatile numeric timing tokens (`0.42s`, `12ms`, `12.34ms`), ephemeral
/// test-harness temp paths (`/tmp/foo-<pid>-<rand>/`), and Rust test panic thread IDs
/// (`thread '...' (12345) panicked`) strictly for repeat-run hash/delta comparison so
/// identical test/build runs match across clock jitter and random temp directories.
pub fn normalize_volatile_timings(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // Normalize volatile `/tmp/<name>-<id>/` (or `\\Temp\\<name>-<id>\\`) segments
        // written by test binaries printing created/removed temp paths.
        if (bytes[i..].starts_with(b"/tmp/")
            || bytes[i..].starts_with(b"\\Temp\\")
            || bytes[i..].starts_with(b"/Temp/"))
            && let Some(end) = find_volatile_tmp_segment_end(bytes, i)
        {
            let prefix_len = if bytes[i..].starts_with(b"/tmp/") {
                5
            } else {
                6
            };
            out.push_str(&input[i..i + prefix_len]);
            out.push_str("<TMP>");
            i = end;
            continue;
        }
        // Normalize Rust panic thread IDs: `) panicked at` preceded by ` (<digits>`.
        if bytes[i..].starts_with(b" (")
            && let Some(close_rel) = bytes[i + 2..].iter().position(|&b| !b.is_ascii_digit())
            && close_rel > 0
            && bytes[i + 2 + close_rel..].starts_with(b") panicked")
        {
            out.push_str(" (<TID>) panicked");
            i += 2 + close_rel + b") panicked".len();
            continue;
        }
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            let num_end = i;
            let is_ms = bytes[num_end..].starts_with(b"ms")
                && !bytes
                    .get(num_end + 2)
                    .is_some_and(|b| b.is_ascii_alphanumeric());
            let is_sec = bytes[num_end..].starts_with(b"s")
                && !bytes
                    .get(num_end + 1)
                    .is_some_and(|b| b.is_ascii_alphanumeric());
            if is_ms && num_end > start {
                out.push_str("<T>ms");
                i = num_end + 2;
                continue;
            }
            if is_sec && bytes[start..num_end].contains(&b'.') {
                out.push_str("<T>s");
                i = num_end + 1;
                continue;
            }
            out.push_str(&input[start..num_end]);
            continue;
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Returns the byte index ending the first path component after `/tmp/` (or `\Temp\`)
/// when that component contains a volatile numeric/hex suffix (`>= 4` digits or hex chars
/// following `-` or `_`, e.g. `tokrim-opencode-upgrade-45263-2538245276750798979`).
fn find_volatile_tmp_segment_end(bytes: &[u8], start: usize) -> Option<usize> {
    let prefix_len = if bytes[start..].starts_with(b"/tmp/") {
        5
    } else {
        6
    };
    let seg_start = start + prefix_len;
    let mut end = seg_start;
    while end < bytes.len()
        && !matches!(
            bytes[end],
            b'/' | b'\\' | b' ' | b'\t' | b'\r' | b'\n' | b')' | b']' | b'\'' | b'"'
        )
    {
        end += 1;
    }
    if end == seg_start {
        return None;
    }
    let seg = &bytes[seg_start..end];
    // Require a `-`/`_` followed by an id suffix containing at least 4 hex digits and >= 1 digit.
    let split = seg.iter().position(|&b| b == b'-' || b == b'_')?;
    let suffix = &seg[split + 1..];
    let has_volatile = suffix.split(|&b| b == b'-' || b == b'_').any(|part| {
        part.len() >= 4
            && part.iter().all(|b| b.is_ascii_hexdigit())
            && part.iter().any(|b| b.is_ascii_digit())
    });
    has_volatile.then_some(end)
}

/// Builds a compact line-set delta showing removed/added lines relative to the previous snapshot.
/// Returns `None` if either side is empty or if changes are too broad for a concise delta.
fn build_line_delta(
    prev: &str,
    curr: &str,
    prev_exit: i32,
    curr_exit: i32,
    age_secs: u64,
) -> Option<String> {
    let prev_lines: Vec<&str> = prev
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty() && !l.starts_with("[tkr: compacted "))
        .collect();
    let curr_lines: Vec<&str> = curr
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty() && !l.starts_with("[tkr: compacted "))
        .collect();

    let prev_norm: HashSet<String> = prev_lines
        .iter()
        .map(|l| normalize_volatile_timings(l))
        .collect();
    let curr_norm: HashSet<String> = curr_lines
        .iter()
        .map(|l| normalize_volatile_timings(l))
        .collect();

    let removed: Vec<&str> = prev_lines
        .iter()
        .copied()
        .filter(|l| !curr_norm.contains(&normalize_volatile_timings(l)))
        .collect();
    let added: Vec<&str> = curr_lines
        .iter()
        .copied()
        .filter(|l| !prev_norm.contains(&normalize_volatile_timings(l)))
        .collect();

    if removed.is_empty() && added.is_empty() {
        return None;
    }
    if added.len() > MAX_DELTA_LINES || removed.len() > MAX_DELTA_LINES {
        return None;
    }

    let mut out = format!(
        "[tkr: delta vs {age_secs}s ago (exit {prev_exit}->{curr_exit}, -{} / +{} lines)]\n",
        removed.len(),
        added.len()
    );
    for l in removed.iter().take(6) {
        out.push_str("- ");
        out.push_str(l);
        out.push('\n');
    }
    if removed.len() > 6 {
        out.push_str(&format!("- ... (+{} more resolved)\n", removed.len() - 6));
    }
    for l in &added {
        out.push_str("+ ");
        out.push_str(l);
        out.push('\n');
    }
    Some(out)
}

fn read_fresh_record(path: &Path, now: u64, ttl_secs: u64) -> Option<DedupRecord> {
    let bytes = fs::read(path).ok()?;
    let v: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let timestamp = v.get("timestamp")?.as_u64()?;
    if now.saturating_sub(timestamp) > ttl_secs {
        let _ = fs::remove_file(path);
        return None;
    }
    Some(DedupRecord {
        timestamp,
        exit_code: v.get("exit_code")?.as_i64()? as i32,
        raw_bytes: v.get("raw_bytes").and_then(|x| x.as_u64()).unwrap_or(0) as usize,
        out_hash: v
            .get("out_hash")
            .and_then(|x| x.as_str())
            .and_then(|s| u64::from_str_radix(s, 16).ok())?,
        out_len: v.get("out_len")?.as_u64()? as usize,
        streak: v.get("streak").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
        snapshot: v
            .get("snapshot")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

fn write_record_atomic(
    dir: &Path,
    path: &Path,
    rec: &DedupRecord,
    ttl_secs: u64,
) -> io::Result<()> {
    ensure_private_dir(dir)?;
    let _ = maybe_prune_expired(dir, ttl_secs);
    let data = serde_json::to_vec(&serde_json::json!({
        "timestamp": rec.timestamp,
        "exit_code": rec.exit_code,
        "raw_bytes": rec.raw_bytes,
        "out_hash": format!("{:016x}", rec.out_hash),
        "out_len": rec.out_len,
        "streak": rec.streak,
        "snapshot": rec.snapshot,
    }))
    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let tmp_path = dir.join(format!(".tmp-{:016x}.dedup", fastrand::u64(..)));
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    opts.mode(0o600);
    {
        let mut f = opts.open(&tmp_path)?;
        f.write_all(&data)?;
        f.flush()?;
    }
    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    Ok(())
}

fn ensure_private_dir(dir: &Path) -> io::Result<()> {
    if let Ok(meta) = fs::symlink_metadata(dir) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("dedup path '{}' is not a real directory", dir.display()),
            ));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let uid = unsafe { libc::getuid() };
            if meta.uid() != uid {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!(
                        "dedup directory '{}' is not owned by current user",
                        dir.display()
                    ),
                ));
            }
        }
        return Ok(());
    }
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)?;
    Ok(())
}

fn maybe_prune_expired(dir: &Path, ttl_secs: u64) -> io::Result<()> {
    let stamp = dir.join(".last_prune");
    let now = SystemTime::now();
    if let Ok(meta) = fs::metadata(&stamp)
        && let Ok(modified) = meta.modified()
        && now.duration_since(modified).unwrap_or_default() < Duration::from_secs(60)
    {
        return Ok(());
    }
    let _ = fs::write(&stamp, b"");
    if let Ok(rd) = fs::read_dir(dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("dedup") {
                continue;
            }
            if let Ok(meta) = entry.metadata()
                && let Ok(modified) = meta.modified()
                && now.duration_since(modified).unwrap_or_default() > Duration::from_secs(ttl_secs)
            {
                let _ = fs::remove_file(&p);
            }
        }
    }
    Ok(())
}

/// Stable pure-Rust 64-bit FNV-1a hash (unlike `DefaultHasher`, guaranteed identical across runs/versions).
fn fnv1a_64_multi(parts: &[&[u8]]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for part in parts {
        for &b in *part {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    hash
}
