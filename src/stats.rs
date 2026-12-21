//! Persistent byte and token savings tracker (`tkr stats`).
//!
//! Each compacted run appends a single `raw_bytes\tcompacted_bytes\ttool` line to `stats.tsv`
//! (legacy 2-column lines are still read cleanly) so concurrent runs stay safe and reads stay
//! O(lines).

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde_json::json;

/// Reference input-token price ($ per 1M tokens) for rough cost-saved estimates.
const EST_DOLLARS_PER_M_TOKENS: f64 = 1.00;

/// Aggregated savings across all recorded `tkr` runs.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct StatsSummary {
    /// Total number of recorded runs.
    pub runs: u64,
    /// Sum of raw upstream bytes before compaction.
    pub raw_bytes: u64,
    /// Sum of output bytes after compaction and optional capping.
    pub compacted_bytes: u64,
}

/// Per-tool aggregated savings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolStats {
    pub tool: String,
    pub runs: u64,
    pub raw_bytes: u64,
    pub compacted_bytes: u64,
}

/// Full stats snapshot including per-tool breakdown.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DetailedStats {
    pub total: StatsSummary,
    pub by_tool: Vec<ToolStats>,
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

/// Appends one `(raw_bytes, compacted_bytes)` entry to `path` (legacy 2-column format).
pub fn record_to_path(path: &Path, raw_bytes: usize, compacted_bytes: usize) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{}\t{}", raw_bytes, compacted_bytes)
}

/// Appends one `(raw_bytes, compacted_bytes, tool)` entry to `path`.
pub fn record_tool_to_path(
    path: &Path,
    tool: &str,
    raw_bytes: usize,
    compacted_bytes: usize,
) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let safe_tool = tool.replace(['\t', '\n', '\r'], "");
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{}\t{}\t{}", raw_bytes, compacted_bytes, safe_tool)
}

/// Reads and sums all recorded entries from `path`.
pub fn read_from_path(path: &Path) -> io::Result<StatsSummary> {
    Ok(read_detailed_from_path(path)?.total)
}

/// Reads totals and per-tool breakdown from `path` (supports both 2- and 3-column TSV rows).
pub fn read_detailed_from_path(path: &Path) -> io::Result<DetailedStats> {
    if !path.exists() {
        return Ok(DetailedStats::default());
    }
    let content = fs::read_to_string(path)?;
    let mut total = StatsSummary::default();
    let mut map: BTreeMap<String, (u64, u64, u64)> = BTreeMap::new();

    for line in content.lines() {
        let mut parts = line.split('\t');
        let (Some(raw_s), Some(cmp_s)) = (parts.next(), parts.next()) else {
            continue;
        };
        let (Ok(r), Ok(c)) = (raw_s.parse::<u64>(), cmp_s.parse::<u64>()) else {
            continue;
        };
        total.runs += 1;
        total.raw_bytes += r;
        total.compacted_bytes += c;

        if let Some(tool) = parts.next().filter(|t| !t.is_empty()) {
            let entry = map.entry(tool.to_string()).or_insert((0, 0, 0));
            entry.0 += 1;
            entry.1 += r;
            entry.2 += c;
        }
    }

    let mut by_tool: Vec<ToolStats> = map
        .into_iter()
        .map(|(tool, (runs, raw_bytes, compacted_bytes))| ToolStats {
            tool,
            runs,
            raw_bytes,
            compacted_bytes,
        })
        .collect();
    // Sort by bytes saved descending, then tool name for deterministic output.
    by_tool.sort_by(|a, b| {
        let sa = a.raw_bytes.saturating_sub(a.compacted_bytes);
        let sb = b.raw_bytes.saturating_sub(b.compacted_bytes);
        sb.cmp(&sa).then_with(|| a.tool.cmp(&b.tool))
    });

    Ok(DetailedStats { total, by_tool })
}

/// Runs `tkr stats [--reset] [--json]`.
pub fn run_stats(args: &[String]) -> i32 {
    let path = default_stats_path();
    let as_json = args.iter().any(|a| a == "--json");

    if args.iter().any(|a| a == "--reset") {
        if path.exists()
            && let Err(e) = fs::remove_file(&path)
        {
            eprintln!("tkr stats: failed to reset {}: {}", path.display(), e);
            return 1;
        }
        if as_json {
            println!(
                "{}",
                json!({ "reset": true, "path": path.to_string_lossy() })
            );
        } else {
            println!("Reset tokrim stats ({})", path.display());
        }
        return 0;
    }

    match read_detailed_from_path(&path) {
        Ok(stats) => {
            let s = &stats.total;
            let saved = s.raw_bytes.saturating_sub(s.compacted_bytes);
            let pct = (saved * 100).checked_div(s.raw_bytes).unwrap_or(0);
            let est_tokens_saved = saved / 4;
            let est_usd = (est_tokens_saved as f64 / 1_000_000.0) * EST_DOLLARS_PER_M_TOKENS;

            if as_json {
                let tools: Vec<_> = stats
                    .by_tool
                    .iter()
                    .map(|t| {
                        let ts = t.raw_bytes.saturating_sub(t.compacted_bytes);
                        let tp = (ts * 100).checked_div(t.raw_bytes).unwrap_or(0);
                        json!({
                            "tool": t.tool,
                            "runs": t.runs,
                            "raw_bytes": t.raw_bytes,
                            "compacted_bytes": t.compacted_bytes,
                            "saved_bytes": ts,
                            "saved_pct": tp,
                            "est_tokens_saved": ts / 4,
                        })
                    })
                    .collect();
                let payload = json!({
                    "path": path.to_string_lossy(),
                    "runs": s.runs,
                    "raw_bytes": s.raw_bytes,
                    "compacted_bytes": s.compacted_bytes,
                    "saved_bytes": saved,
                    "saved_pct": pct,
                    "est_tokens_saved": est_tokens_saved,
                    "est_usd_saved": (est_usd * 10_000.0).round() / 10_000.0,
                    "by_tool": tools,
                });
                println!("{}", serde_json::to_string_pretty(&payload).unwrap());
                return 0;
            }

            println!("tokrim savings ({})", path.display());
            println!("  runs:            {}", s.runs);
            println!(
                "  raw -> out:      {} -> {}",
                fmt_bytes(s.raw_bytes),
                fmt_bytes(s.compacted_bytes)
            );
            println!(
                "  saved:           {} ({}%, ~{} tokens, est. ${:.4} @$1/1M)",
                fmt_bytes(saved),
                pct,
                fmt_tokens(est_tokens_saved),
                est_usd
            );

            if !stats.by_tool.is_empty() {
                println!(
                    "\n  {:<12} {:>6} {:>10} {:>10} {:>10} {:>6}",
                    "Tool", "Runs", "Raw", "Out", "Saved", "Cut"
                );
                println!("  {}", "-".repeat(59));
                for t in &stats.by_tool {
                    let ts = t.raw_bytes.saturating_sub(t.compacted_bytes);
                    let tp = (ts * 100).checked_div(t.raw_bytes).unwrap_or(0);
                    println!(
                        "  {:<12} {:>6} {:>10} {:>10} {:>10} {:>5}%",
                        t.tool,
                        t.runs,
                        fmt_bytes(t.raw_bytes),
                        fmt_bytes(t.compacted_bytes),
                        fmt_bytes(ts),
                        tp
                    );
                }
            }
            0
        }
        Err(e) => {
            eprintln!("tkr stats: failed to read {}: {}", path.display(), e);
            1
        }
    }
}

fn fmt_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn fmt_tokens(tokens: u64) -> String {
    if tokens >= 1_000_000 {
        format!("{:.1}M", tokens as f64 / 1_000_000.0)
    } else if tokens >= 1_000 {
        format!("{:.1}k", tokens as f64 / 1_000.0)
    } else {
        format!("{tokens}")
    }
}
