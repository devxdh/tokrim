//! Persistent byte, token, and `.raw` spill tracker with clean terminal UI (`tkr stats`).
//!
//! Each run appends one TSV line (`raw_bytes\tcompacted_bytes\ttool\tspilled`) to `stats.tsv`
//! (legacy 2- and 3-column rows remain fully readable) so concurrent runs stay safe and zero
//! extra dependencies or daemons are needed.
//!
//! Only locally verified metrics are displayed here (bytes, `.raw` spills, rough `bytes / 4`
//! token estimates). End-to-end provider API tokens and agent retry/grep counts live strictly
//! in `scripts/bench/agent_eval.py`.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, IsTerminal, Write};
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

/// Per-tool aggregated savings and `.raw` spill count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolStats {
    pub tool: String,
    pub runs: u64,
    pub spills: u64,
    pub raw_bytes: u64,
    pub compacted_bytes: u64,
}

/// Full stats snapshot including per-tool breakdown and `.raw` spills.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DetailedStats {
    pub total: StatsSummary,
    pub total_spills: u64,
    pub legacy_runs: u64,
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

/// Appends one `(raw_bytes, compacted_bytes, tool)` entry to `path` (3-column format).
pub fn record_tool_to_path(
    path: &Path,
    tool: &str,
    raw_bytes: usize,
    compacted_bytes: usize,
) -> io::Result<()> {
    record_run_to_path(path, tool, raw_bytes, compacted_bytes, false)
}

/// Appends one `(raw_bytes, compacted_bytes, tool, spilled)` entry to `path` (4-column format).
pub fn record_run_to_path(
    path: &Path,
    tool: &str,
    raw_bytes: usize,
    compacted_bytes: usize,
    spilled: bool,
) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let safe_tool = tool.replace(['\t', '\n', '\r'], "");
    let spill_flag = if spilled { 1 } else { 0 };
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(
        file,
        "{}\t{}\t{}\t{}",
        raw_bytes, compacted_bytes, safe_tool, spill_flag
    )
}

/// Reads and sums all recorded entries from `path`.
pub fn read_from_path(path: &Path) -> io::Result<StatsSummary> {
    Ok(read_detailed_from_path(path)?.total)
}

/// Reads totals, `.raw` spills, and per-tool breakdown from `path`.
/// Supports 2-column (`raw\tout`), 3-column (`raw\tout\ttool`), and 4-column
/// (`raw\tout\ttool\tspilled`) TSV rows.
pub fn read_detailed_from_path(path: &Path) -> io::Result<DetailedStats> {
    if !path.exists() {
        return Ok(DetailedStats::default());
    }
    let content = fs::read_to_string(path)?;
    let mut total = StatsSummary::default();
    let mut total_spills = 0u64;
    let mut legacy_runs = 0u64;
    let mut map: BTreeMap<String, (u64, u64, u64, u64)> = BTreeMap::new();

    for line in content.lines() {
        let mut parts = line.split('\t');
        let (Some(raw_s), Some(cmp_s)) = (parts.next(), parts.next()) else {
            continue;
        };
        let (Ok(r), Ok(c)) = (raw_s.parse::<u64>(), cmp_s.parse::<u64>()) else {
            continue;
        };
        let tool_opt = parts.next().filter(|t| !t.is_empty());
        let spilled = parts.next().is_some_and(|v| v == "1");

        total.runs += 1;
        total.raw_bytes += r;
        total.compacted_bytes += c;
        if spilled {
            total_spills += 1;
        }

        if let Some(tool) = tool_opt {
            let entry = map.entry(tool.to_string()).or_insert((0, 0, 0, 0));
            entry.0 += 1;
            entry.1 += u64::from(spilled);
            entry.2 += r;
            entry.3 += c;
        } else {
            legacy_runs += 1;
        }
    }

    let mut by_tool: Vec<ToolStats> = map
        .into_iter()
        .map(
            |(tool, (runs, spills, raw_bytes, compacted_bytes))| ToolStats {
                tool,
                runs,
                spills,
                raw_bytes,
                compacted_bytes,
            },
        )
        .collect();
    // Sort by bytes saved descending, then tool name for deterministic display.
    by_tool.sort_by(|a, b| {
        let sa = a.raw_bytes.saturating_sub(a.compacted_bytes);
        let sb = b.raw_bytes.saturating_sub(b.compacted_bytes);
        sb.cmp(&sa).then_with(|| a.tool.cmp(&b.tool))
    });

    Ok(DetailedStats {
        total,
        total_spills,
        legacy_runs,
        by_tool,
    })
}

/// Runs `tkr stats [--reset] [--json] [--tool <name>] [--no-color]`.
pub fn run_stats(args: &[String]) -> i32 {
    if args.iter().any(|a| matches!(a.as_str(), "--help" | "-h")) {
        println!(
            "Usage: tkr stats [OPTIONS]\n\n\
             Shows locally recorded byte, token, and .raw spill savings.\n\n\
             Options:\n  \
               --tool <name>  Show stats for a single tool\n  \
               --json         Emit structured JSON output\n  \
               --no-color     Disable ANSI colors\n  \
               --reset        Clear recorded stats"
        );
        return 0;
    }

    let path = default_stats_path();
    let as_json = args.iter().any(|a| a == "--json");
    let no_color = args.iter().any(|a| a == "--no-color");
    let tool_filter = parse_tool_filter(args);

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

    let mut stats = match read_detailed_from_path(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("tkr stats: failed to read {}: {}", path.display(), e);
            return 1;
        }
    };

    if let Some(ref filter) = tool_filter {
        let lower = filter.to_ascii_lowercase();
        stats
            .by_tool
            .retain(|t| t.tool.to_ascii_lowercase() == lower);
        let mut total = StatsSummary::default();
        let mut spills = 0u64;
        for t in &stats.by_tool {
            total.runs += t.runs;
            total.raw_bytes += t.raw_bytes;
            total.compacted_bytes += t.compacted_bytes;
            spills += t.spills;
        }
        stats.total = total;
        stats.total_spills = spills;
        stats.legacy_runs = 0;
    }

    if as_json {
        print_json(&path, &stats, tool_filter.as_deref());
        return 0;
    }

    let use_color =
        !no_color && std::env::var_os("NO_COLOR").is_none() && io::stdout().is_terminal();
    print!(
        "{}",
        render_stats_card(&stats, tool_filter.as_deref(), use_color)
    );
    0
}

/// Renders the aesthetic, dependency-free terminal savings card.
pub fn render_stats_card(stats: &DetailedStats, tool_filter: Option<&str>, color: bool) -> String {
    let bold = if color { "\x1b[1m" } else { "" };
    let dim = if color { "\x1b[2m" } else { "" };
    let cyan = if color { "\x1b[36m" } else { "" };
    let green = if color { "\x1b[32m" } else { "" };
    let yellow = if color { "\x1b[33m" } else { "" };
    let reset = if color { "\x1b[0m" } else { "" };

    let s = &stats.total;
    let saved = s.raw_bytes.saturating_sub(s.compacted_bytes);
    let pct = (saved * 100).checked_div(s.raw_bytes).unwrap_or(0);
    let est_tokens = saved / 4;
    let est_usd = (est_tokens as f64 / 1_000_000.0) * EST_DOLLARS_PER_M_TOKENS;
    let pct_color = if pct >= 70 {
        green
    } else if pct >= 35 {
        yellow
    } else {
        dim
    };

    let title = match tool_filter {
        Some(t) => format!("tokrim v{} · stats ({t})", env!("CARGO_PKG_VERSION")),
        None => format!("tokrim v{} · savings summary", env!("CARGO_PKG_VERSION")),
    };
    let rule = "──────────────────────────────────────────────────────────────────";

    let mut out = String::new();
    out.push_str(&format!("{bold}{cyan}{title}{reset}\n"));
    out.push_str(&format!("{dim}{rule}{reset}\n"));
    out.push_str(&format!(
        "  {dim}Runs{reset}      {:>10}      {dim}Raw{reset}     {:>10}\n",
        fmt_count(s.runs),
        fmt_bytes(s.raw_bytes)
    ));
    out.push_str(&format!(
        "  {dim}Spills{reset}    {:>10}      {dim}Out{reset}     {:>10}\n",
        fmt_count(stats.total_spills),
        fmt_bytes(s.compacted_bytes)
    ));
    out.push_str(&format!(
        "  {dim}Tokens{reset}    {:>10}      {dim}Saved{reset}   {:>10}\n",
        format!("~{}", fmt_tokens(est_tokens)),
        fmt_bytes(saved)
    ));
    out.push_str(&format!(
        "  {dim}Est. ${reset}    {:>10}      {dim}Cut{reset}     {pct_color}{} {:>3}%{reset}\n",
        format!("${est_usd:.2}"),
        render_bar(pct, 10),
        pct
    ));

    if !stats.by_tool.is_empty() {
        out.push_str(&format!("{dim}{rule}{reset}\n"));
        out.push_str(&format!(
            "  {dim}{:<14} {:>5} {:>6} {:>9} {:>9} {:>9}  {}{reset}\n",
            "Tool", "Runs", "Spill", "Raw", "Out", "Saved", "Cut"
        ));
        for t in &stats.by_tool {
            let ts = t.raw_bytes.saturating_sub(t.compacted_bytes);
            let tp = (ts * 100).checked_div(t.raw_bytes).unwrap_or(0);
            let bar_col = if tp >= 70 {
                green
            } else if tp >= 35 {
                yellow
            } else {
                dim
            };
            out.push_str(&format!(
                "  {bold}{:<14}{reset} {:>5} {:>6} {:>9} {:>9} {:>9}  {bar_col}{} {:>3}%{reset}\n",
                t.tool,
                fmt_count(t.runs),
                fmt_count(t.spills),
                fmt_bytes(t.raw_bytes),
                fmt_bytes(t.compacted_bytes),
                fmt_bytes(ts),
                render_bar(tp, 10),
                tp
            ));
        }
    } else if s.runs == 0 {
        out.push_str(&format!(
            "\n  {dim}No runs recorded yet. Run commands via `tkr` to start tracking.{reset}\n"
        ));
    }

    out.push_str(&format!("{dim}{rule}{reset}\n"));
    let mut foot = format!("{dim}Est. tokens = saved bytes / 4 · Est. $ = @$1/1M input tokens");
    if stats.legacy_runs > 0 {
        foot.push_str(&format!(
            " · {} legacy run(s) without tool tag",
            fmt_count(stats.legacy_runs)
        ));
    }
    foot.push_str(&format!("{reset}\n"));
    out.push_str(&foot);
    out
}

fn print_json(path: &Path, stats: &DetailedStats, tool_filter: Option<&str>) {
    let s = &stats.total;
    let saved = s.raw_bytes.saturating_sub(s.compacted_bytes);
    let pct = (saved * 100).checked_div(s.raw_bytes).unwrap_or(0);
    let est_tokens_saved = saved / 4;
    let est_usd = (est_tokens_saved as f64 / 1_000_000.0) * EST_DOLLARS_PER_M_TOKENS;

    let tools: Vec<_> = stats
        .by_tool
        .iter()
        .map(|t| {
            let ts = t.raw_bytes.saturating_sub(t.compacted_bytes);
            let tp = (ts * 100).checked_div(t.raw_bytes).unwrap_or(0);
            json!({
                "tool": t.tool,
                "runs": t.runs,
                "spills": t.spills,
                "raw_bytes": t.raw_bytes,
                "compacted_bytes": t.compacted_bytes,
                "saved_bytes": ts,
                "saved_pct": tp,
                "est_tokens_saved": ts / 4,
            })
        })
        .collect();

    let payload = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "path": path.to_string_lossy(),
        "tool_filter": tool_filter,
        "runs": s.runs,
        "spills": stats.total_spills,
        "legacy_runs": stats.legacy_runs,
        "raw_bytes": s.raw_bytes,
        "compacted_bytes": s.compacted_bytes,
        "saved_bytes": saved,
        "saved_pct": pct,
        "est_tokens_saved": est_tokens_saved,
        "est_usd_saved": (est_usd * 10_000.0).round() / 10_000.0,
        "by_tool": tools,
    });
    println!("{}", serde_json::to_string_pretty(&payload).unwrap());
}

fn parse_tool_filter(args: &[String]) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--tool" && i + 1 < args.len() {
            return Some(args[i + 1].clone());
        }
        if let Some(val) = args[i].strip_prefix("--tool=") {
            return Some(val.to_string());
        }
        i += 1;
    }
    None
}

fn render_bar(pct: u64, width: usize) -> String {
    let clamped = pct.min(100) as usize;
    let filled = (clamped * width + 50) / 100;
    let empty = width.saturating_sub(filled);
    format!("{}{}", "█".repeat(filled), "░".repeat(empty))
}

fn fmt_count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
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
