use std::fs::{self, OpenOptions};
use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct SpillConfig {
    pub dir: PathBuf,
    pub min_raw_bytes: usize,
    pub min_saved_bytes: usize,
    pub max_output_bytes: usize,
    pub ttl_secs: u64,
    /// When false (e.g. JSON pipelines), `output` stays pure and the pointer is returned in `pointer`.
    pub pointer_on_stdout: bool,
}

impl Default for SpillConfig {
    fn default() -> Self {
        let max_output_bytes = std::env::var("TOKRIM_MAX_BYTES")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(32_768);
        Self {
            dir: resolve_spill_dir(),
            min_raw_bytes: 4096,
            min_saved_bytes: 1024,
            max_output_bytes,
            ttl_secs: 86_400,
            pointer_on_stdout: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SpillOutcome {
    pub output: Vec<u8>,
    pub spill_path: Option<PathBuf>,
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
    let _ = prune_expired(&cfg.dir, cfg.ttl_secs);

    let epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let (path, mut file) = {
        let mut attempt = 0;
        loop {
            let suffix = fastrand::u32(..);
            let filename = format!("{}-{}-{:08x}.raw", tool, epoch, suffix);
            let candidate = cfg.dir.join(filename);
            let mut opts = OpenOptions::new();
            opts.write(true).create_new(true);
            #[cfg(unix)]
            opts.mode(0o600);
            match opts.open(&candidate) {
                Ok(f) => break (candidate, f),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && attempt < 3 => {
                    attempt += 1;
                }
                Err(e) => return Err(e),
            }
        }
    };
    file.write_all(raw)?;

    let mut out = if tier2 {
        error_focused_cap_utf8(compacted, cfg.max_output_bytes)
    } else {
        compacted.to_vec()
    };

    let saved_final = raw.len().saturating_sub(out.len());
    let pct = (saved_final * 100).checked_div(raw.len()).unwrap_or(0);
    let pointer = format!(
        "[tkr: compacted {} -> {} ({}% saved) | raw: {}]",
        fmt_bytes(raw.len()),
        fmt_bytes(out.len()),
        pct,
        path.display()
    );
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

fn ensure_private_dir(dir: &Path) -> io::Result<()> {
    if !dir.exists() {
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        builder.mode(0o700);
        builder.create(dir)?;
    }
    Ok(())
}

/// Caps oversized outputs at `max_bytes` while prioritizing failure/error lines
/// in the middle of logs so middle-of-run CI failures aren't silently sliced out.
fn error_focused_cap_utf8(bytes: &[u8], max_bytes: usize) -> Vec<u8> {
    if bytes.len() <= max_bytes {
        return bytes.to_vec();
    }
    let text = String::from_utf8_lossy(bytes);
    let lines: Vec<&str> = text.lines().collect();

    if let Some(err_idx) = lines.iter().position(|l| is_error_line(l)) {
        let head_budget = max_bytes / 4;
        let err_budget = max_bytes / 2;
        let tail_budget = max_bytes.saturating_sub(head_budget + err_budget);

        let head_end = floor_char_boundary(&text, head_budget);
        let tail_start = ceil_char_boundary(&text, text.len().saturating_sub(tail_budget));

        let ctx_start = err_idx.saturating_sub(5);
        let ctx_end = (err_idx + 12).min(lines.len());
        let mut err_slice = String::new();
        for l in &lines[ctx_start..ctx_end] {
            if err_slice.len() + l.len() + 1 > err_budget {
                break;
            }
            err_slice.push_str(l);
            err_slice.push('\n');
        }

        // Only insert the middle error window if it isn't already covered by head or tail.
        if !err_slice.is_empty()
            && !text[..head_end].contains(lines[err_idx])
            && !text[tail_start..].contains(lines[err_idx])
        {
            let mut out = Vec::with_capacity(max_bytes + 128);
            out.extend_from_slice(&text.as_bytes()[..head_end]);
            out.extend_from_slice(b"\n... [tkr: skipped to error context] ...\n");
            out.extend_from_slice(err_slice.as_bytes());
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

fn is_error_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("error[")
        || lower.contains("error:")
        || lower.contains("##[error]")
        || lower.contains("panicked at")
        || lower.contains("traceback (most recent")
        || line.contains("FAIL ")
        || line.contains("FAILED")
}

fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn ceil_char_boundary(s: &str, mut idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    while idx < s.len() && !s.is_char_boundary(idx) {
        idx += 1;
    }
    idx
}

fn fmt_bytes(n: usize) -> String {
    if n >= 1024 {
        format!("{:.1}KB", n as f64 / 1024.0)
    } else {
        format!("{}B", n)
    }
}
