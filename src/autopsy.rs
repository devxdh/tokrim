//! Single-session forensic autopsy (`tkr autopsy [id|latest|--worst]`).
//!
//! Renders a terminal diagnostic, dark-mode SVG card (`--svg`), or
//! standalone, redacted HTML waterfall (`--html`) across any of the 10 supported harnesses.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Serialize;

use crate::init;
use crate::learn::{has_top_level_chain, normalize_command};
use crate::sessions::{self, EventKind, SessionMeta, SessionTimeline, ToolCategory};
use crate::transformer::redact;
use crate::ui;

const LARGE_OUTPUT_BYTES: usize = 8_192;
mod render;

pub use render::{render_autopsy_html, render_autopsy_markdown, render_autopsy_svg};
use render::{render_terminal, truncate_chars};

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
    pub redaction_count: usize,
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
                let exact_key = raw_cmd.split_whitespace().collect::<Vec<_>>().join(" ");
                if prev_norm_cmd.as_deref() == Some(exact_key.as_str()) {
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
                prev_norm_cmd = Some(exact_key);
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
        redaction_count: secrets,
        max_output_bytes: max_out,
        hotspots,
        largest_outputs,
        steps,
    }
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
    let res = Command::new("rundll32")
        .arg("url.dll,FileProtocolHandler")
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
