//! Read-only session history scanner (`tkr discover`) that finds commands you
//! ran recently that `tkr` could have compacted.
//!
//! Scans local JSONL logs from Claude Code (`~/.claude/projects/**/*.jsonl`) and
//! Antigravity (`~/.gemini/antigravity-cli/brain/**/.system_generated/logs/transcript.jsonl`)
//! using `tokrim`'s own [`crate::hook::rewrite_command`] classifier. Zero network calls,
//! zero file writes, zero telemetry.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};

use crate::hook;
use crate::init;
use crate::router::{self, JsonProfile, Pipeline, TargetTool};
use crate::stats::DELIVERED_CAP_BYTES;
use crate::transformer;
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

/// Offline transcript replay summary (zero commands executed, zero API spend).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ReplaySummary {
    /// Total paired `tool_use` + `tool_result` entries found with text output.
    pub replayed_results: usize,
    /// Results where `tkr` (`PreToolUse` or `PostToolUse`) would actually compact output.
    pub touched_results: usize,
    /// Uncapped raw character/byte sum across all replayed tool results.
    pub raw_chars: usize,
    /// Realistic baseline capping each result at 24 KB (what Claude Code / AGY actually delivers).
    pub delivered_raw_chars: usize,
    /// Delivered chars after `tkr` compaction (also capped at 24 KB per result).
    pub delivered_after_chars: usize,
    /// Resend-weighted delivered chars (each result weighted by remaining tool steps in its session).
    pub weighted_raw_chars: u128,
    /// Resend-weighted delivered chars after `tkr` compaction.
    pub weighted_after_chars: u128,
    /// Number of >24 KB outputs `tkr` brought under 24 KB (preventing follow-up grep/read turns).
    pub truncations_prevented: usize,
    /// Number of >10 KB outputs `tkr` brought under 10 KB (Antigravity's truncation cliff).
    pub truncations_prevented_10k: usize,
    /// Sum of raw chars on results that `tkr` actually compacted (excludes built-in Read/Edit/Grep).
    pub touched_raw_chars: usize,
    /// Sum of compacted chars on results that `tkr` actually compacted.
    pub touched_after_chars: usize,
    /// Count of recorded tool results already truncated by the host harness in the transcript.
    pub harness_truncated_in_log: usize,
    /// Count of large built-in file reads (>= 12 KB) where `tkr outline` could cut exploration tokens.
    pub large_read_results: usize,
    /// Top files (>= 12 KB) read in full (`(path, max_bytes)`), sorted descending by bytes.
    pub top_large_reads: Vec<(String, usize)>,
    /// Count of results where `tkr` output was larger than raw (target: 0).
    pub grew_count: usize,
    /// True count of tool calls referencing a spilled `tokrim/*.raw` recovery file
    /// (captures `read_file`, `rg`, `grep`, `cat`, `head`, `tail`, and `tkr recall`).
    pub raw_recalls: usize,
    /// Breakdown of `.raw` recalls by upstream tool (`(tool, count)`), sorted descending.
    pub raw_recalls_by_tool: Vec<(String, usize)>,
}

/// CLI entrypoint for `tkr discover [--days <N>] [--replay] [--json] [--no-color]`.
pub fn run_discover(args: &[String]) -> i32 {
    if args.iter().any(|a| matches!(a.as_str(), "--help" | "-h")) {
        println!(
            "Usage: tkr discover [--days <N>] [--replay] [--json] [--no-color]\n\n\
             Scans local Claude Code and Antigravity session logs (read-only) and shows\n\
             which commands tkr could have compacted.\n\n\
             Options:\n  \
             --days <N>   Look back N days (default: 7)\n  \
             --replay     Replay recorded tool outputs offline (24 KB delivered cap)\n  \
             --json       Emit machine-readable JSON\n  \
             --no-color   Disable ANSI colors"
        );
        return 0;
    }

    let mut as_json = false;
    let mut no_color = false;
    let mut do_replay = false;
    let mut days: u64 = 7;

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--json" => as_json = true,
            "--no-color" => no_color = true,
            "--replay" => do_replay = true,
            "--days" => {
                let Some(raw) = args.get(i + 1) else {
                    eprintln!("tkr discover: missing value for --days");
                    return 2;
                };
                match raw.parse::<u64>() {
                    Ok(v) if v >= 1 => days = v,
                    _ => {
                        eprintln!(
                            "tkr discover: invalid --days value '{raw}' (expected a positive integer)"
                        );
                        return 2;
                    }
                }
                i += 1;
            }
            _ if arg.starts_with("--days=") => {
                let raw = &arg["--days=".len()..];
                match raw.parse::<u64>() {
                    Ok(v) if v >= 1 => days = v,
                    _ => {
                        eprintln!(
                            "tkr discover: invalid --days value '{raw}' (expected a positive integer)"
                        );
                        return 2;
                    }
                }
            }
            other => {
                let flags = ["--days", "--replay", "--json", "--no-color", "--help"];
                if let Some(sug) = ui::did_you_mean(other, &flags) {
                    eprintln!("tkr discover: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr discover: unknown option '{other}'");
                }
                return 2;
            }
        }
        i += 1;
    }

    let Some(home) = init::home_dir() else {
        eprintln!("tkr discover: could not determine home directory");
        return 1;
    };

    let files = collect_session_files(&home, days);
    let report = scan_session_files(&files, 12);
    let replay = if do_replay {
        Some(replay_session_files(&files))
    } else {
        None
    };

    if as_json {
        let top: Vec<Value> = report
            .top_missed
            .iter()
            .map(|(cmd, count)| json!({ "command": cmd, "count": count }))
            .collect();
        let mut payload = json!({
            "days": days,
            "files_scanned": report.files_scanned,
            "total_commands": report.total_commands,
            "already_wrapped": report.already_wrapped,
            "missed_total": report.missed_total,
            "posthook_eligible": report.posthook_eligible,
            "builtin_file_tools": report.builtin_file_tools,
            "top_missed": top,
        });
        if let Some(ref rp) = replay {
            let saved = rp
                .delivered_raw_chars
                .saturating_sub(rp.delivered_after_chars);
            let pct = (saved * 100)
                .checked_div(rp.delivered_raw_chars)
                .unwrap_or(0);
            let w_saved = rp
                .weighted_raw_chars
                .saturating_sub(rp.weighted_after_chars);
            let w_pct = (w_saved * 100)
                .checked_div(rp.weighted_raw_chars)
                .unwrap_or(0);
            let touched_saved = rp.touched_raw_chars.saturating_sub(rp.touched_after_chars);
            let touched_pct = (touched_saved * 100)
                .checked_div(rp.touched_raw_chars)
                .unwrap_or(0);
            payload["replay"] = json!({
                "replayed_results": rp.replayed_results,
                "touched_results": rp.touched_results,
                "touched_raw_chars": rp.touched_raw_chars,
                "touched_after_chars": rp.touched_after_chars,
                "touched_saved_pct": touched_pct,
                "raw_chars": rp.raw_chars,
                "delivered_raw_chars": rp.delivered_raw_chars,
                "delivered_after_chars": rp.delivered_after_chars,
                "delivered_saved_pct": pct,
                "weighted_raw_chars": rp.weighted_raw_chars,
                "weighted_after_chars": rp.weighted_after_chars,
                "weighted_saved_pct": w_pct,
                "truncations_prevented": rp.truncations_prevented,
                "truncations_prevented_10k": rp.truncations_prevented_10k,
                "harness_truncated_in_log": rp.harness_truncated_in_log,
                "large_read_results": rp.large_read_results,
                "top_large_reads": rp
                    .top_large_reads
                    .iter()
                    .map(|(path, bytes)| json!({ "path": path, "bytes": bytes }))
                    .collect::<Vec<_>>(),
                "grew_count": rp.grew_count,
                "raw_recalls": rp.raw_recalls,
                "raw_recalls_by_tool": rp
                    .raw_recalls_by_tool
                    .iter()
                    .map(|(tool, count)| json!({ "tool": tool, "count": count }))
                    .collect::<Vec<_>>(),
            });
        }
        println!("{}", serde_json::to_string_pretty(&payload).unwrap());
        return 0;
    }

    let p = ui::Palette::for_stdout(no_color);
    println!(
        "{}tkr discover{} (last {days}d · {} session file(s) scanned, read-only)\n",
        p.bold, p.reset, report.files_scanned
    );
    if report.total_commands == 0 && replay.is_none() {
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
    if let Some(ref rp) = replay {
        let saved = rp
            .delivered_raw_chars
            .saturating_sub(rp.delivered_after_chars);
        let pct = (saved * 100)
            .checked_div(rp.delivered_raw_chars)
            .unwrap_or(0);
        let w_saved = rp
            .weighted_raw_chars
            .saturating_sub(rp.weighted_after_chars);
        let w_pct = (w_saved * 100)
            .checked_div(rp.weighted_raw_chars)
            .unwrap_or(0);
        println!(
            "\n{}Offline transcript replay (24 KB harness cap, $0 cost):{}",
            p.bold, p.reset
        );
        let touched_saved = rp.touched_raw_chars.saturating_sub(rp.touched_after_chars);
        let touched_pct = (touched_saved * 100)
            .checked_div(rp.touched_raw_chars)
            .unwrap_or(0);
        println!(
            "  Replayed tool results:      {} ({} compacted by tkr)\n  Compacted slice savings:    {} -> {} ({}{touched_pct}% saved{})\n  Delivered chars (24KB cap): {} -> {} ({}{pct}% saved{})\n  Resend-weighted chars:      {} -> {} ({}{w_pct}% saved{})\n  >10KB/>24KB trunc avoided:  {}{}{}/{} (already truncated in logs: {})\n  Large Reads (>=12KB):       {} (try `tkr outline` before full reads)\n  True .raw recalls:          {}\n  Outputs grown:              {}",
            rp.replayed_results,
            rp.touched_results,
            rp.touched_raw_chars,
            rp.touched_after_chars,
            p.green,
            p.reset,
            rp.delivered_raw_chars,
            rp.delivered_after_chars,
            p.green,
            p.reset,
            rp.weighted_raw_chars,
            rp.weighted_after_chars,
            p.green,
            p.reset,
            p.cyan,
            rp.truncations_prevented_10k,
            p.reset,
            rp.truncations_prevented,
            rp.harness_truncated_in_log,
            rp.large_read_results,
            rp.raw_recalls,
            rp.grew_count
        );
        if !rp.raw_recalls_by_tool.is_empty() {
            let parts: Vec<String> = rp
                .raw_recalls_by_tool
                .iter()
                .take(6)
                .map(|(t, c)| format!("{t}:{c}"))
                .collect();
            println!("  .raw recalls by tool:       {}", parts.join(", "));
        }
        if !rp.top_large_reads.is_empty() {
            println!("  Largest full reads (try `tkr outline <file>`):");
            for (path, bytes) in &rp.top_large_reads {
                println!("    {:>6.1} KB  {path}", *bytes as f64 / 1024.0);
            }
        }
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
        // Track pending Antigravity `run_command` calls so hook-rewritten executions
        // (`A pre-tool hook changed ...`) are credited to `already_wrapped` rather than `missed`.
        let mut agy_pending_cmds: std::collections::VecDeque<Option<String>> =
            std::collections::VecDeque::new();

        let classify_cmd =
            |cmd: &str,
             hook_rewritten: bool,
             report: &mut DiscoverReport,
             missed_counts: &mut BTreeMap<String, usize>| {
                let trimmed = cmd.trim();
                if trimmed.is_empty() {
                    return;
                }
                report.total_commands += 1;
                // Skip leading `ENV=VAL` assignments (e.g. `TOKRIM_HOOK=1 tkr ...`) before checking `tkr`.
                let mut words = trimmed.split_whitespace().peekable();
                while let Some(&tok) = words.peek() {
                    if let Some((k, _)) = tok.split_once('=')
                        && !k.is_empty()
                        && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    {
                        words.next();
                    } else {
                        break;
                    }
                }
                let first_tok = words.next().unwrap_or("").trim_matches(['"', '\'']);
                let base = first_tok.rsplit(['/', '\\']).next().unwrap_or(first_tok);
                if hook_rewritten || base == "tkr" || base == "tkr.exe" {
                    report.already_wrapped += 1;
                    return;
                }
                if let Some(rewritten) = hook::rewrite_command(trimmed) {
                    report.missed_total += 1;
                    let key = summarize_rewritten_command(&rewritten, trimmed);
                    *missed_counts.entry(key).or_insert(0) += 1;
                }
            };

        for line in content.lines() {
            let Ok(val) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            if val.get("type").and_then(Value::as_str) == Some("PLANNER_RESPONSE")
                && let Some(calls) = val.get("tool_calls").and_then(Value::as_array)
            {
                // Flush any unresolved commands from a prior interrupted turn.
                while let Some(pending) = agy_pending_cmds.pop_front() {
                    if let Some(cmd) = pending {
                        classify_cmd(&cmd, false, &mut report, &mut missed_counts);
                    }
                }
                for call in calls {
                    let Some(name) = call.get("name").and_then(Value::as_str) else {
                        continue;
                    };
                    if matches!(name, "Bash" | "run_command" | "shell") {
                        let cmd = call
                            .get("args")
                            .or_else(|| call.get("input"))
                            .and_then(|a| {
                                a.get("CommandLine")
                                    .or_else(|| a.get("command"))
                                    .and_then(Value::as_str)
                            })
                            .map(unquote_arg);
                        agy_pending_cmds.push_back(cmd);
                    } else {
                        if name == "WebFetch" || name.starts_with("mcp__") {
                            report.posthook_eligible += 1;
                        } else if is_builtin_file_tool(name) {
                            report.builtin_file_tools += 1;
                        }
                        agy_pending_cmds.push_back(None);
                    }
                }
                continue;
            }
            if val.get("type").and_then(Value::as_str) == Some("GENERIC")
                && let Some(pending) = agy_pending_cmds.pop_front()
            {
                if let Some(cmd) = pending {
                    let body = val.get("content").and_then(Value::as_str).unwrap_or("");
                    let hook_rewritten =
                        body.contains("A pre-tool hook changed") || body.contains("[tkr: ");
                    classify_cmd(&cmd, hook_rewritten, &mut report, &mut missed_counts);
                }
                continue;
            }

            let mut cmds = Vec::new();
            extract_tool_activity(&val, &mut cmds, &mut report);
            for cmd in cmds {
                classify_cmd(&cmd, false, &mut report, &mut missed_counts);
            }
        }
        while let Some(pending) = agy_pending_cmds.pop_front() {
            if let Some(cmd) = pending {
                classify_cmd(&cmd, false, &mut report, &mut missed_counts);
            }
        }
    }

    let mut items: Vec<(String, usize)> = missed_counts.into_iter().collect();
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    items.truncate(top_n);
    report.top_missed = items;
    report
}

/// Replays recorded `tool_use` + `tool_result` pairs from session JSONL files offline,
/// simulating `tkr` `PreToolUse` and `PostToolUse` compaction under a 24 KB harness cap.
pub fn replay_session_files(files: &[PathBuf]) -> ReplaySummary {
    let mut summary = ReplaySummary::default();
    let mut large_read_files: BTreeMap<String, usize> = BTreeMap::new();
    let mut recall_counts: BTreeMap<String, usize> = BTreeMap::new();
    let cap = DELIVERED_CAP_BYTES as usize;

    for path in files {
        let Ok(content) = fs::read_to_string(path) else {
            continue;
        };
        let mut uses: HashMap<String, (String, String)> = HashMap::new();
        let mut results: Vec<(String, String)> = Vec::new();
        // Queue of pending Antigravity `PLANNER_RESPONSE.tool_calls` paired sequentially
        // with subsequent `GENERIC` result steps.
        let mut agy_pending: std::collections::VecDeque<(String, String)> =
            std::collections::VecDeque::new();
        let mut agy_seq: usize = 0;

        for line in content.lines() {
            let Ok(val) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            if val.get("type").and_then(Value::as_str) == Some("PLANNER_RESPONSE")
                && let Some(calls) = val.get("tool_calls").and_then(Value::as_array)
            {
                agy_pending.clear();
                for call in calls {
                    if let Some(name) = call.get("name").and_then(Value::as_str) {
                        let cmd = call
                            .get("args")
                            .and_then(|a| {
                                a.get("CommandLine")
                                    .or_else(|| a.get("command"))
                                    .or_else(|| a.get("Path"))
                                    .or_else(|| a.get("file_path"))
                                    .or_else(|| a.get("path"))
                                    .and_then(Value::as_str)
                            })
                            .map(unquote_arg)
                            .unwrap_or_default();
                        record_raw_recalls(&cmd, &mut recall_counts, &mut summary.raw_recalls);
                        agy_pending.push_back((name.to_string(), cmd));
                    }
                }
                continue;
            }
            if val.get("type").and_then(Value::as_str) == Some("GENERIC")
                && let Some((tool_name, cmd)) = agy_pending.pop_front()
            {
                if let Some(raw_content) = val.get("content").and_then(Value::as_str) {
                    let body = extract_agy_output_body(&tool_name, raw_content);
                    if !body.is_empty() {
                        agy_seq += 1;
                        let synth_id = format!("agy-{agy_seq}");
                        uses.insert(synth_id.clone(), (tool_name, cmd));
                        results.push((synth_id, body.to_string()));
                    }
                }
                continue;
            }
            collect_replay_pairs(&val, &mut uses, &mut results);
        }
        // Count Claude Code `tool_use` raw recalls (skipping Antigravity `agy-*` entries already counted above).
        for (id, (_, cmd)) in &uses {
            if !id.starts_with("agy-") {
                record_raw_recalls(cmd, &mut recall_counts, &mut summary.raw_recalls);
            }
        }
        let total_in_session = results.len();
        for (idx, (use_id, raw_out)) in results.into_iter().enumerate() {
            let Some((tool_name, cmd)) = uses.get(&use_id) else {
                continue;
            };
            if raw_out.is_empty() {
                continue;
            }
            summary.replayed_results += 1;
            let raw_len = raw_out.len();
            let remaining_turns = (total_in_session - idx) as u128;
            if is_harness_truncated_stub(&raw_out) {
                summary.harness_truncated_in_log += 1;
            }
            if matches!(tool_name.as_str(), "Read" | "read" | "read_file") && raw_len >= 12_000 {
                summary.large_read_results += 1;
                if !cmd.is_empty() {
                    let entry = large_read_files.entry(cmd.clone()).or_insert(0);
                    if raw_len > *entry {
                        *entry = raw_len;
                    }
                }
            }
            summary.raw_chars += raw_len;
            let deliv_raw = raw_len.min(cap);
            summary.delivered_raw_chars += deliv_raw;
            summary.weighted_raw_chars += (deliv_raw as u128) * remaining_turns;

            let after_len = simulate_offline_compaction(tool_name, cmd, &raw_out);
            if after_len < raw_len {
                summary.touched_results += 1;
                summary.touched_raw_chars += raw_len;
                summary.touched_after_chars += after_len;
            } else if after_len > raw_len {
                summary.grew_count += 1;
            }
            if raw_len > 10_240 && after_len <= 10_240 {
                summary.truncations_prevented_10k += 1;
            }
            if raw_len > cap && after_len <= cap {
                summary.truncations_prevented += 1;
            }
            let deliv_after = after_len.min(cap);
            summary.delivered_after_chars += deliv_after;
            summary.weighted_after_chars += (deliv_after as u128) * remaining_turns;
        }
    }
    let mut top_reads: Vec<(String, usize)> = large_read_files.into_iter().collect();
    top_reads.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    top_reads.truncate(3);
    summary.top_large_reads = top_reads;

    let mut recalls_sorted: Vec<(String, usize)> = recall_counts.into_iter().collect();
    recalls_sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    summary.raw_recalls_by_tool = recalls_sorted;
    summary
}

/// Counts unique `.../tokrim/<tool>-<16hex>.raw` references inside a single tool call's
/// command or file path (captures `read_file`, `rg`, `grep`, `cat`, `head`, `tail`, and `tkr recall`).
fn record_raw_recalls(text: &str, by_tool: &mut BTreeMap<String, usize>, total: &mut usize) {
    let mut seen_in_call: Vec<String> = Vec::new();
    for marker in ["/tokrim/", "\\tokrim\\"] {
        let mut rest = text;
        while let Some(pos) = rest.find(marker) {
            let after = &rest[pos + marker.len()..];
            let end = after
                .find(|c: char| {
                    c.is_whitespace() || matches!(c, '"' | '\'' | '/' | '\\' | ')' | ']' | ',')
                })
                .unwrap_or(after.len());
            let fname = &after[..end];
            if let Some(stem) = fname.strip_suffix(".raw")
                && let Some((tool, hash)) = stem.rsplit_once('-')
                && !tool.is_empty()
                && tool
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                && hash.len() == 16
                && hash.bytes().all(|b| b.is_ascii_hexdigit())
                && !seen_in_call.iter().any(|f| f == fname)
            {
                seen_in_call.push(fname.to_string());
                *by_tool.entry(tool.to_string()).or_insert(0) += 1;
                *total += 1;
            }
            rest = &after[end..];
        }
    }
}

fn simulate_offline_compaction(tool_name: &str, cmd: &str, raw_out: &str) -> usize {
    let raw_len = raw_out.len();
    // Never touch Read/Edit/Write/Grep/Glob.
    if matches!(
        tool_name,
        "Read"
            | "read"
            | "Edit"
            | "edit"
            | "Write"
            | "write"
            | "MultiEdit"
            | "NotebookEdit"
            | "Grep"
            | "Glob"
            | "read_file"
            | "edit_file"
            | "write_file"
            | "search_web"
    ) {
        return raw_len;
    }

    // 1) MCP / WebFetch via PostToolUse
    let is_mcp = tool_name.starts_with("mcp__");
    let is_web = matches!(
        tool_name.to_ascii_lowercase().as_str(),
        "webfetch" | "web_fetch" | "fetch_url" | "fetch"
    );
    if (is_mcp || is_web) && raw_len >= 1024 {
        let trimmed = raw_out.trim_start();
        let pipeline = if trimmed.starts_with('{') || trimmed.starts_with('[') {
            Pipeline::Json(JsonProfile::Generic)
        } else if is_web {
            Pipeline::Html
        } else {
            return raw_len;
        };
        let (out, _) = transformer::transform_only(pipeline, tool_name, &[], raw_out.as_bytes());
        return out.len().min(raw_len);
    }

    if !matches!(
        tool_name,
        "Bash" | "bash" | "PowerShell" | "powershell" | "run_command" | "shell"
    ) {
        return raw_len;
    }
    if raw_out.contains("[tkr: ") {
        return raw_len;
    }

    // 2) PreToolUse rewrite match on single command (peeling leading `KEY=VAL` assignments).
    if hook::rewrite_command(cmd).is_some() {
        let parts: Vec<String> = cmd.split_whitespace().map(String::from).collect();
        let cmd_start = parts
            .iter()
            .position(|tok| {
                !tok.split_once('=').is_some_and(|(k, _)| {
                    !k.is_empty() && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                })
            })
            .unwrap_or(0);
        if let Some(first) = parts.get(cmd_start) {
            let base = first.rsplit(['/', '\\']).next().unwrap_or(first);
            let tool = TargetTool::from_name(base);
            if tool != TargetTool::Unknown {
                let args = &parts[cmd_start + 1..];
                let pipeline = router::select_pipeline(tool, args, raw_out.as_bytes());
                if pipeline != Pipeline::Passthrough {
                    let (out, _) =
                        transformer::transform_only(pipeline, base, args, raw_out.as_bytes());
                    let saved = raw_len.saturating_sub(out.len());
                    let pct = (saved * 100).checked_div(raw_len).unwrap_or(0);
                    let is_test = matches!(
                        pipeline,
                        Pipeline::Cargo | Pipeline::Go | Pipeline::Pytest | Pipeline::JsTest
                    );
                    if out.len() < raw_len
                        && (is_test || (raw_len >= 1024 && saved >= 64) || pct >= 35)
                    {
                        return out.len();
                    }
                    return raw_len;
                }
            }
        }
    }

    // 3) PostToolUse fallback on large uncovered Bash output (>= 4KB, >= 30% & >= 1KB saved)
    if raw_len >= 4096 {
        let p = router::sniff_pipe_pipeline(&[], raw_out.as_bytes());
        let pipeline = match p {
            Pipeline::Json(_) | Pipeline::Html | Pipeline::Diff | Pipeline::Logs => Some(p),
            _ if raw_out.lines().count() >= 25 => Some(Pipeline::Logs),
            _ => None,
        };
        if let Some(pipeline) = pipeline {
            let (out, _) =
                transformer::transform_only(pipeline, "post_bash", &[], raw_out.as_bytes());
            let saved = raw_len.saturating_sub(out.len());
            let pct = (saved * 100).checked_div(raw_len).unwrap_or(0);
            if saved >= 1024 && pct >= 30 {
                return out.len();
            }
        }
    }

    raw_len
}

fn unquote_arg(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        serde_json::from_str::<String>(trimmed).unwrap_or_else(|_| trimmed.to_string())
    } else {
        trimmed.to_string()
    }
}

fn extract_agy_output_body<'a>(tool_name: &str, content: &'a str) -> &'a str {
    if matches!(tool_name, "run_command" | "Bash" | "shell") {
        if let Some((_, tail)) = content.split_once("Command output:\n") {
            return tail;
        }
        return "";
    }
    content
}

fn collect_replay_pairs(
    val: &Value,
    uses: &mut HashMap<String, (String, String)>,
    results: &mut Vec<(String, String)>,
) {
    match val {
        Value::Object(map) => {
            if map.get("type").and_then(Value::as_str) == Some("tool_use")
                && let Some(id) = map.get("id").and_then(Value::as_str)
                && let Some(name) = map.get("name").and_then(Value::as_str)
            {
                let cmd = map
                    .get("input")
                    .or_else(|| map.get("args"))
                    .and_then(|i| {
                        i.get("command")
                            .or_else(|| i.get("CommandLine"))
                            .or_else(|| i.get("file_path"))
                            .or_else(|| i.get("Path"))
                            .or_else(|| i.get("path"))
                            .and_then(Value::as_str)
                    })
                    .unwrap_or("");
                uses.insert(id.to_string(), (name.to_string(), cmd.to_string()));
            } else if map.get("type").and_then(Value::as_str) == Some("tool_result")
                && let Some(uid) = map.get("tool_use_id").and_then(Value::as_str)
                && let Some(content) = map.get("content")
            {
                let text = if let Some(s) = content.as_str() {
                    s.to_string()
                } else if let Some(arr) = content.as_array() {
                    arr.iter()
                        .filter_map(|item| item.get("text").and_then(Value::as_str))
                        .collect::<Vec<_>>()
                        .join("\n")
                } else {
                    String::new()
                };
                if !text.is_empty() {
                    results.push((uid.to_string(), text));
                }
            }
            for v in map.values() {
                if v.is_object() || v.is_array() {
                    collect_replay_pairs(v, uses, results);
                }
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_replay_pairs(item, uses, results);
            }
        }
        _ => {}
    }
}

fn summarize_command(cmd: &str) -> String {
    let mut parts = cmd.split_whitespace();
    let first = parts.next().unwrap_or(cmd);
    match parts.next() {
        Some(sub) if !sub.starts_with('-') => format!("{first} {sub}"),
        _ => first.to_string(),
    }
}

/// Extracts the first actually-rewritten `tkr <tool> [sub]` segment so chained commands like
/// `git checkout main && git status` report `git status` instead of the bypassed `git checkout`.
fn summarize_rewritten_command(rewritten: &str, original: &str) -> String {
    let tokens: Vec<&str> = rewritten.split_whitespace().collect();
    for (idx, tok) in tokens.iter().enumerate() {
        let base = tok.rsplit(['/', '\\']).next().unwrap_or(tok);
        if (base == "tkr" || base == "tkr.exe") && idx + 1 < tokens.len() {
            let tool = tokens[idx + 1];
            let sub = tokens
                .get(idx + 2)
                .copied()
                .filter(|s| !s.starts_with('-') && !matches!(*s, "&&" | "||" | ";" | "|"));
            return match sub {
                Some(s) => format!("{tool} {s}"),
                None => tool.to_string(),
            };
        }
    }
    summarize_command(original)
}

fn is_builtin_file_tool(name: &str) -> bool {
    matches!(
        name,
        "Read"
            | "Edit"
            | "Write"
            | "MultiEdit"
            | "Grep"
            | "Glob"
            | "read_file"
            | "edit_file"
            | "write_file"
            | "search_web"
    )
}

fn extract_tool_activity(val: &Value, out: &mut Vec<String>, report: &mut DiscoverReport) {
    match val {
        Value::Object(map) => {
            // Codex CLI JSONL: `{"type":"function_call","arguments":"{\"command\":\"...\"}"}`
            if map.get("type").and_then(Value::as_str) == Some("function_call")
                && let Some(args_str) = map.get("arguments").and_then(Value::as_str)
                && let Ok(args_val) = serde_json::from_str::<Value>(args_str)
                && let Some(cmd) = args_val
                    .get("command")
                    .or_else(|| args_val.get("cmd"))
                    .and_then(Value::as_str)
            {
                out.push(unquote_arg(cmd));
            }
            if let Some(name) = map.get("name").and_then(Value::as_str) {
                if matches!(name, "Bash" | "PowerShell" | "run_command" | "shell")
                    && let Some(input) = map.get("input").or_else(|| map.get("args"))
                {
                    if let Some(cmd) = input.get("command").and_then(Value::as_str) {
                        out.push(unquote_arg(cmd));
                    }
                    if let Some(cmd) = input.get("CommandLine").and_then(Value::as_str) {
                        out.push(unquote_arg(cmd));
                    }
                } else if name == "WebFetch" || name.starts_with("mcp__") {
                    report.posthook_eligible += 1;
                } else if matches!(
                    name,
                    "Read"
                        | "Edit"
                        | "Write"
                        | "MultiEdit"
                        | "Grep"
                        | "Glob"
                        | "read_file"
                        | "edit_file"
                        | "write_file"
                        | "search_web"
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

fn is_harness_truncated_stub(raw_out: &str) -> bool {
    raw_out.contains("persisted-output")
        || raw_out.contains("The tool's output was truncated")
        || raw_out.contains("<truncated ")
}

fn collect_session_files(home: &Path, days: u64) -> Vec<PathBuf> {
    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(days.saturating_mul(86_400)))
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let mut files = Vec::new();
    let roots = [
        home.join(".claude").join("projects"),
        home.join(".gemini").join("antigravity-cli").join("brain"),
        home.join(".codex").join("sessions"),
        home.join(".local").join("share").join("opencode"),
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
