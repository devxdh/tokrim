//! Single-session forensic autopsy (`tkr autopsy [id|latest|--worst]`).
//!
//! Renders a terminal diagnostic, dark-mode SVG card (`--svg`), or
//! standalone, redacted HTML waterfall (`--html`) across any of the 10 supported harnesses.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Serialize;

use crate::init;
use crate::learn::{has_top_level_chain, normalize_command};
use crate::sessions::{self, EventKind, SessionMeta, SessionTimeline, ToolCategory};
use crate::transformer::redact;
use crate::ui;

const LARGE_OUTPUT_BYTES: usize = 8_192;
const MAX_WORST_SCAN: usize = 120;

/// One normalized, secret-redacted row in an [`AutopsyReport`].
#[derive(Debug, Clone, Serialize)]
pub struct AutopsyStep {
    pub step: usize,
    pub category: String,
    pub tool: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub output_bytes: usize,
    #[serde(skip_serializing_if = "is_zero_u64")]
    pub input_tokens: u64,
    #[serde(skip_serializing_if = "is_zero_u64")]
    pub cache_read_tokens: u64,
    #[serde(skip_serializing_if = "is_zero_u64")]
    pub output_tokens: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_error: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_excerpt: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub truncated: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_loop: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_large: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_raw_recall: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub secret_redacted: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tkr_rewritten: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    pub cumulative_bytes: usize,
    pub cumulative_tokens: u64,
}

fn is_zero_u64(n: &u64) -> bool {
    *n == 0
}

/// One detected repeated-command or error-retry hotspot inside a session.
#[derive(Debug, Clone, Serialize)]
pub struct AutopsyHotspot {
    pub kind: String,
    pub label: String,
    pub count: usize,
    pub total_bytes: usize,
    pub detail: String,
}

/// Complete forensic breakdown of one session.
#[derive(Debug, Clone, Serialize)]
pub struct AutopsyReport {
    pub agent: String,
    pub id: String,
    pub short_id: String,
    pub title: String,
    pub directory: String,
    pub git_branch: Option<String>,
    pub updated_human: String,
    pub has_token_metrics: bool,
    pub total_input_tokens: u64,
    pub total_cache_read_tokens: u64,
    pub total_output_tokens: u64,
    pub total_tool_bytes: usize,
    pub tool_calls: usize,
    pub errors: usize,
    pub loops: usize,
    pub truncations: usize,
    pub raw_recalls: usize,
    pub secret_hits: usize,
    pub max_output_bytes: usize,
    pub hotspots: Vec<AutopsyHotspot>,
    pub largest_outputs: Vec<AutopsyHotspot>,
    pub steps: Vec<AutopsyStep>,
}

/// CLI entrypoint for `tkr autopsy [session-id|latest] [options]`.
pub fn run_autopsy(args: &[String]) -> i32 {
    let mut target: Option<String> = None;
    let mut pick_worst = false;
    let mut days = 7u64;
    let mut agent_filter: Option<String> = None;
    let mut emit_html = false;
    let mut emit_svg = false;
    let mut out_path: Option<PathBuf> = None;
    let mut open_browser = false;
    let mut copy_clip = false;
    let mut as_json = false;
    let mut no_color = false;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                print_autopsy_help();
                return 0;
            }
            "--worst" | "-w" => pick_worst = true,
            "--days" | "-d" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr autopsy: missing value for --days");
                    return 2;
                };
                match v.parse::<u64>() {
                    Ok(n) if n >= 1 => days = n,
                    _ => {
                        eprintln!("tkr autopsy: invalid --days '{v}'");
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
                        eprintln!("tkr autopsy: invalid --days '{v}'");
                        return 2;
                    }
                }
            }
            "--agent" | "-a" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr autopsy: missing value for --agent");
                    return 2;
                };
                agent_filter = Some(sessions::normalize_agent_name(v));
                i += 1;
            }
            s if s.starts_with("--agent=") => {
                agent_filter = Some(sessions::normalize_agent_name(&s["--agent=".len()..]));
            }
            "--html" => emit_html = true,
            "--svg" => emit_svg = true,
            "--open" => {
                open_browser = true;
                emit_html = true;
            }
            "--copy" | "-c" => copy_clip = true,
            "--out" | "-o" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr autopsy: missing value for --out");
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
            other if other.starts_with('-') => {
                let flags = [
                    "--worst",
                    "--days",
                    "--agent",
                    "--html",
                    "--svg",
                    "--open",
                    "--copy",
                    "--out",
                    "--json",
                    "--no-color",
                    "--help",
                ];
                if let Some(sug) = ui::did_you_mean(other, &flags) {
                    eprintln!("tkr autopsy: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr autopsy: unknown option '{other}'");
                }
                return 2;
            }
            pos => {
                if target.is_some() {
                    eprintln!("tkr autopsy: unexpected extra argument '{pos}'");
                    return 2;
                }
                target = Some(pos.to_string());
            }
        }
        i += 1;
    }

    let Some(home) = init::home_dir() else {
        eprintln!("tkr autopsy: unable to resolve HOME directory");
        return 1;
    };

    let now_s = sessions::now_unix_s();
    let window_s = days.min(365_000).saturating_mul(86_400) as i64;
    let cutoff_s = now_s.saturating_sub(window_s);

    let all = sessions::discover_all_sessions(&home, agent_filter.as_deref());
    if all.is_empty() {
        eprintln!("tkr autopsy: no local agent sessions found");
        return 1;
    }

    let selected: SessionMeta = if let Some(ref q) = target
        && q != "latest"
    {
        match sessions::resolve_session_by_id(&all, q) {
            Ok(m) => m.clone(),
            Err(e) => {
                eprintln!("tkr autopsy: {e}");
                return 1;
            }
        }
    } else if pick_worst {
        let candidates: Vec<&SessionMeta> = all
            .iter()
            .filter(|m| m.updated_unix_s == 0 || m.updated_unix_s >= cutoff_s)
            .take(MAX_WORST_SCAN)
            .collect();
        let pool = if candidates.is_empty() {
            all.iter().take(MAX_WORST_SCAN).collect::<Vec<_>>()
        } else {
            candidates
        };
        let owned_pool: Vec<SessionMeta> = pool.into_iter().cloned().collect();
        let timelines = sessions::load_session_timelines(&owned_pool);
        let mut best: Option<(u64, SessionMeta)> = None;
        for (m, tl) in owned_pool.into_iter().zip(timelines) {
            let score = tl.waste_score();
            if best.as_ref().is_none_or(|(bs, _)| score > *bs) {
                best = Some((score, m));
            }
        }
        match best {
            Some((_, m)) => m,
            None => all[0].clone(),
        }
    } else {
        all[0].clone()
    };

    let timeline = sessions::load_session_timeline(&selected);
    let report = build_autopsy_report(&timeline, Some(&home), now_s);

    if emit_svg {
        let svg = render_autopsy_svg(&report);
        let dest = out_path
            .unwrap_or_else(|| PathBuf::from(format!("tkr-autopsy-{}.svg", report.short_id)));
        if let Err(e) = init::rules::write_file_atomic(&dest, svg.as_bytes()) {
            eprintln!("tkr autopsy: failed to write '{}': {e}", dest.display());
            return 1;
        }
        println!("Saved autopsy card: {}", dest.display());
        return 0;
    }

    if emit_html {
        let html = render_autopsy_html(&report);
        let dest = out_path
            .unwrap_or_else(|| PathBuf::from(format!("tkr-autopsy-{}.html", report.short_id)));
        if let Err(e) = init::rules::write_file_atomic(&dest, html.as_bytes()) {
            eprintln!("tkr autopsy: failed to write '{}': {e}", dest.display());
            return 1;
        }
        println!("Saved interactive autopsy: {}", dest.display());
        if open_browser {
            open_in_browser(&dest);
        }
        return 0;
    }

    if as_json {
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
        return 0;
    }

    let p = ui::Palette::for_stdout(no_color);
    render_terminal(&report, &p);
    if copy_clip {
        let md = render_autopsy_markdown(&report);
        match sessions::copy_to_clipboard(&md) {
            Ok(tool) => println!(
                "\n{}Copied{} forensic summary ({} bytes) via {tool}",
                p.green,
                p.reset,
                md.len()
            ),
            Err(e) => {
                eprintln!("tkr autopsy: clipboard copy failed ({e})");
                return 1;
            }
        }
    }
    0
}

fn print_autopsy_help() {
    println!(
        "Usage: tkr autopsy [session-id|latest] [options]\n\n\
         Inspect one coding-agent session in detail (read-only, offline, secrets redacted).\n\
         Generates a terminal report, dark-mode SVG card, or self-contained interactive\n\
         HTML waterfall.\n\n\
         Options:\n  \
           --worst, -w       Automatically pick the highest-waste session in --days\n  \
           --days, -d <N>    Look back N days when using --worst (default: 7)\n  \
           --agent, -a <nm>  Filter to one harness (agy, claude, codex, opencode, ...)\n  \
           --html            Write a self-contained interactive HTML waterfall\n  \
           --open            Write --html and open it in your default browser\n  \
           --copy, -c        Copy a redacted Markdown forensic summary to clipboard\n  \
           --svg             Write a shareable dark-mode SVG forensic card\n  \
           --out, -o <path>  Output path for --html or --svg\n  \
           --json            Emit machine-readable JSON\n  \
           --no-color        Disable ANSI colors\n  \
           -h, --help        Print this help\n\n\
         Examples:\n  \
           tkr autopsy -w --html --open\n  \
           tkr autopsy b9fc1dc8 --svg\n  \
           tkr autopsy latest"
    );
}

/// Builds a secret-redacted [`AutopsyReport`] from a loaded [`SessionTimeline`].
pub fn build_autopsy_report(
    tl: &SessionTimeline,
    home: Option<&Path>,
    now_s: i64,
) -> AutopsyReport {
    let mut steps: Vec<AutopsyStep> = Vec::new();
    let mut cmd_counts: HashMap<String, (usize, usize, usize)> = HashMap::new(); // (total, errs, bytes)
    let mut edit_err_counts: HashMap<String, usize> = HashMap::new();
    let mut prev_norm_cmd: Option<String> = None;
    let mut cum_bytes = 0usize;
    let mut cum_tokens = 0u64;
    let mut max_out = 0usize;
    let mut loops = 0usize;
    let mut errors = 0usize;
    let mut truncations = 0usize;
    let mut recalls = 0usize;
    let mut secrets = 0usize;

    for ev in &tl.events {
        let EventKind::Tool(t) = &ev.kind else {
            continue;
        };
        cum_bytes = cum_bytes.saturating_add(t.output_bytes);
        cum_tokens = cum_tokens.saturating_add(ev.input_tokens + ev.output_tokens);
        max_out = max_out.max(t.output_bytes);
        if t.is_error {
            errors += 1;
        }
        if t.truncated {
            truncations += 1;
        }
        if t.is_raw_recall {
            recalls += 1;
        }
        if t.secret_redacted {
            secrets += 1;
        }

        let mut is_loop = false;
        if t.category == ToolCategory::Shell
            && let Some(raw_cmd) = t.command.as_deref()
        {
            let norm = normalize_command(raw_cmd);
            if !norm.is_empty() {
                if prev_norm_cmd.as_deref() == Some(norm.as_str()) {
                    is_loop = true;
                    loops += 1;
                }
                let display_key = if has_top_level_chain(raw_cmd) {
                    format!("{norm} && ...")
                } else {
                    norm.clone()
                };
                let entry = cmd_counts.entry(display_key).or_insert((0, 0, 0));
                entry.0 += 1;
                if t.is_error {
                    entry.1 += 1;
                }
                entry.2 = entry.2.saturating_add(t.output_bytes);
                prev_norm_cmd = Some(norm);
            }
        } else {
            prev_norm_cmd = None;
        }

        if t.category == ToolCategory::FileEdit
            && t.is_error
            && let Some(fp) = t.target.as_deref()
        {
            let short = short_label(fp, &tl.meta.directory, home);
            let cnt = edit_err_counts.entry(short).or_insert(0);
            *cnt += 1;
            if *cnt >= 2 {
                is_loop = true;
                loops += 1;
            }
        }

        let red_cmd = t
            .command
            .as_deref()
            .map(|c| truncate_chars(&redact::redact_secrets_always(c), 400));
        let red_target = t
            .target
            .as_deref()
            .map(|p| short_label(&redact::redact_secrets_always(p), &tl.meta.directory, home));
        let red_err = t
            .error_excerpt
            .as_deref()
            .map(|e| redact::redact_secrets_always(e).into_owned());

        let label = if let Some(ref c) = red_cmd {
            let cleaned = c
                .trim_start_matches('"')
                .replace("\\n", " ")
                .replace('\n', " ");
            truncate_chars(&cleaned, 90)
        } else if let Some(ref p) = red_target {
            format!("{} {}", t.tool, p)
        } else {
            t.tool.clone()
        };

        let is_large =
            t.output_bytes >= LARGE_OUTPUT_BYTES || t.line_span.is_some_and(|n| n >= 300);

        steps.push(AutopsyStep {
            step: ev.step,
            category: t.category.as_str().to_string(),
            tool: t.tool.clone(),
            label,
            command: red_cmd,
            target: red_target,
            output_bytes: t.output_bytes,
            input_tokens: ev.input_tokens,
            cache_read_tokens: ev.cache_read_tokens,
            output_tokens: ev.output_tokens,
            exit_code: t.exit_code,
            is_error: t.is_error,
            error_excerpt: red_err,
            truncated: t.truncated,
            is_loop,
            is_large,
            is_raw_recall: t.is_raw_recall,
            secret_redacted: t.secret_redacted,
            tkr_rewritten: t.tkr_rewritten,
            duration_ms: t.duration_ms,
            cumulative_bytes: cum_bytes,
            cumulative_tokens: cum_tokens,
        });
    }

    let mut hotspots: Vec<AutopsyHotspot> = Vec::new();
    for (cmd, (count, errs, bytes)) in cmd_counts {
        if count >= 3 || errs >= 2 {
            let kind = if errs >= 2 { "fail-loop" } else { "repeat" };
            hotspots.push(AutopsyHotspot {
                kind: kind.to_string(),
                label: truncate_chars(&cmd, 70),
                count,
                total_bytes: bytes,
                detail: format!("{errs} error(s), {:.1} KB total", bytes as f64 / 1024.0),
            });
        }
    }
    for (file, count) in edit_err_counts {
        if count >= 2 {
            hotspots.push(AutopsyHotspot {
                kind: "edit-spiral".to_string(),
                label: file,
                count,
                total_bytes: 0,
                detail: "target mismatch retries".to_string(),
            });
        }
    }
    hotspots.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| b.total_bytes.cmp(&a.total_bytes))
    });
    hotspots.truncate(6);

    let mut by_size: Vec<&AutopsyStep> = steps.iter().filter(|s| s.output_bytes > 0).collect();
    by_size.sort_by_key(|a| std::cmp::Reverse(a.output_bytes));
    let largest_outputs: Vec<AutopsyHotspot> = by_size
        .into_iter()
        .take(5)
        .map(|s| AutopsyHotspot {
            kind: if s.truncated {
                "truncated".to_string()
            } else {
                s.category.clone()
            },
            label: truncate_chars(&s.label, 68),
            count: 1,
            total_bytes: s.output_bytes,
            detail: format!("step #{}", s.step),
        })
        .collect();

    AutopsyReport {
        agent: tl.meta.agent.clone(),
        id: tl.meta.id.clone(),
        short_id: sessions::short_display_id(&tl.meta.id),
        title: redact::redact_secrets_always(&tl.meta.title).into_owned(),
        directory: sessions::format_display_dir(&tl.meta.directory, home, 0),
        git_branch: tl.git_branch.clone(),
        updated_human: sessions::format_human_time(tl.meta.updated_unix_s, now_s),
        has_token_metrics: tl.has_token_metrics,
        total_input_tokens: tl.total_input_tokens,
        total_cache_read_tokens: tl.total_cache_read_tokens,
        total_output_tokens: tl.total_output_tokens,
        total_tool_bytes: tl.total_tool_bytes,
        tool_calls: steps.len(),
        errors,
        loops,
        truncations,
        raw_recalls: recalls,
        secret_hits: secrets,
        max_output_bytes: max_out,
        hotspots,
        largest_outputs,
        steps,
    }
}

fn render_terminal(r: &AutopsyReport, p: &ui::Palette) {
    println!(
        "{}tkr autopsy{} · {} · {} · {} · {}",
        p.bold, p.reset, r.agent, r.short_id, r.updated_human, r.directory
    );
    if !r.title.is_empty() {
        println!("  {}", r.title);
    }
    println!();
    println!(
        "  Tool calls:   {:>5}     Errors:      {}{:>5}{}",
        r.tool_calls,
        if r.errors > 0 { p.red } else { p.green },
        r.errors,
        p.reset
    );
    println!(
        "  Loops/retry:  {:>5}     Truncations: {}{:>5}{}",
        r.loops,
        if r.truncations > 0 { p.yellow } else { p.green },
        r.truncations,
        p.reset
    );
    println!(
        "  Tool output:  {:>5.1} KB  Peak output: {:>5.1} KB",
        r.total_tool_bytes as f64 / 1024.0,
        r.max_output_bytes as f64 / 1024.0
    );
    println!(
        "  .raw recalls: {:>5}     Secret hits: {:>5}",
        r.raw_recalls, r.secret_hits
    );
    if r.has_token_metrics {
        println!(
            "  Tokens:       in {}  ·  cache {}  ·  out {}",
            format_k(r.total_input_tokens),
            format_k(r.total_cache_read_tokens),
            format_k(r.total_output_tokens)
        );
    }

    if !r.hotspots.is_empty() {
        println!("\n{}Loop & Retry Hotspots:{}", p.bold, p.reset);
        for h in &r.hotspots {
            let color = if h.kind == "fail-loop" || h.kind == "edit-spiral" {
                p.red
            } else {
                p.yellow
            };
            println!(
                "  {color}[{}x {}]{} {}  {}({}){}",
                h.count, h.kind, p.reset, h.label, p.dim, h.detail, p.reset
            );
        }
    }

    if !r.largest_outputs.is_empty() {
        println!("\n{}Largest Tool Outputs:{}", p.bold, p.reset);
        for o in &r.largest_outputs {
            let trunc = if o.kind == "truncated" {
                format!(" {}[TRUNC]{}", p.yellow, p.reset)
            } else {
                String::new()
            };
            println!(
                "  {:>6.1} KB  {}{trunc}  {}({}){}",
                o.total_bytes as f64 / 1024.0,
                o.label,
                p.dim,
                o.detail,
                p.reset
            );
        }
    }

    println!(
        "\n{}Open visual waterfall:{} {}tkr autopsy {} --html --open{}",
        p.bold, p.reset, p.cyan, r.short_id, p.reset
    );
    println!(
        "{}Share forensic card:{}   {}tkr autopsy {} --svg{}",
        p.bold, p.reset, p.cyan, r.short_id, p.reset
    );
}

/// Renders a concise, redacted Markdown summary suitable for PRs, issues, or posts.
pub fn render_autopsy_markdown(r: &AutopsyReport) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "### tkr autopsy · {} `{}` ({})",
        r.agent, r.short_id, r.updated_human
    );
    if !r.title.is_empty() {
        let _ = writeln!(out, "{}\n", r.title);
    }
    let _ = writeln!(
        out,
        "- Tool calls: **{}** · Errors: **{}** · Loops/retries: **{}** · Truncations: **{}**",
        r.tool_calls, r.errors, r.loops, r.truncations
    );
    if r.has_token_metrics {
        let _ = writeln!(
            out,
            "- Tokens: in **{}** · cache **{}** · out **{}**",
            format_k(r.total_input_tokens),
            format_k(r.total_cache_read_tokens),
            format_k(r.total_output_tokens)
        );
    }
    if !r.hotspots.is_empty() {
        out.push_str("\n**Top hotspots:**\n");
        for h in r.hotspots.iter().take(5) {
            let _ = writeln!(
                out,
                "- `{}x {}` `{}` ({})",
                h.count, h.kind, h.label, h.detail
            );
        }
    }
    out
}

/// Renders a clean dark-mode SVG forensic share card for a single session.
pub fn render_autopsy_svg(r: &AutopsyReport) -> String {
    let spark = build_sparkline_svg(&r.steps, 656, 76, r.has_token_metrics);
    let title = escape_xml(&truncate_chars(&r.title, 62));
    let mut rows = String::new();
    for (idx, h) in r.hotspots.iter().take(3).enumerate() {
        let y = 258 + (idx as i32) * 24;
        let color = if h.kind == "fail-loop" || h.kind == "edit-spiral" {
            "#f85149"
        } else {
            "#e3b341"
        };
        let label = escape_xml(&truncate_chars(&h.label, 52));
        let _ = writeln!(
            rows,
            r##"  <text x="32" y="{y}" fill="{color}" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11.5" font-weight="700">[{cnt}x {kind}]</text>
  <text x="164" y="{y}" fill="#e6edf3" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11.5">{label}</text>"##,
            cnt = h.count,
            kind = escape_xml(&h.kind),
        );
    }
    if rows.is_empty() {
        rows = r##"  <text x="32" y="264" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="12">Clean session: no major retry or repeat loops detected.</text>"##.to_string();
    }

    let burn_val = if r.has_token_metrics {
        format!(
            "{} tok",
            format_k(r.total_input_tokens + r.total_output_tokens)
        )
    } else {
        format!("{:.0} KB", r.total_tool_bytes as f64 / 1024.0)
    };
    let burn_lbl = if r.has_token_metrics {
        "fresh + out"
    } else {
        "tool output"
    };

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="720" height="360" viewBox="0 0 720 360">
  <rect width="720" height="360" rx="14" fill="#0d1117" stroke="#30363d" stroke-width="1.5"/>
  <text x="32" y="42" fill="#f0f6fc" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="21" font-weight="700">tkr autopsy</text>
  <text x="188" y="42" fill="#58a6ff" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="13">{agent} · {short_id} · {when}</text>
  <text x="32" y="64" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="12">{title}</text>
  <line x1="32" y1="80" x2="688" y2="80" stroke="#21262d" stroke-width="1"/>
  <text x="32" y="108" fill="#e6edf3" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="21" font-weight="700">{calls}</text>
  <text x="32" y="126" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11">tool calls</text>
  <text x="152" y="108" fill="#f85149" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="21" font-weight="700">{errors}</text>
  <text x="152" y="126" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11">errors</text>
  <text x="272" y="108" fill="#ffa657" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="21" font-weight="700">{loops}</text>
  <text x="272" y="126" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11">loop/retries</text>
  <text x="412" y="108" fill="#e3b341" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="21" font-weight="700">{truncs}</text>
  <text x="412" y="126" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11">truncations</text>
  <text x="546" y="108" fill="#3fb950" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="21" font-weight="700">{burn_val}</text>
  <text x="546" y="126" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11">{burn_lbl}</text>
  <g transform="translate(32,144)">{spark}</g>
  <text x="32" y="236" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="10.5" letter-spacing="0.06em">HOTSPOTS</text>
{rows}
  <line x1="32" y1="322" x2="688" y2="322" stroke="#21262d" stroke-width="1"/>
  <text x="32" y="342" fill="#6e7681" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11">github.com/devxdh/tokrim  ·  local only, secrets redacted</text>
</svg>
"##,
        agent = escape_xml(&r.agent),
        short_id = escape_xml(&r.short_id),
        when = escape_xml(&r.updated_human),
        calls = r.tool_calls,
        errors = r.errors,
        loops = r.loops,
        truncs = r.truncations,
    )
}

/// Renders a standalone, redacted HTML report with no external assets.
pub fn render_autopsy_html(r: &AutopsyReport) -> String {
    let spark = build_sparkline_svg(&r.steps, 920, 110, r.has_token_metrics);
    let data_json = serde_json::to_string(r)
        .unwrap_or_else(|_| "{}".to_string())
        // Prevent embedded `</script>` or HTML comment tokens from breaking out of JSON script.
        .replace("</", "<\\/")
        .replace("<!--", "<\\!--");

    let title = escape_html(&if r.title.is_empty() {
        format!("{} session {}", r.agent, r.short_id)
    } else {
        r.title.clone()
    });
    let dir = escape_html(&r.directory);
    let branch_pill = r
        .git_branch
        .as_deref()
        .map(|b| format!(r#"<span class="pill">{}</span>"#, escape_html(b)))
        .unwrap_or_default();
    let tok_card = if r.has_token_metrics {
        format!(
            r#"<div class="kpi"><div class="val green">{}</div><div class="lbl">fresh + out tokens</div></div>"#,
            format_k(r.total_input_tokens + r.total_output_tokens)
        )
    } else {
        format!(
            r#"<div class="kpi"><div class="val green">{:.1} KB</div><div class="lbl">tool output</div></div>"#,
            r.total_tool_bytes as f64 / 1024.0
        )
    };
    let max_kb = format!("{:.1} KB", r.max_output_bytes as f64 / 1024.0);

    let copy_btn =
        r#"<button class="btn" id="copy-btn" title="Copy redacted summary">Copy summary</button>"#;
    let friction_pct = (r.errors + r.loops + r.truncations)
        .min(r.tool_calls)
        .saturating_mul(100)
        .checked_div(r.tool_calls)
        .unwrap_or(0);
    format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width, initial-scale=1"/>
<title>tkr autopsy · {agent} {short_id}</title>
<style>
  :root {{
    --bg: #0b0f14; --panel: #11161d; --panel2: #161d26; --border: #26303d;
    --text: #e6edf3; --muted: #8b949e; --dim: #627080;
    --blue: #58a6ff; --green: #3fb950; --yellow: #e3b341; --orange: #ffa657; --red: #f85149; --purple: #d2a8ff;
  }}
  * {{ box-sizing: border-box; }}
  body {{ margin: 0; font-family: ui-sans-serif, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; background: var(--bg); color: var(--text); line-height: 1.45; }}
  .wrap {{ max-width: 1120px; margin: 0 auto; padding: 28px 20px 64px; }}
  header {{ display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; flex-wrap: wrap; margin-bottom: 20px; }}
  h1 {{ margin: 0; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 22px; letter-spacing: -0.02em; }}
  .sub {{ margin-top: 6px; color: var(--muted); font-size: 14px; }}
  .pills {{ display: flex; gap: 8px; flex-wrap: wrap; margin-top: 8px; }}
  .pill {{ font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 11.5px; padding: 3px 9px; border-radius: 999px; background: var(--panel2); border: 1px solid var(--border); color: var(--muted); }}
  .pill.accent {{ color: var(--blue); border-color: #1f4f80; background: #0d2238; }}
  .kpis {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 12px; margin-bottom: 18px; }}
  .kpi {{ background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 14px 16px; }}
  .kpi .val {{ font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 24px; font-weight: 700; }}
  .kpi .lbl {{ font-size: 12px; color: var(--muted); margin-top: 2px; }}
  .red {{ color: var(--red); }} .yellow {{ color: var(--yellow); }} .orange {{ color: var(--orange); }} .green {{ color: var(--green); }} .blue {{ color: var(--blue); }}
  .card {{ background: var(--panel); border: 1px solid var(--border); border-radius: 12px; padding: 16px 18px; margin-bottom: 16px; }}
  .card h2 {{ margin: 0 0 12px; font-size: 12px; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; text-transform: uppercase; letter-spacing: 0.08em; color: var(--muted); }}
  .grid2 {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(320px, 1fr)); gap: 16px; }}
  .spot {{ display: flex; justify-content: space-between; align-items: baseline; gap: 12px; padding: 7px 0; border-bottom: 1px solid #1b222c; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 12px; }}
  .spot:last-child {{ border-bottom: none; }}
  .spot-lbl {{ overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text); }}
  .spot-meta {{ color: var(--muted); flex-shrink: 0; }}
  .controls {{ display: flex; gap: 8px; flex-wrap: wrap; align-items: center; margin-bottom: 12px; }}
  .btn {{ cursor: pointer; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 12px; padding: 5px 10px; border-radius: 7px; border: 1px solid var(--border); background: var(--panel2); color: var(--muted); }}
  .btn.active, .btn:hover {{ color: var(--text); border-color: var(--blue); background: #10253a; }}
  #q {{ margin-left: auto; min-width: 210px; padding: 6px 10px; border-radius: 7px; border: 1px solid var(--border); background: var(--bg); color: var(--text); font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 12px; }}
  .wf {{ display: flex; flex-direction: column; gap: 4px; }}
  .row {{ background: #0e1319; border: 1px solid #1c2430; border-radius: 7px; padding: 7px 10px; cursor: pointer; transition: border-color 0.1s; }}
  .row:hover {{ border-color: #364559; }}
  .row.err {{ border-left: 3px solid var(--red); }}
  .row.trunc {{ border-left: 3px solid var(--yellow); }}
  .row-top {{ display: grid; grid-template-columns: 44px 66px minmax(0,1fr) 160px 76px; gap: 10px; align-items: center; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 12px; }}
  .step {{ color: var(--dim); }}
  .cat {{ font-size: 10.5px; text-transform: uppercase; text-align: center; padding: 2px 5px; border-radius: 4px; border: 1px solid var(--border); color: var(--muted); }}
  .cat.shell {{ color: var(--blue); border-color: #1f4f80; }}
  .cat.read {{ color: var(--purple); border-color: #4f3570; }}
  .cat.edit {{ color: var(--green); border-color: #21572d; }}
  .cat.search {{ color: var(--orange); border-color: #6b4319; }}
  .lbl {{ overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }}
  .bar-wrap {{ height: 10px; background: #19212c; border-radius: 5px; overflow: hidden; }}
  .bar {{ height: 100%; border-radius: 5px; background: var(--blue); }}
  .bar.read {{ background: var(--purple); }} .bar.edit {{ background: var(--green); }} .bar.err {{ background: var(--red); }} .bar.trunc {{ background: var(--yellow); }}
  .sz {{ text-align: right; color: var(--muted); }}
  .badges {{ display: inline-flex; gap: 4px; margin-left: 6px; }}
  .bdg {{ font-size: 10px; padding: 1px 5px; border-radius: 4px; font-weight: 700; }}
  .bdg.e {{ background: #3c1618; color: var(--red); }}
  .bdg.l {{ background: #3b2a14; color: var(--orange); }}
  .bdg.t {{ background: #3a3114; color: var(--yellow); }}
  .bdg.r {{ background: #152b3f; color: var(--blue); }}
  .bdg.s {{ background: #351835; color: var(--purple); }}
  .detail {{ display: none; margin-top: 8px; padding-top: 8px; border-top: 1px solid #1e2733; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 11.5px; color: var(--muted); white-space: pre-wrap; word-break: break-word; }}
  .row.open .detail {{ display: block; }}
  .detail strong {{ color: var(--text); }}
  footer {{ text-align: center; color: var(--dim); font-size: 12px; margin-top: 28px; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }}
  @media (max-width: 720px) {{
    .row-top {{ grid-template-columns: 38px 56px minmax(0,1fr) 68px; }}
    .bar-wrap {{ display: none; }}
    #q {{ margin-left: 0; width: 100%; }}
  }}
</style>
</head>
<body>
<div class="wrap">
  <header>
    <div>
      <h1>tkr autopsy</h1>
      <div class="sub">{title}</div>
      <div class="pills">
        <span class="pill accent">{agent}</span>
        <span class="pill">{short_id}</span>
        <span class="pill">{when}</span>
        <span class="pill">{dir}</span>
        {branch_pill}
        <span class="pill">local only · secrets redacted</span>
        {copy_btn}
      </div>
    </div>
  </header>

  <section class="kpis">
    <div class="kpi"><div class="val">{calls}</div><div class="lbl">tool calls ({friction_pct}% friction)</div></div>
    <div class="kpi"><div class="val red">{errors}</div><div class="lbl">errors</div></div>
    <div class="kpi"><div class="val orange">{loops}</div><div class="lbl">loop / retries</div></div>
    <div class="kpi"><div class="val yellow">{truncs}</div><div class="lbl">host truncations</div></div>
    {tok_card}
    <div class="kpi"><div class="val blue">{max_kb}</div><div class="lbl">peak tool output</div></div>
  </section>

  <section class="card">
    <h2>Cumulative Session Burn (click a dot to jump · press e for next error)</h2>
    {spark}
  </section>

  <section class="grid2">
    <div class="card"><h2>Loop &amp; Retry Hotspots</h2><div id="hotspots"></div></div>
    <div class="card"><h2>Largest Tool Outputs</h2><div id="largest"></div></div>
  </section>

  <section class="card">
    <h2>Tool Waterfall (click any row to expand · press / to search)</h2>
    <div class="controls" id="filters">
      <button class="btn active" data-f="all">All</button>
      <button class="btn" data-f="err">Errors</button>
      <button class="btn" data-f="loop">Loops</button>
      <button class="btn" data-f="large">Large (&ge;8KB)</button>
      <button class="btn" data-f="trunc">Truncated</button>
      <button class="btn" data-f="shell">Shell</button>
      <button class="btn" data-f="read">Read</button>
      <button class="btn" data-f="edit">Edit</button>
      <button class="btn" data-f="recall">.raw Recalls</button>
      <input id="q" type="search" placeholder="Search commands, paths, errors..."/>
    </div>
    <div class="wf" id="wf"></div>
  </section>

  <footer>Generated locally by tokrim (github.com/devxdh/tokrim) · local only · secrets redacted</footer>
</div>
<script id="tkr-data" type="application/json">{data_json}</script>
<script>
(function() {{
  const data = JSON.parse(document.getElementById("tkr-data").textContent);
  const esc = (s) => String(s || "").replace(/[&<>"']/g, (c) => ({{"&":"&amp;","<":"&lt;",">":"&gt;","\"":"&quot;","'":"&#39;"}}[c]));
  const kb = (b) => b >= 1024 ? (b / 1024).toFixed(1) + " KB" : b + " B";
  const renderSpots = (id, list, emptyMsg) => {{
    const el = document.getElementById(id);
    if (!list || !list.length) {{ el.innerHTML = '<div class="spot"><span class="spot-meta">' + esc(emptyMsg) + '</span></div>'; return; }}
    el.innerHTML = list.map((h) =>
      '<div class="spot"><span class="spot-lbl">' + esc(h.label) + '</span><span class="spot-meta">' +
      (h.count > 1 ? h.count + 'x · ' : kb(h.total_bytes) + ' · ') + esc(h.detail) + '</span></div>'
    ).join("");
  }};
  renderSpots("hotspots", data.hotspots, "No loop or retry hotspots detected.");
  renderSpots("largest", data.largest_outputs, "No tool outputs recorded.");

  const maxB = Math.max(1, data.max_output_bytes || 1);
  let active = "all";
  let query = "";
  const wf = document.getElementById("wf");
  const render = () => {{
    const q = query.trim().toLowerCase();
    const rows = (data.steps || []).filter((s) => {{
      if (active === "err" && !s.is_error) return false;
      if (active === "loop" && !s.is_loop) return false;
      if (active === "large" && !s.is_large) return false;
      if (active === "trunc" && !s.truncated) return false;
      if (active === "recall" && !s.is_raw_recall) return false;
      if (["shell", "read", "edit"].includes(active) && s.category !== active) return false;
      if (q) {{
        const hay = (s.label + " " + (s.command || "") + " " + (s.target || "") + " " + (s.error_excerpt || "")).toLowerCase();
        if (!hay.includes(q)) return false;
      }}
      return true;
    }});
    if (!rows.length) {{ wf.innerHTML = '<div class="spot"><span class="spot-meta">No steps match this filter.</span></div>'; return; }}
    wf.innerHTML = rows.map((s) => {{
      const pct = Math.max(2, Math.round((s.output_bytes / maxB) * 100));
      const barCls = s.is_error ? "err" : (s.truncated ? "trunc" : s.category);
      const rowCls = "row" + (s.is_error ? " err" : (s.truncated ? " trunc" : ""));
      let badges = "";
      if (s.is_error) badges += '<span class="bdg e">ERR' + (s.exit_code != null ? " " + s.exit_code : "") + '</span>';
      if (s.is_loop) badges += '<span class="bdg l">LOOP</span>';
      if (s.truncated) badges += '<span class="bdg t">TRUNC</span>';
      if (s.is_raw_recall) badges += '<span class="bdg r">RAW</span>';
      if (s.secret_redacted) badges += '<span class="bdg s">SECRET</span>';
      const detail = [
        "<strong>Tool:</strong> " + esc(s.tool) + " (" + esc(s.category) + ")" + (s.duration_ms ? " · " + (s.duration_ms / 1000).toFixed(1) + "s" : ""),
        s.command ? "<strong>Command:</strong> " + esc(s.command) : "",
        s.target ? "<strong>Target:</strong> " + esc(s.target) : "",
        (s.input_tokens || s.output_tokens) ? "<strong>Tokens:</strong> in " + s.input_tokens + " · cache " + s.cache_read_tokens + " · out " + s.output_tokens : "",
        s.error_excerpt ? "<strong>Error:</strong> " + esc(s.error_excerpt) : ""
      ].filter(Boolean).join("\n");
      return '<div id="step-' + s.step + '" class="' + rowCls + '" onclick="this.classList.toggle(\'open\')">' +
        '<div class="row-top">' +
          '<span class="step">#' + s.step + '</span>' +
          '<span class="cat ' + esc(s.category) + '">' + esc(s.category) + '</span>' +
          '<span class="lbl">' + esc(s.label) + '<span class="badges">' + badges + '</span></span>' +
          '<div class="bar-wrap"><div class="bar ' + esc(barCls) + '" style="width:' + pct + '%"></div></div>' +
          '<span class="sz">' + kb(s.output_bytes) + '</span>' +
        '</div>' +
        '<div class="detail">' + detail + '</div>' +
      '</div>';
    }}).join("");
  }};
  document.querySelectorAll("#filters .btn").forEach((b) => {{
    b.addEventListener("click", () => {{
      document.querySelectorAll("#filters .btn").forEach((x) => x.classList.remove("active"));
      b.classList.add("active");
      active = b.dataset.f;
      render();
    }});
  }});
  const qEl = document.getElementById("q");
  qEl.addEventListener("input", () => {{ query = qEl.value; render(); }});
  let errCursor = -1;
  document.querySelectorAll("circle[data-step]").forEach((dot) => {{
    dot.style.cursor = "pointer";
    dot.addEventListener("click", () => {{
      const el = document.getElementById("step-" + dot.getAttribute("data-step"));
      if (el) {{ el.classList.add("open"); el.scrollIntoView({{ behavior: "smooth", block: "center" }}); }}
    }});
  }});
  const copyBtn = document.getElementById("copy-btn");
  if (copyBtn) {{
    copyBtn.addEventListener("click", async () => {{
      const lines = [
        "tkr autopsy · " + data.agent + " " + data.short_id + " (" + data.updated_human + ")",
        data.title ? data.title : "",
        "Calls: " + data.tool_calls + " | Errors: " + data.errors + " | Loops: " + data.loops + " | Truncations: " + data.truncations,
        ...(data.hotspots || []).slice(0, 4).map((h) => "- [" + h.count + "x " + h.kind + "] " + h.label)
      ].filter(Boolean).join("\n");
      try {{ await navigator.clipboard.writeText(lines); copyBtn.textContent = "Copied"; }}
      catch (_) {{ copyBtn.textContent = "Select & copy"; }}
      setTimeout(() => {{ copyBtn.textContent = "Copy summary"; }}, 1800);
    }});
  }}
  document.addEventListener("keydown", (e) => {{
    if (e.key === "/" && document.activeElement !== qEl) {{ e.preventDefault(); qEl.focus(); }}
    else if (e.key === "e" && document.activeElement !== qEl) {{
      const errs = Array.from(document.querySelectorAll("#wf .row.err"));
      if (!errs.length) return;
      errCursor = (errCursor + 1) % errs.length;
      errs[errCursor].classList.add("open");
      errs[errCursor].scrollIntoView({{ behavior: "smooth", block: "center" }});
    }}
    else if (e.key === "Escape" && document.activeElement === qEl) {{ qEl.value = ""; query = ""; render(); qEl.blur(); }}
  }});
  render();
}})();
</script>
</body>
</html>
"##,
        agent = escape_html(&r.agent),
        short_id = escape_html(&r.short_id),
        when = escape_html(&r.updated_human),
        calls = r.tool_calls,
        errors = r.errors,
        loops = r.loops,
        truncs = r.truncations,
    )
}

fn build_sparkline_svg(steps: &[AutopsyStep], width: u32, height: u32, use_tokens: bool) -> String {
    let w = width as f64;
    let h = height as f64;
    let pad = 10.0;
    let plot_w = (w - pad * 2.0).max(1.0);
    let plot_h = (h - pad * 2.0).max(1.0);

    if steps.is_empty() {
        return format!(
            r##"<svg width="100%" height="{height}" viewBox="0 0 {width} {height}" xmlns="http://www.w3.org/2000/svg"><rect width="{width}" height="{height}" rx="8" fill="#0d1117" stroke="#21262d"/><text x="20" y="{mid}" fill="#6e7681" font-family="ui-monospace,monospace" font-size="12">No tool events</text></svg>"##,
            mid = height / 2 + 4
        );
    }

    let vals: Vec<f64> = steps
        .iter()
        .map(|s| {
            if use_tokens {
                s.cumulative_tokens as f64
            } else {
                s.cumulative_bytes as f64
            }
        })
        .collect();
    let max_v = vals.last().copied().unwrap_or(1.0).max(1.0);
    let denom = (steps.len().saturating_sub(1)).max(1) as f64;

    let mut line_pts = String::new();
    let mut area_pts = format!("{pad:.1},{:.1} ", h - pad);
    let mut dots = String::new();
    // Stride polyline vertices for huge sessions so SVGs stay compact (~5 KB).
    let stride = (steps.len() / 160).max(1);

    for (i, (s, v)) in steps.iter().zip(vals.iter()).enumerate() {
        let x = pad + (i as f64 / denom) * plot_w;
        let y = pad + (1.0 - (*v / max_v)) * plot_h;
        if i % stride == 0 || i + 1 == steps.len() {
            let _ = write!(line_pts, "{x:.1},{y:.1} ");
            let _ = write!(area_pts, "{x:.1},{y:.1} ");
        }
        if s.is_error || s.truncated {
            let color = if s.is_error { "#f85149" } else { "#e3b341" };
            let _ = write!(
                dots,
                r#"<circle data-step="{}" cx="{x:.1}" cy="{y:.1}" r="3.4" fill="{color}"/>"#,
                s.step
            );
        }
    }
    let _ = write!(area_pts, "{:.1},{:.1}", w - pad, h - pad);

    format!(
        r##"<svg width="100%" height="{height}" viewBox="0 0 {width} {height}" xmlns="http://www.w3.org/2000/svg">
  <rect width="{width}" height="{height}" rx="8" fill="#0d1117" stroke="#21262d" stroke-width="1"/>
  <polygon points="{area_pts}" fill="#58a6ff" fill-opacity="0.14"/>
  <polyline points="{line_pts}" fill="none" stroke="#58a6ff" stroke-width="2" stroke-linejoin="round"/>
  {dots}
</svg>"##
    )
}

fn short_label(path: &str, repo_dir: &str, home: Option<&Path>) -> String {
    let p = path.replace('\\', "/");
    let r = repo_dir.replace('\\', "/");
    let r_base = r.trim_end_matches('/');
    if !r_base.is_empty()
        && let Some(rest) = p.strip_prefix(r_base)
        && (rest.is_empty() || rest.starts_with('/'))
    {
        return rest.trim_start_matches('/').to_string();
    }
    sessions::format_display_dir(&p, home, 64)
}

fn open_in_browser(path: &Path) {
    #[cfg(target_os = "macos")]
    let res = Command::new("open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    #[cfg(target_os = "windows")]
    let res = Command::new("cmd")
        .args(["/c", "start", ""])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let res = Command::new("xdg-open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Err(e) = res {
        eprintln!("tkr autopsy: could not open browser automatically ({e})");
    }
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(3)).collect();
        out.push_str("...");
        out
    }
}

fn format_k(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn escape_html(s: &str) -> String {
    escape_xml(s).replace('\'', "&#39;")
}
