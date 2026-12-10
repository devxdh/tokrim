use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct StatsSummary {
    pub runs: u64,
    pub raw_bytes: u64,
    pub compacted_bytes: u64,
}

/// Resolves the stats file path under `$XDG_STATE_HOME/tokrim/stats.tsv`
/// (falling back to `$HOME/.local/state/tokrim/stats.tsv` or temp dir).
pub fn default_stats_path() -> PathBuf {
    if let Ok(state_home) = std::env::var("XDG_STATE_HOME")
        && !state_home.is_empty()
    {
        return PathBuf::from(state_home).join("tokrim").join("stats.tsv");
    }
    if let Some(home) = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|s| !s.is_empty())
    {
        return PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("tokrim")
            .join("stats.tsv");
    }
    std::env::temp_dir().join("tokrim-stats.tsv")
}

/// Appends one `(raw_bytes, compacted_bytes)` entry to `path`.
pub fn record_to_path(path: &Path, raw_bytes: usize, compacted_bytes: usize) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{}\t{}", raw_bytes, compacted_bytes)
}

/// Reads and sums all recorded entries from `path`.
pub fn read_from_path(path: &Path) -> io::Result<StatsSummary> {
    if !path.exists() {
        return Ok(StatsSummary::default());
    }
    let content = fs::read_to_string(path)?;
    let mut summary = StatsSummary::default();
    for line in content.lines() {
        if let Some((raw_s, cmp_s)) = line.split_once('\t')
            && let (Ok(r), Ok(c)) = (raw_s.parse::<u64>(), cmp_s.parse::<u64>())
        {
            summary.runs += 1;
            summary.raw_bytes += r;
            summary.compacted_bytes += c;
        }
    }
    Ok(summary)
}

/// Runs `tkr stats [--reset]`.
pub fn run_stats(args: &[String]) -> i32 {
    let path = default_stats_path();
    if args.iter().any(|a| a == "--reset") {
        if path.exists()
            && let Err(e) = fs::remove_file(&path)
        {
            eprintln!("tkr stats: failed to reset {}: {}", path.display(), e);
            return 1;
        }
        println!("Reset tokrim stats ({})", path.display());
        return 0;
    }

    match read_from_path(&path) {
        Ok(s) => {
            let saved = s.raw_bytes.saturating_sub(s.compacted_bytes);
            let pct = (saved * 100).checked_div(s.raw_bytes).unwrap_or(0);
            let est_tokens_saved = saved / 4;
            println!("tokrim savings ({})", path.display());
            println!("  runs:            {}", s.runs);
            println!("  raw bytes:       {}", s.raw_bytes);
            println!("  compacted bytes: {}", s.compacted_bytes);
            println!(
                "  saved:           {} bytes ({}%, ~{} tokens)",
                saved, pct, est_tokens_saved
            );
            0
        }
        Err(e) => {
            eprintln!("tkr stats: failed to read {}: {}", path.display(), e);
            1
        }
    }
}
