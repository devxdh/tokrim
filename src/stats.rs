//! Persistent byte, token, and `.raw` spill tracker with clean terminal UI (`tkr stats`).
//!
//! Each run appends one TSV line (`raw_bytes\tcompacted_bytes\ttool\tspilled\tunix_secs`)
//! to `stats.tsv` (legacy 2-, 3-, and 4-column rows remain fully readable) so concurrent runs
//! stay safe with no extra dependencies or daemons.
//!
//! Only locally verified metrics are displayed here (bytes, `.raw` spills, rough `bytes / 4`
//! token estimates). Cost figures are uncached input-token estimates based on `--rate`.
//! End-to-end provider API tokens and agent retry/grep counts live strictly in
//! `scripts/bench/agent_eval.py`.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;

mod render;

pub(crate) use render::{fmt_bytes, fmt_rate, fmt_tokens};
pub use render::{
    parse_rate, parse_since, render_share_card, render_stats_card, render_stats_card_with_opts,
    render_svg_card, resolve_unique_card_path,
};

use render::{export_svg_to_png, print_json};

/// Default reference input-token price ($ per 1M tokens) for rough cost-saved estimates.
const EST_DOLLARS_PER_M_TOKENS: f64 = 1.00;

/// Built-in uncached input-token pricing presets ($ per 1M tokens).
/// Rates are approximate global standard tier prices and can be overridden with `--rate <$/1M>`.
pub(crate) const MODEL_RATES: &[(&str, f64)] = &[
    // Anthropic Claude
    ("haiku", 0.10),
    ("sonnet", 2.00),
    ("opus", 4.00),
    ("claude-haiku-4-5", 0.80),
    ("claude-sonnet-4-6", 3.00),
    ("claude-opus-4-6", 15.00),
    // Google Gemini
    ("flash", 0.30),
    ("pro", 1.25),
    ("gemini-2.5-flash", 0.30),
    ("gemini-2.5-pro", 1.25),
    ("helium", 1.50),
    ("hydrogen", 1.50),
    ("neon", 3.00),
    ("carbon", 4.00),
    // OpenAI GPT
    ("gpt-5", 1.25),
    ("gpt-5-mini", 0.25),
    ("gpt-4o", 2.50),
    ("fable", 8.00),
    ("luna", 0.10),
    ("sol", 2.00),
    ("astra", 8.00),
];

/// Resolved `--rate` configuration for cost-saved estimates.
#[derive(Debug, Clone, PartialEq)]
pub struct RateSpec {
    /// Price in USD per 1M uncached input tokens.
    pub per_m_tokens: f64,
    /// Optional preset name when a named model preset was selected.
    pub label: Option<&'static str>,
}

impl Default for RateSpec {
    fn default() -> Self {
        Self {
            per_m_tokens: EST_DOLLARS_PER_M_TOKENS,
            label: None,
        }
    }
}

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
    pub recalls: u64,
    pub raw_bytes: u64,
    pub compacted_bytes: u64,
}

/// Default harness truncation cap (24 KB per command output).
///
/// Harnesses like Claude Code and Antigravity truncate oversized tool results around
/// this threshold anyway, so `tkr stats` also reports "delivered" savings capped at
/// `DELIVERED_CAP_BYTES` to avoid inflating savings on multi-MB dumps.
pub const DELIVERED_CAP_BYTES: u64 = 24_000;

/// Full stats snapshot including per-tool breakdown and `.raw` spills.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DetailedStats {
    pub total: StatsSummary,
    /// Sum of raw bytes capped per run at `DELIVERED_CAP_BYTES` (realistic counterfactual).
    pub delivered_raw_bytes: u64,
    /// Sum of compacted bytes capped per run at `DELIVERED_CAP_BYTES`.
    pub delivered_compacted_bytes: u64,
    pub total_spills: u64,
    pub total_recalls: u64,
    pub legacy_runs: u64,
    pub untimestamped_runs: u64,
    pub by_tool: Vec<ToolStats>,
}

/// Resolves the stats file path under `$XDG_STATE_HOME/tokrim/stats.tsv`
/// (falling back to `$HOME/.local/state/tokrim/stats.tsv` or temp dir).
pub fn default_stats_path() -> PathBuf {
    if let Some(custom) = std::env::var_os("TOKRIM_STATS_FILE").filter(|s| !s.is_empty()) {
        return PathBuf::from(custom);
    }
    if let Ok(state_home) = std::env::var("XDG_STATE_HOME")
        && !state_home.is_empty()
    {
        return PathBuf::from(state_home).join("tokrim").join("stats.tsv");
    }
    #[cfg(windows)]
    {
        if let Some(local_app) = std::env::var_os("LOCALAPPDATA").filter(|s| !s.is_empty()) {
            return PathBuf::from(local_app).join("tokrim").join("stats.tsv");
        }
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

/// Opens an append-only stats file with `0o600` permissions on Unix.
fn open_stats_append(path: &Path) -> io::Result<std::fs::File> {
    let mut opts = OpenOptions::new();
    opts.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path)
}

/// Appends one `(raw_bytes, compacted_bytes)` entry to `path` (legacy 2-column format).
pub fn record_to_path(path: &Path, raw_bytes: usize, compacted_bytes: usize) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let line = format!("{raw_bytes}\t{compacted_bytes}\n");
    let mut file = open_stats_append(path)?;
    file.write_all(line.as_bytes())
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

/// Appends one `(raw_bytes, compacted_bytes, tool, spilled, unix_secs)` entry to `path`.
pub fn record_run_to_path(
    path: &Path,
    tool: &str,
    raw_bytes: usize,
    compacted_bytes: usize,
    spilled: bool,
) -> io::Result<()> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    record_run_at_to_path(path, tool, raw_bytes, compacted_bytes, spilled, ts)
}

/// Appends one entry with an explicit Unix epoch timestamp (seconds) to `path`.
pub fn record_run_at_to_path(
    path: &Path,
    tool: &str,
    raw_bytes: usize,
    compacted_bytes: usize,
    spilled: bool,
    unix_secs: u64,
) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let safe_tool = tool.replace(['\t', '\n', '\r'], "");
    let spill_flag = if spilled { 1 } else { 0 };
    // Format into a single buffer so O_APPEND writes each row in one atomic syscall.
    let line = format!("{raw_bytes}\t{compacted_bytes}\t{safe_tool}\t{spill_flag}\t{unix_secs}\n");
    let mut file = open_stats_append(path)?;
    file.write_all(line.as_bytes())
}

/// Records a local `.raw` recall event for `tool` (backwards-compatible 6-column TSV row).
pub fn record_recall_to_path(path: &Path, tool: &str) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let safe_tool = tool.replace(['\t', '\n', '\r'], "");
    let line = format!("0\t0\t{safe_tool}\t0\t{ts}\t1\n");
    let mut file = open_stats_append(path)?;
    file.write_all(line.as_bytes())
}

/// Reads and sums all recorded entries from `path`.
pub fn read_from_path(path: &Path) -> io::Result<StatsSummary> {
    Ok(read_detailed_from_path(path)?.total)
}

/// Reads totals, `.raw` spills, and per-tool breakdown from `path`.
/// Supports 2-column (`raw\tout`), 3-column (`raw\tout\ttool`), 4-column
/// (`raw\tout\ttool\tspilled`), and 5-column (`raw\tout\ttool\tspilled\tunix_secs`) TSV rows.
pub fn read_detailed_from_path(path: &Path) -> io::Result<DetailedStats> {
    read_detailed_since_from_path(path, None)
}

/// Reads stats optionally filtered to rows with `unix_secs >= cutoff_epoch`.
/// Rows without a timestamp are counted in `untimestamped_runs` and skipped when filtering.
pub fn read_detailed_since_from_path(
    path: &Path,
    cutoff_epoch: Option<u64>,
) -> io::Result<DetailedStats> {
    if !path.exists() {
        return Ok(DetailedStats::default());
    }
    let content = fs::read_to_string(path)?;
    let mut total = StatsSummary::default();
    let mut delivered_raw_bytes = 0u64;
    let mut delivered_compacted_bytes = 0u64;
    let mut total_spills = 0u64;
    let mut total_recalls = 0u64;
    let mut legacy_runs = 0u64;
    let mut untimestamped_runs = 0u64;
    let mut map: BTreeMap<String, (u64, u64, u64, u64, u64)> = BTreeMap::new();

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
        let ts_opt = parts.next().and_then(|v| v.parse::<u64>().ok());
        let is_recall = parts.next().is_some_and(|v| v == "1");

        if let Some(cutoff) = cutoff_epoch {
            match ts_opt {
                Some(ts) if ts >= cutoff => {}
                Some(_) => continue,
                None => {
                    untimestamped_runs += 1;
                    continue;
                }
            }
        }

        if is_recall {
            total_recalls += 1;
            if let Some(tool) = tool_opt {
                let entry = map.entry(tool.to_string()).or_insert((0, 0, 0, 0, 0));
                entry.4 += 1;
            }
            continue;
        }

        total.runs += 1;
        total.raw_bytes += r;
        total.compacted_bytes += c;
        delivered_raw_bytes += r.min(DELIVERED_CAP_BYTES);
        delivered_compacted_bytes += c.min(DELIVERED_CAP_BYTES);
        if spilled {
            total_spills += 1;
        }

        if let Some(tool) = tool_opt {
            let entry = map.entry(tool.to_string()).or_insert((0, 0, 0, 0, 0));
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
            |(tool, (runs, spills, raw_bytes, compacted_bytes, recalls))| ToolStats {
                tool,
                runs,
                spills,
                recalls,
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
        delivered_raw_bytes,
        delivered_compacted_bytes,
        total_spills,
        total_recalls,
        legacy_runs,
        untimestamped_runs,
        by_tool,
    })
}

/// Default output filename when exporting a PNG savings card without `--out`.
pub const DEFAULT_CARD_FILENAME: &str = "tkr-stats.png";

/// Runs `tkr stats [--reset] [--json] [--tool <name>] [--since <24h|7d|30d>] [--rate <$/1M|model>] [--share|--markdown] [--card] [--svg] [--png] [--out <path>] [--no-color]`.
pub fn run_stats(args: &[String]) -> i32 {
    if args.iter().any(|a| matches!(a.as_str(), "--help" | "-h")) {
        println!(
            "Usage: tkr stats [OPTIONS]\n\n\
             Shows locally recorded byte, token, and .raw spill savings.\n\n\
             Options:\n  \
               --tool <name>     Show stats for a single tool\n  \
               --since <window>  Filter recent runs (e.g. 24h, 7d, 30d, 60m, all)\n  \
               --rate <val>      Uncached $/1M input tokens or preset (helium, hydrogen, neon,\n  \
                                 carbon, haiku, sonnet, opus, fable, luna, sol, astra)\n  \
               --share           Print a compact shareable Markdown summary card\n  \
               --markdown        Alias for --share\n  \
               --card            Save a shareable PNG savings card (default: tkr-stats.png; add --svg for SVG)\n  \
               --svg             Output SVG instead of PNG (prints to stdout unless --out is set)\n  \
               --png             Render a high-DPI PNG savings card (uses rsvg-convert/magick/inkscape)\n  \
               --out <path>      Write card output to a file path (auto-suffixes if file exists)\n  \
               --json            Emit structured JSON output\n  \
               --no-color        Disable ANSI colors\n  \
               --reset           Clear recorded stats"
        );
        return 0;
    }

    let path = default_stats_path();
    let mut as_json = false;
    let mut as_share = false;
    let mut as_card = false;
    let mut as_svg = false;
    let mut as_png = false;
    let mut no_color = false;
    let mut do_reset = false;
    let mut out_path: Option<String> = None;
    let mut tool_filter: Option<String> = None;
    let mut since_arg: Option<String> = None;
    let mut rate_arg: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--json" => as_json = true,
            "--share" | "--markdown" => as_share = true,
            "--card" => as_card = true,
            "--svg" => as_svg = true,
            "--png" => as_png = true,
            "--no-color" => no_color = true,
            "--reset" => do_reset = true,
            "--out" | "--tool" | "--since" | "--rate" => {
                let Some(val) = args.get(i + 1).filter(|v| !v.starts_with('-')) else {
                    eprintln!("tkr stats: missing value for {arg}");
                    return 2;
                };
                match arg {
                    "--out" => out_path = Some(val.clone()),
                    "--tool" => tool_filter = Some(val.clone()),
                    "--since" => since_arg = Some(val.clone()),
                    "--rate" => rate_arg = Some(val.clone()),
                    _ => unreachable!(),
                }
                i += 1;
            }
            _ if arg.starts_with("--out=") => out_path = Some(arg["--out=".len()..].to_string()),
            _ if arg.starts_with("--tool=") => {
                tool_filter = Some(arg["--tool=".len()..].to_string())
            }
            _ if arg.starts_with("--since=") => {
                since_arg = Some(arg["--since=".len()..].to_string())
            }
            _ if arg.starts_with("--rate=") => rate_arg = Some(arg["--rate=".len()..].to_string()),
            other => {
                let flags = [
                    "--tool",
                    "--since",
                    "--rate",
                    "--share",
                    "--markdown",
                    "--card",
                    "--svg",
                    "--png",
                    "--out",
                    "--json",
                    "--no-color",
                    "--reset",
                    "--help",
                ];
                if let Some(sug) = crate::ui::did_you_mean(other, &flags) {
                    eprintln!("tkr stats: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr stats: unknown option '{other}'");
                }
                return 2;
            }
        }
        i += 1;
    }

    if do_reset {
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

    let (since_label, cutoff_epoch) = match since_arg.as_deref() {
        Some(raw) => match parse_since(raw) {
            Ok((label, secs)) => {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                (Some(label), secs.map(|d| now.saturating_sub(d)))
            }
            Err(msg) => {
                eprintln!("tkr stats: {msg}");
                return 2;
            }
        },
        None => (None, None),
    };

    let rate = match rate_arg.as_deref() {
        Some(raw) => match parse_rate(raw) {
            Ok(spec) => spec,
            Err(msg) => {
                eprintln!("tkr stats: {msg}");
                return 2;
            }
        },
        None => RateSpec::default(),
    };

    let mut stats = match read_detailed_since_from_path(&path, cutoff_epoch) {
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
        let mut recalls = 0u64;
        for t in &stats.by_tool {
            total.runs += t.runs;
            total.raw_bytes += t.raw_bytes;
            total.compacted_bytes += t.compacted_bytes;
            spills += t.spills;
            recalls += t.recalls;
        }
        stats.delivered_raw_bytes = total
            .raw_bytes
            .min(total.runs.saturating_mul(DELIVERED_CAP_BYTES));
        stats.delivered_compacted_bytes = total
            .compacted_bytes
            .min(total.runs.saturating_mul(DELIVERED_CAP_BYTES));
        stats.total = total;
        stats.total_spills = spills;
        stats.total_recalls = recalls;
        stats.legacy_runs = 0;
        stats.untimestamped_runs = 0;
    }

    if as_json {
        print_json(
            &path,
            &stats,
            tool_filter.as_deref(),
            since_label.as_deref(),
            &rate,
        );
        return 0;
    }

    let out_is_svg = out_path
        .as_deref()
        .is_some_and(|p| p.to_ascii_lowercase().ends_with(".svg"));
    let out_is_png = out_path
        .as_deref()
        .is_some_and(|p| p.to_ascii_lowercase().ends_with(".png"));

    let wants_card = as_card || as_svg || as_png || out_is_png || out_is_svg;
    let wants_svg = !as_png && (as_svg || (out_is_svg && !out_is_png));

    if wants_card {
        let svg = render_svg_card(
            &stats,
            tool_filter.as_deref(),
            since_label.as_deref(),
            &rate,
        );
        if !wants_svg {
            let requested = Path::new(out_path.as_deref().unwrap_or(DEFAULT_CARD_FILENAME));
            let dest = resolve_unique_card_path(requested);
            return match export_svg_to_png(&svg, &dest) {
                Ok(tool_used) => {
                    eprintln!(
                        "Wrote PNG savings card to {} (via {tool_used})",
                        dest.display()
                    );
                    0
                }
                Err(msg) => {
                    eprintln!("tkr stats: {msg}");
                    1
                }
            };
        }
        if let Some(ref dest) = out_path {
            let dest = resolve_unique_card_path(Path::new(dest));
            if let Err(e) = fs::write(&dest, svg.as_bytes()) {
                eprintln!("tkr stats: failed to write {}: {}", dest.display(), e);
                return 1;
            }
            eprintln!("Wrote SVG savings card to {}", dest.display());
        } else {
            print!("{svg}");
        }
        return 0;
    }

    if as_share {
        print!(
            "{}",
            render_share_card(
                &stats,
                tool_filter.as_deref(),
                since_label.as_deref(),
                &rate
            )
        );
        return 0;
    }

    let use_color = !no_color
        && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
        && io::stdout().is_terminal();
    print!(
        "{}",
        render_stats_card_with_opts(
            &stats,
            tool_filter.as_deref(),
            since_label.as_deref(),
            &rate,
            use_color
        )
    );
    0
}
