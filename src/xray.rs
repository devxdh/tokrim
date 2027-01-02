//! Unified cross-harness waste & turn-budget diagnostic (`tkr xray`).
//!
//! Scans local coding-agent session logs read-only (zero hooks, zero network, $0)
//! to show *where* tokens, rate limits, and turns actually went: full reads,
//! host truncations, `edit_file` mismatch recovery loops, repeated shell calls,
//! secret hits, and true `.raw` recalls — with optional `--svg` share card export.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::discover;
use crate::init;
use crate::sessions;
use crate::ui;

/// Aggregated cross-harness X-ray summary.
#[derive(Debug, Default, Clone)]
pub struct XrayReport {
    pub days: u64,
    pub total_sessions: usize,
    pub sessions_by_agent: Vec<(String, usize)>,
    pub edit_mismatches: usize,
    pub edit_mismatch_followed_by_read: usize,
    pub truncations_in_logs: usize,
    pub large_reads: usize,
    pub secret_redactions: usize,
    pub repeat_commands: usize,
    pub shell_covered: usize,
    pub shell_total: usize,
    pub builtin_file_tools: usize,
    pub posthook_eligible: usize,
    pub raw_recalls: usize,
    pub raw_recalls_by_tool: Vec<(String, usize)>,
    pub touched_raw_chars: usize,
    pub touched_after_chars: usize,
    pub top_large_reads: Vec<(String, usize)>,
}

/// CLI entrypoint for `tkr xray [--days <N>] [--agent <name>] [--svg] [--out <path>] [--json] [--no-color]`.
pub fn run_xray(args: &[String]) -> i32 {
    let mut days = 7u64;
    let mut agent_filter: Option<String> = None;
    let mut emit_svg = false;
    let mut out_path: Option<PathBuf> = None;
    let mut as_json = false;
    let mut no_color = false;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                println!(
                    "Usage: tkr xray [--days <N>] [--agent <name>] [--svg] [--out <path>] [--json] [--no-color]\n\n\
                     Show where tokens, truncations, retries, and secrets go across local agent\n\
                     sessions (read-only, offline)."
                );
                return 0;
            }
            "--days" | "-d" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr xray: missing value for --days");
                    return 2;
                };
                match v.parse::<u64>() {
                    Ok(n) if n >= 1 => days = n,
                    _ => {
                        eprintln!("tkr xray: invalid --days '{v}'");
                        return 2;
                    }
                }
                i += 1;
            }
            s if s.starts_with("--days=") => {
                let v = &s["--days=".len()..];
                match v.parse::<u64>() {
                    Ok(n) if n >= 1 => days = n,
                    _ => {
                        eprintln!("tkr xray: invalid --days '{v}'");
                        return 2;
                    }
                }
            }
            "--agent" | "-a" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr xray: missing value for --agent");
                    return 2;
                };
                agent_filter = Some(sessions::normalize_agent_name(v));
                i += 1;
            }
            s if s.starts_with("--agent=") => {
                agent_filter = Some(sessions::normalize_agent_name(&s["--agent=".len()..]));
            }
            "--svg" => emit_svg = true,
            "--out" | "-o" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr xray: missing value for --out");
                    return 2;
                };
                out_path = Some(PathBuf::from(v));
                i += 1;
            }
            s if s.starts_with("--out=") => {
                out_path = Some(PathBuf::from(&s["--out=".len()..]));
            }
            "--json" => as_json = true,
            "--no-color" => no_color = true,
            other => {
                let flags = [
                    "--days",
                    "--agent",
                    "--svg",
                    "--out",
                    "--json",
                    "--no-color",
                    "--help",
                ];
                if let Some(sug) = ui::did_you_mean(other, &flags) {
                    eprintln!("tkr xray: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr xray: unknown option '{other}'");
                }
                return 2;
            }
        }
        i += 1;
    }

    let Some(home) = init::home_dir() else {
        eprintln!("tkr xray: unable to resolve HOME directory");
        return 1;
    };

    let report = build_xray_report(&home, days, agent_filter.as_deref());

    if emit_svg {
        let svg = render_xray_svg(&report);
        let dest = out_path.unwrap_or_else(|| PathBuf::from("tkr-xray.svg"));
        if let Err(e) = init::rules::write_file_atomic(&dest, svg.as_bytes()) {
            eprintln!("tkr xray: failed to write '{}': {e}", dest.display());
            return 1;
        }
        println!("Saved X-ray card: {}", dest.display());
        return 0;
    }

    if as_json {
        let payload = json!({
            "days": report.days,
            "total_sessions": report.total_sessions,
            "sessions_by_agent": report
                .sessions_by_agent
                .iter()
                .map(|(a, n)| json!({ "agent": a, "count": n }))
                .collect::<Vec<_>>(),
            "edit_mismatches": report.edit_mismatches,
            "edit_mismatch_followed_by_read": report.edit_mismatch_followed_by_read,
            "truncations_in_logs": report.truncations_in_logs,
            "large_reads": report.large_reads,
            "secret_redactions": report.secret_redactions,
            "repeat_commands": report.repeat_commands,
            "shell_covered": report.shell_covered,
            "shell_total": report.shell_total,
            "builtin_file_tools": report.builtin_file_tools,
            "posthook_eligible": report.posthook_eligible,
            "raw_recalls": report.raw_recalls,
            "raw_recalls_by_tool": report
                .raw_recalls_by_tool
                .iter()
                .map(|(t, c)| json!({ "tool": t, "count": c }))
                .collect::<Vec<_>>(),
            "touched_raw_chars": report.touched_raw_chars,
            "touched_after_chars": report.touched_after_chars,
        });
        println!("{}", serde_json::to_string_pretty(&payload).unwrap());
        return 0;
    }

    let p = ui::Palette::for_stdout(no_color);
    println!(
        "{}tkr xray{} (last {}d · {} sessions across {} harness(es), read-only)\n",
        p.bold,
        p.reset,
        report.days,
        report.total_sessions,
        report.sessions_by_agent.len()
    );
    if !report.sessions_by_agent.is_empty() {
        let parts: Vec<String> = report
            .sessions_by_agent
            .iter()
            .map(|(a, c)| format!("{a}:{c}"))
            .collect();
        println!("  Sessions by agent:       {}", parts.join(" · "));
    }
    let total_calls = report.shell_total + report.builtin_file_tools + report.posthook_eligible;
    let slice_pct = report
        .touched_raw_chars
        .saturating_sub(report.touched_after_chars)
        .checked_mul(100)
        .and_then(|n| n.checked_div(report.touched_raw_chars))
        .unwrap_or(0);
    println!("\n{}Top Context & Turn Waste Signals:{}", p.bold, p.reset);
    println!(
        "  Large reads (>=12KB/300L): {}{}{}\n  Host truncations seen:     {}{}{}\n  Edit mismatch retries:     {} ({} followed by read_file)\n  Back-to-back repeats:      {}\n  Secret hits redacted:      {}\n  True .raw recalls:         {}",
        p.yellow,
        report.large_reads,
        p.reset,
        p.yellow,
        report.truncations_in_logs,
        p.reset,
        report.edit_mismatches,
        report.edit_mismatch_followed_by_read,
        report.repeat_commands,
        report.secret_redactions,
        report.raw_recalls
    );
    if !report.raw_recalls_by_tool.is_empty() {
        let parts: Vec<String> = report
            .raw_recalls_by_tool
            .iter()
            .take(5)
            .map(|(t, c)| format!("{t}:{c}"))
            .collect();
        println!("  Recalls by tool:         {}", parts.join(", "));
    }
    if total_calls > 0 {
        let shell_pct = (report.shell_total * 100)
            .checked_div(total_calls)
            .unwrap_or(0);
        let file_pct = (report.builtin_file_tools * 100)
            .checked_div(total_calls)
            .unwrap_or(0);
        println!(
            "\n{}Surface Split ({total_calls} tool calls):{}",
            p.bold, p.reset
        );
        println!(
            "  Built-in Read/Edit/Grep: {} ({file_pct}%)\n  Shell (run_command/Bash): {} ({shell_pct}%, {slice_pct}% cut on compacted slice)\n  MCP / WebFetch:          {}",
            report.builtin_file_tools, report.shell_total, report.posthook_eligible
        );
    }
    if !report.top_large_reads.is_empty() {
        println!("\n{}Top Full-File Read Sinks:{}", p.bold, p.reset);
        for (path, bytes) in &report.top_large_reads {
            println!("  {:>6.1} KB  {path}", *bytes as f64 / 1024.0);
        }
    }
    println!(
        "\nTip: run {}tkr session list{} to browse sessions, {}tkr handoff --copy{} to switch agents, or {}tkr xray --svg{} to share.",
        p.bold, p.reset, p.bold, p.reset, p.bold, p.reset
    );
    0
}

/// Computes an [`XrayReport`] purely from local session stores under `home`.
pub fn build_xray_report(home: &Path, days: u64, agent_filter: Option<&str>) -> XrayReport {
    let now_s = sessions::now_unix_s();
    // Clamp `days` so `days * 86_400` never wraps to a negative `i64`.
    let window_s = days.min(365_000).saturating_mul(86_400) as i64;
    let cutoff_s = now_s.saturating_sub(window_s);
    let metas: Vec<sessions::SessionMeta> = sessions::discover_all_sessions(home, agent_filter)
        .into_iter()
        .filter(|m| m.updated_unix_s == 0 || m.updated_unix_s >= cutoff_s)
        .collect();

    let mut report = XrayReport {
        days,
        total_sessions: metas.len(),
        ..XrayReport::default()
    };

    let mut agent_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut jsonl_files: Vec<PathBuf> = Vec::new();
    let mut seen_paths = std::collections::BTreeSet::new();

    for m in &metas {
        *agent_counts.entry(m.agent.clone()).or_insert(0) += 1;
        if m.source_path.extension().and_then(|e| e.to_str()) == Some("jsonl")
            && m.source_path.is_file()
            && seen_paths.insert(m.source_path.clone())
        {
            scan_waste_signals(&m.source_path, &mut report);
            jsonl_files.push(m.source_path.clone());
        }
    }

    let mut agents_sorted: Vec<(String, usize)> = agent_counts.into_iter().collect();
    agents_sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    report.sessions_by_agent = agents_sorted;

    if !jsonl_files.is_empty() {
        let disc = discover::scan_session_files(&jsonl_files, 5);
        report.shell_total = disc.total_commands;
        report.shell_covered = disc.already_wrapped + disc.missed_total;
        report.builtin_file_tools = disc.builtin_file_tools;
        report.posthook_eligible = disc.posthook_eligible;

        let rp = discover::replay_session_files(&jsonl_files);
        report.large_reads = report.large_reads.max(rp.large_read_results);
        report.truncations_in_logs = report.truncations_in_logs.max(rp.harness_truncated_in_log);
        report.raw_recalls = rp.raw_recalls;
        report.raw_recalls_by_tool = rp.raw_recalls_by_tool;
        report.touched_raw_chars = rp.touched_raw_chars;
        report.touched_after_chars = rp.touched_after_chars;
        report.top_large_reads = rp.top_large_reads;
    }

    report
}

fn scan_waste_signals(path: &Path, report: &mut XrayReport) {
    let Ok(content) = fs::read_to_string(path) else {
        return;
    };
    let mut last_cmd: Option<String> = None;
    let mut prev_was_edit_err = false;
    for line in content.lines() {
        let Ok(val) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        // Only count redaction markers inside tool outputs, not prompts or source reads.
        if val.get("type").and_then(serde_json::Value::as_str) == Some("GENERIC")
            && val
                .get("content")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|c| c.contains("[REDACTED:"))
        {
            report.secret_redactions += 1;
        }
        // Detect large full-file reads directly from `Showing lines S-E of T` headers on real
        // `GENERIC` tool outputs (never prose/scripts inside `PLANNER_RESPONSE`/`USER_INPUT`),
        // even when compact transcripts trim the raw body below 12 KB.
        if val.get("type").and_then(serde_json::Value::as_str) == Some("GENERIC")
            && let Some(content) = val.get("content").and_then(serde_json::Value::as_str)
            && content
                .lines()
                .take(4)
                .filter_map(parse_showing_lines_span)
                .any(|span| span >= 300)
        {
            report.large_reads += 1;
        }
        if val.get("status").and_then(serde_json::Value::as_str) == Some("ERROR")
            && val
                .get("error")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|e| {
                    let low = e.to_ascii_lowercase();
                    low.contains("target content not found") || low.contains("old_string not found")
                })
        {
            report.edit_mismatches += 1;
            prev_was_edit_err = true;
            continue;
        }
        if let Some(calls) = val.get("tool_calls").and_then(serde_json::Value::as_array) {
            for tc in calls {
                let name = tc
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("");
                if prev_was_edit_err && matches!(name, "read_file" | "Read") {
                    report.edit_mismatch_followed_by_read += 1;
                }
                prev_was_edit_err = false;
                if matches!(name, "run_command" | "Bash") {
                    let cmd = tc
                        .get("args")
                        .and_then(|a| a.get("CommandLine").or_else(|| a.get("command")))
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    if !cmd.is_empty() && last_cmd.as_deref() == Some(cmd.as_str()) {
                        report.repeat_commands += 1;
                    }
                    last_cmd = (!cmd.is_empty()).then_some(cmd);
                } else {
                    last_cmd = None;
                }
            }
        }
    }
}

/// Renders a clean, shareable dark-mode SVG card summarizing `tkr xray`.
pub fn render_xray_svg(report: &XrayReport) -> String {
    let agents = if report.sessions_by_agent.is_empty() {
        "none".to_string()
    } else {
        report
            .sessions_by_agent
            .iter()
            .take(5)
            .map(|(a, c)| format!("{a}: {c}"))
            .collect::<Vec<_>>()
            .join("  ·  ")
    };
    let slice_pct = report
        .touched_raw_chars
        .saturating_sub(report.touched_after_chars)
        .checked_mul(100)
        .and_then(|n| n.checked_div(report.touched_raw_chars))
        .unwrap_or(0);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="680" height="290" viewBox="0 0 680 290">
  <rect width="680" height="290" rx="14" fill="#0d1117" stroke="#30363d" stroke-width="1.5"/>
  <text x="32" y="46" fill="#f0f6fc" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="22" font-weight="700">tkr xray</text>
  <text x="150" y="46" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="14">last {days}d · {sessions} sessions · local only</text>
  <text x="32" y="76" fill="#58a6ff" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="13">{agents}</text>
  <line x1="32" y1="96" x2="648" y2="96" stroke="#21262d" stroke-width="1"/>
  <text x="32" y="132" fill="#e3b341" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="26" font-weight="700">{large_reads}</text>
  <text x="32" y="154" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="12">Full reads ≥12KB</text>
  <text x="200" y="132" fill="#f85149" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="26" font-weight="700">{truncs}</text>
  <text x="200" y="154" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="12">Host truncations</text>
  <text x="368" y="132" fill="#ffa657" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="26" font-weight="700">{edits}</text>
  <text x="368" y="154" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="12">Edit mismatch loops</text>
  <text x="536" y="132" fill="#3fb950" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="26" font-weight="700">{slice_pct}%</text>
  <text x="536" y="154" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="12">Shell slice cut</text>
  <line x1="32" y1="184" x2="648" y2="184" stroke="#21262d" stroke-width="1"/>
  <text x="32" y="216" fill="#c9d1d9" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="13">Secret lines redacted: {secrets}   ·   True .raw recalls: {recalls}   ·   Repeat loops: {repeats}</text>
  <text x="32" y="256" fill="#6e7681" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="12">github.com/devxdh/tokrim  ·  zero cloud, zero LLM, zero telemetry</text>
</svg>
"##,
        days = report.days,
        sessions = report.total_sessions,
        agents = escape_xml(&agents),
        large_reads = report.large_reads,
        truncs = report.truncations_in_logs,
        edits = report.edit_mismatches,
        secrets = report.secret_redactions,
        recalls = report.raw_recalls,
        repeats = report.repeat_commands,
    )
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Parses `Showing lines S-E of T` and returns the returned line span `E - S + 1`.
fn parse_showing_lines_span(line: &str) -> Option<usize> {
    let rest = line.strip_prefix("Showing lines ")?;
    let (range, _after) = rest.split_once(" of ")?;
    let (s, e) = range.split_once('-')?;
    let start: usize = s.trim().parse().ok()?;
    let end: usize = e.trim().parse().ok()?;
    (end >= start).then_some(end - start + 1)
}
