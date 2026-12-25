//! Read-only session history scanner (`tkr discover`) that finds commands you
//! ran recently that `tkr` could have compacted.
//!
//! Scans local JSONL logs from Claude Code (`~/.claude/projects/**/*.jsonl`) and
//! Antigravity (`~/.gemini/antigravity-cli/brain/**/.system_generated/logs/transcript.jsonl`)
//! using `tokrim`'s own [`crate::hook::rewrite_command`] classifier. Zero network calls,
//! zero file writes, zero telemetry.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};

use crate::hook;
use crate::init;
use crate::ui;

/// Aggregated discovery summary across scanned session logs.
#[derive(Debug, Default, Clone)]
pub struct DiscoverReport {
    pub files_scanned: usize,
    pub total_commands: usize,
    pub already_wrapped: usize,
    pub missed_total: usize,
    /// `WebFetch` / `mcp__*` tool calls covered by Claude Code `PostToolUse`.
    pub posthook_eligible: usize,
    /// Built-in file/search calls (`Read`, `Edit`, `Write`, `Grep`, `Glob`) that CLI hooks never touch.
    pub builtin_file_tools: usize,
    pub top_missed: Vec<(String, usize)>,
}

/// CLI entrypoint for `tkr discover [--since <days>d] [--json] [--no-color]`.
pub fn run_discover(args: &[String]) -> i32 {
    if args.iter().any(|a| matches!(a.as_str(), "--help" | "-h")) {
        println!(
            "Usage: tkr discover [--days <N>] [--json] [--no-color]\n\n\
             Scans local Claude Code and Antigravity session logs (read-only) and shows\n\
             which commands tkr could have compacted."
        );
        return 0;
    }

    let as_json = args.iter().any(|a| a == "--json");
    let no_color = args.iter().any(|a| a == "--no-color");
    let mut days: u64 = 7;

    let mut i = 0;
    while i < args.len() {
        if args[i] == "--days"
            && let Some(v) = args.get(i + 1).and_then(|s| s.parse::<u64>().ok())
        {
            days = v.max(1);
            i += 1;
        }
        i += 1;
    }

    let Some(home) = init::home_dir() else {
        eprintln!("tkr discover: could not determine home directory");
        return 1;
    };

    let files = collect_session_files(&home, days);
    let report = scan_session_files(&files, 12);

    if as_json {
        let top: Vec<Value> = report
            .top_missed
            .iter()
            .map(|(cmd, count)| json!({ "command": cmd, "count": count }))
            .collect();
        let payload = json!({
            "days": days,
            "files_scanned": report.files_scanned,
            "total_commands": report.total_commands,
            "already_wrapped": report.already_wrapped,
            "missed_total": report.missed_total,
            "posthook_eligible": report.posthook_eligible,
            "builtin_file_tools": report.builtin_file_tools,
            "top_missed": top,
        });
        println!("{}", serde_json::to_string_pretty(&payload).unwrap());
        return 0;
    }

    let p = ui::Palette::for_stdout(no_color);
    println!(
        "{}tkr discover{} (last {days}d · {} session file(s) scanned, read-only)\n",
        p.bold, p.reset, report.files_scanned
    );
    if report.total_commands == 0 {
        println!("No shell commands found in local session logs.");
        return 0;
    }
    println!(
        "  Total shell calls:   {}\n  Already using tkr:   {}{}{}\n  Missed by tkr:       {}{}{}",
        report.total_commands,
        p.green,
        report.already_wrapped,
        p.reset,
        if report.missed_total > 0 {
            p.yellow
        } else {
            p.green
        },
        report.missed_total,
        p.reset
    );
    let total_all = report.total_commands + report.posthook_eligible + report.builtin_file_tools;
    let touchable = report.already_wrapped + report.missed_total + report.posthook_eligible;
    let ceiling_pct = (touchable * 100).checked_div(total_all).unwrap_or(0);
    if total_all > 0 {
        let uncovered_shell = report
            .total_commands
            .saturating_sub(report.already_wrapped + report.missed_total);
        println!(
            "\n{}Surface breakdown (honest ceiling: {}% of {} tool calls):{}",
            p.bold, ceiling_pct, total_all, p.reset
        );
        println!(
            "  Shell (tkr covers):         {}\n  Shell (uncovered/skipped):  {}\n  PostToolUse (MCP/WebFetch): {}\n  Built-in (Read/Edit/Grep):  {} (outside CLI hooks)",
            report.already_wrapped + report.missed_total,
            uncovered_shell,
            report.posthook_eligible,
            report.builtin_file_tools
        );
    }
    if !report.top_missed.is_empty() {
        println!("\n{}Top missed commands:{}", p.bold, p.reset);
        for (cmd, count) in &report.top_missed {
            println!("  {:>4}x  {cmd}", count);
        }
        println!(
            "\nTip: run {}tkr init --hook{} to wrap these automatically.",
            p.bold, p.reset
        );
    }
    0
}

/// Scans `files` for shell command invocations and classifies them with `hook::rewrite_command`.
pub fn scan_session_files(files: &[PathBuf], top_n: usize) -> DiscoverReport {
    let mut report = DiscoverReport::default();
    let mut missed_counts: BTreeMap<String, usize> = BTreeMap::new();

    for path in files {
        let Ok(content) = fs::read_to_string(path) else {
            continue;
        };
        report.files_scanned += 1;
        for line in content.lines() {
            let Ok(val) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            let mut cmds = Vec::new();
            extract_tool_activity(&val, &mut cmds, &mut report);
            for cmd in cmds {
                let trimmed = cmd.trim();
                if trimmed.is_empty() {
                    continue;
                }
                report.total_commands += 1;
                let first_tok = trimmed.split_whitespace().next().unwrap_or("");
                let base = first_tok.rsplit(['/', '\\']).next().unwrap_or(first_tok);
                if base == "tkr" || base == "tkr.exe" {
                    report.already_wrapped += 1;
                    continue;
                }
                if hook::rewrite_command(trimmed).is_some() {
                    report.missed_total += 1;
                    let key = summarize_command(trimmed);
                    *missed_counts.entry(key).or_insert(0) += 1;
                }
            }
        }
    }

    let mut items: Vec<(String, usize)> = missed_counts.into_iter().collect();
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    items.truncate(top_n);
    report.top_missed = items;
    report
}

fn summarize_command(cmd: &str) -> String {
    let mut parts = cmd.split_whitespace();
    let first = parts.next().unwrap_or(cmd);
    match parts.next() {
        Some(sub) if !sub.starts_with('-') => format!("{first} {sub}"),
        _ => first.to_string(),
    }
}

fn extract_tool_activity(val: &Value, out: &mut Vec<String>, report: &mut DiscoverReport) {
    match val {
        Value::Object(map) => {
            if let Some(name) = map.get("name").and_then(Value::as_str) {
                if matches!(name, "Bash" | "run_command" | "shell")
                    && let Some(input) = map.get("input").or_else(|| map.get("args"))
                {
                    if let Some(cmd) = input.get("command").and_then(Value::as_str) {
                        out.push(cmd.to_string());
                    }
                    if let Some(cmd) = input.get("CommandLine").and_then(Value::as_str) {
                        out.push(cmd.to_string());
                    }
                } else if name == "WebFetch" || name.starts_with("mcp__") {
                    report.posthook_eligible += 1;
                } else if matches!(
                    name,
                    "Read" | "Edit" | "Write" | "MultiEdit" | "Grep" | "Glob"
                ) {
                    report.builtin_file_tools += 1;
                }
            }
            for v in map.values() {
                if v.is_object() || v.is_array() {
                    extract_tool_activity(v, out, report);
                }
            }
        }
        Value::Array(arr) => {
            for item in arr {
                extract_tool_activity(item, out, report);
            }
        }
        _ => {}
    }
}

fn collect_session_files(home: &Path, days: u64) -> Vec<PathBuf> {
    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(days.saturating_mul(86_400)))
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let mut files = Vec::new();
    let roots = [
        home.join(".claude").join("projects"),
        home.join(".gemini").join("antigravity-cli").join("brain"),
    ];
    for root in roots {
        if root.is_dir() {
            walk_jsonl(&root, 0, cutoff, &mut files);
        }
    }
    files
}

fn walk_jsonl(dir: &Path, depth: usize, cutoff: SystemTime, out: &mut Vec<PathBuf>) {
    if depth > 6 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_jsonl(&path, depth + 1, cutoff, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("jsonl")
            && let Ok(meta) = entry.metadata()
            && meta.modified().is_ok_and(|m| m >= cutoff)
        {
            out.push(path);
        }
    }
}
