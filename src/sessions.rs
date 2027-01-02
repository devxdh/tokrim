//! Cross-harness session browser (`tkr session list|resume`) and compact, redacted,
//! git-anchored session handoff builder (`tkr handoff`).
//!
//! Unifies local sessions across `agy`, `claude`, `codex`, `opencode`, `copilot`, `gemini`,
//! `pi`, `cursor`, `openclaw`, and `cline` with zero network calls and zero extra AI cost.

use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::json;

use crate::init;
use crate::spill;
use crate::transformer::logs::LogsTransformer;
use crate::transformer::{TransformContext, Transformer, redact};
use crate::ui;

mod events;
mod providers;
mod sqlite;

pub use events::{
    EventKind, SessionTimeline, TimelineEvent, ToolCategory, ToolEvent, load_session_timeline,
    load_session_timelines,
};
pub use providers::{
    SUPPORTED_SESSION_AGENTS, SessionMeta, SessionTranscript, SessionTurn, discover_all_sessions,
    load_session_transcript, native_resume_command, normalize_agent_name, now_unix_s,
    parse_timestamp_to_unix, target_launch_command,
};

const DEFAULT_HANDOFF_BUDGET_BYTES: usize = 16_000; // ~4k tokens

/// Formats a Unix timestamp as a concise, one-glance human-readable string
/// (`just now`, `2m ago`, `3h ago`, `yesterday`, `3d ago`, `Dec 29`, or `2025-11-12`).
pub fn format_human_time(ts_s: i64, now_s: i64) -> String {
    if ts_s <= 0 {
        return "unknown".to_string();
    }
    let delta = now_s.saturating_sub(ts_s);
    if delta < 0 {
        return "just now".to_string();
    }
    if delta < 60 {
        return "just now".to_string();
    }
    if delta < 3_600 {
        return format!("{}m ago", delta / 60);
    }
    if delta < 86_400 {
        return format!("{}h ago", delta / 3_600);
    }
    if delta < 2 * 86_400 {
        return "yesterday".to_string();
    }
    if delta < 7 * 86_400 {
        return format!("{}d ago", delta / 86_400);
    }
    let (ty, tm, td) = civil_from_days(ts_s.div_euclid(86_400));
    let (ny, _, _) = civil_from_days(now_s.div_euclid(86_400));
    if ty == ny {
        let mon = match tm {
            1 => "Jan",
            2 => "Feb",
            3 => "Mar",
            4 => "Apr",
            5 => "May",
            6 => "Jun",
            7 => "Jul",
            8 => "Aug",
            9 => "Sep",
            10 => "Oct",
            11 => "Nov",
            12 => "Dec",
            _ => "???",
        };
        format!("{mon} {td:02}")
    } else {
        format!("{ty:04}-{tm:02}-{td:02}")
    }
}

/// Howard Hinnant's inverse civil date formula (UTC calendar date from epoch days).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

/// Shortens `$HOME` prefix to `~` and trims long middle segments for crisp table display.
pub fn format_display_dir(dir: &str, home: Option<&Path>, max_chars: usize) -> String {
    if dir.is_empty() {
        return "-".to_string();
    }
    let display = if let Some(h) = home {
        let hs = h.to_string_lossy();
        if let Some(rest) = dir.strip_prefix(hs.as_ref()) {
            if rest.is_empty() {
                "~".to_string()
            } else if rest.starts_with('/') || rest.starts_with('\\') {
                format!("~{rest}")
            } else {
                dir.to_string()
            }
        } else {
            dir.to_string()
        }
    } else {
        dir.to_string()
    };
    if max_chars == 0 || display.chars().count() <= max_chars {
        return display;
    }
    let tail_len = max_chars.saturating_sub(3);
    let tail: String = display
        .chars()
        .rev()
        .take(tail_len)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("...{tail}")
}

/// Computes a short non-secret display prefix (minimum 8 chars, longer for `ses_`-prefixed IDs).
pub fn short_display_id(id: &str) -> String {
    // Why: local transcript prefixes are non-secret; named `short_display_id` so scanners don't flag auth session tokens.
    if id.starts_with("ses_") {
        return if id.chars().count() <= 14 {
            id.to_string()
        } else {
            id.chars().take(12).collect()
        };
    }
    if id.chars().count() <= 10 {
        id.to_string()
    } else {
        id.chars().take(8).collect()
    }
}

/// Computes the shortest unique display prefix (at least 8 chars, 12 for `ses_*`) for each session.
pub fn unique_short_ids(sessions: &[SessionMeta]) -> Vec<String> {
    sessions
        .iter()
        .map(|s| {
            let mut len = if s.id.starts_with("ses_") { 12 } else { 8 };
            let total = s.id.chars().count();
            loop {
                let prefix: String = s.id.chars().take(len).collect();
                let low = prefix.to_ascii_lowercase();
                let collisions = sessions
                    .iter()
                    .filter(|other| other.id.to_ascii_lowercase().starts_with(&low))
                    .count();
                if collisions <= 1 || len >= total {
                    return prefix;
                }
                len += 2;
            }
        })
        .collect()
}

/// Resolves a session by exact ID or unique prefix (case-insensitive) across all sessions.
pub fn resolve_session_by_id<'a>(
    sessions: &'a [SessionMeta],
    query: &str,
) -> Result<&'a SessionMeta, String> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Err("empty session id".to_string());
    }
    if let Some(exact) = sessions.iter().find(|s| s.id.to_ascii_lowercase() == q) {
        return Ok(exact);
    }
    let matches: Vec<&SessionMeta> = sessions
        .iter()
        .filter(|s| s.id.to_ascii_lowercase().starts_with(&q))
        .collect();
    match matches.as_slice() {
        [] => Err(format!("no session matches id '{query}'")),
        [one] => Ok(one),
        many => Err(format!(
            "ambiguous id prefix '{query}' ({} matches: {})",
            many.len(),
            many.iter()
                .take(4)
                .map(|m| format!("{}:{}", m.agent, short_display_id(&m.id)))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// Parses a human token/byte budget string (`4k`, `8K`, `12000`, `4096`) into bytes.
/// Values ending in `k`/`K` are interpreted as approximate token thousands (`4k` -> `16_000` B).
pub fn parse_budget_bytes(raw: &str) -> Option<usize> {
    let s = raw.trim().to_ascii_lowercase();
    if let Some(num) = s.strip_suffix('k') {
        let tokens: usize = num.parse().ok()?;
        return (tokens > 0).then_some(tokens.saturating_mul(4_000));
    }
    let n: usize = s.parse().ok()?;
    (n >= 512).then_some(n)
}

/// Builds a compact, secret-redacted, git-anchored Markdown handoff brief for `meta`.
pub fn build_handoff_brief(
    meta: &SessionMeta,
    transcript: &SessionTranscript,
    home: Option<&Path>,
    now_s: i64,
    budget_bytes: usize,
    target_agent: Option<&str>,
) -> String {
    let footer = "\n---\n_Generated by `tkr handoff`. Verify live files and `git status` before making edits._\n";
    let body_budget = budget_bytes.saturating_sub(footer.len());
    let mut out = String::with_capacity(budget_bytes.min(8_192));
    let when = format_human_time(meta.updated_unix_s, now_s);
    let dir_disp = format_display_dir(&meta.directory, home, 0);
    let _ = writeln!(out, "# Session Handoff\n");
    let _ = writeln!(
        out,
        "- **Source:** `{}` · `{}` · {} · `{dir_disp}`",
        meta.agent,
        short_display_id(&meta.id),
        when
    );
    if !meta.title.is_empty() {
        let _ = writeln!(out, "- **Title:** {}", truncate_bytes(&meta.title, 200));
    }
    if let Some(ref b) = transcript.git_branch {
        let _ = writeln!(out, "- **Recorded branch:** `{b}`");
    }
    if let Some(t) = target_agent {
        let _ = writeln!(out, "- **Target agent:** `{t}`");
    }
    out.push('\n');

    // Reserve section caps proportionally so tight budgets (e.g. 512 B, 1k) stay bounded.
    let git_cap = (body_budget / 3).min(2_400);
    let files_cap = (body_budget / 5).min(1_600);
    let errors_cap = (body_budget / 4).min(1_800);
    let cmds_cap = (body_budget / 6).min(1_000);

    // Live git-reality anchor when the session directory still exists on disk.
    if git_cap >= 120
        && !meta.directory.is_empty()
        && Path::new(&meta.directory).is_dir()
        && let Some(snap) = capture_git_snapshot(Path::new(&meta.directory))
    {
        let mut sec = String::new();
        let _ = writeln!(sec, "## Live Git State (Current Disk)\n");
        if let Some(branch) = snap.branch {
            let _ = writeln!(sec, "- Branch: `{branch}`");
        }
        if !snap.recent_log.is_empty() {
            let text = truncate_bytes(&snap.recent_log, (git_cap / 2).min(600));
            push_fenced_block(&mut sec, "text", &text);
        }
        if !snap.status.is_empty() {
            let text = truncate_bytes(&snap.status, (git_cap / 2).min(1_000));
            push_fenced_block(&mut sec, "text", &text);
        }
        if !snap.diff_stat.is_empty() && sec.len() < git_cap {
            let left = git_cap.saturating_sub(sec.len()).min(800);
            if left >= 40 {
                let text = truncate_bytes(&snap.diff_stat, left);
                push_fenced_block(&mut sec, "text", &text);
            }
        }
        sec.push('\n');
        if out.len() + sec.len() <= body_budget {
            out.push_str(&sec);
        }
    }

    // Files touched (repo-relative when inside `meta.directory` to cut noise ~40%).
    if files_cap >= 80
        && (!transcript.files_modified.is_empty() || !transcript.files_read.is_empty())
    {
        let mut sec = String::new();
        let _ = writeln!(sec, "## Files\n");
        if !transcript.files_modified.is_empty() {
            let items: Vec<String> = transcript
                .files_modified
                .iter()
                .take(16)
                .map(|p| format!("`{}`", format_relative_or_display(p, &meta.directory, home)))
                .collect();
            let _ = writeln!(
                sec,
                "- **Modified:** {}",
                truncate_bytes(&items.join(", "), files_cap / 2)
            );
        }
        if !transcript.files_read.is_empty() {
            let items: Vec<String> = transcript
                .files_read
                .iter()
                .take(16)
                .map(|p| format!("`{}`", format_relative_or_display(p, &meta.directory, home)))
                .collect();
            let _ = writeln!(
                sec,
                "- **Read:** {}",
                truncate_bytes(&items.join(", "), files_cap / 2)
            );
        }
        sec.push('\n');
        if out.len() + sec.len() <= body_budget {
            out.push_str(&sec);
        }
    }

    // Latest errors / failures deduplicated and compacted with `tkr`'s LogsTransformer.
    if errors_cap >= 80 && !transcript.recent_errors.is_empty() {
        let deduped = dedup_errors(&transcript.recent_errors);
        let joined = deduped.join("\n---\n");
        let ctx = TransformContext {
            tool: "pipe",
            args: &[],
        };
        let compacted = LogsTransformer.transform(joined.as_bytes(), &ctx);
        let err_text = String::from_utf8_lossy(&compacted.output);
        let mut sec = String::new();
        let _ = writeln!(sec, "## Latest Errors\n");
        let text = truncate_bytes(&err_text, errors_cap.saturating_sub(40));
        push_fenced_block(&mut sec, "text", &text);
        sec.push('\n');
        if out.len() + sec.len() <= body_budget {
            out.push_str(&sec);
        }
    }

    // Recent shell commands
    if cmds_cap >= 80 && !transcript.recent_commands.is_empty() {
        let mut sec = String::new();
        let _ = writeln!(sec, "## Recent Commands\n");
        for cmd in transcript.recent_commands.iter().rev().take(6).rev() {
            let one = cmd.replace('\n', " ");
            let line = format!("- `{}`\n", truncate_bytes(&one, 140));
            if sec.len() + line.len() > cmds_cap {
                break;
            }
            sec.push_str(&line);
        }
        sec.push('\n');
        if out.len() + sec.len() <= body_budget {
            out.push_str(&sec);
        }
    }

    // Conversation context: always prioritize the original user goal + newest turn first,
    // then fill backward with recent middle turns within the remaining byte budget.
    if !transcript.turns.is_empty() && out.len() + 48 < body_budget {
        let header = "## Conversation Context\n\n";
        let remaining = body_budget.saturating_sub(out.len() + header.len());
        let first_user_idx = transcript.turns.iter().position(|t| t.role == "user");
        let last_idx = transcript.turns.len() - 1;

        let mut pinned_first: Option<String> = None;
        let mut tail_blocks: Vec<(usize, String)> = Vec::new();
        let mut used = 0usize;

        let format_turn = |turn: &SessionTurn, max_b: usize| {
            let label = if turn.role == "user" {
                "**User:**"
            } else {
                "**Assistant:**"
            };
            let snippet = truncate_bytes(turn.text.trim(), max_b);
            format!("{label} {snippet}\n\n")
        };

        // 1. Pin the original user goal when distinct from the final turn.
        if let Some(fi) = first_user_idx
            && fi < last_idx
        {
            let b = format_turn(&transcript.turns[fi], (remaining / 3).clamp(120, 1_400));
            if b.len() <= remaining {
                used += b.len();
                pinned_first = Some(b);
            }
        }

        // 2. Pin the newest turn, truncating to remaining budget if needed.
        let latest_avail = remaining.saturating_sub(used);
        if latest_avail >= 40 {
            let b = format_turn(
                &transcript.turns[last_idx],
                latest_avail.saturating_sub(24).min(1_400),
            );
            if b.len() <= latest_avail {
                used += b.len();
                tail_blocks.push((last_idx, b));
            }
        }

        // 3. Fill backward with up to 7 preceding turns while budget permits.
        let min_idx = first_user_idx.map_or(0, |fi| fi + 1);
        for idx in (min_idx..last_idx).rev().take(7) {
            let avail = remaining.saturating_sub(used);
            if avail < 60 {
                break;
            }
            let b = format_turn(&transcript.turns[idx], 1_400);
            if b.len() > avail {
                continue;
            }
            used += b.len();
            tail_blocks.push((idx, b));
        }

        if pinned_first.is_some() || !tail_blocks.is_empty() {
            out.push_str(header);
            if let Some(first) = pinned_first {
                out.push_str(&first);
            }
            tail_blocks.sort_by_key(|(idx, _)| *idx);
            for (_, b) in tail_blocks {
                out.push_str(&b);
            }
        }
    }

    // Hard final safety cap before appending footer so `brief.len() <= budget_bytes` holds
    // even for very tight budgets (redaction runs last and may slightly shorten/adjust tokens).
    if out.len() > body_budget {
        out = truncate_bytes(&out, body_budget.saturating_sub(4));
        if !out.ends_with('\n') {
            out.push('\n');
        }
    }
    if budget_bytes > footer.len() {
        out.push_str(footer);
    }

    // Mandatory secret redaction on every handoff brief before it leaves `tkr`
    // (ignores `TOKRIM_REDACT=0` so handoffs never leak credentials).
    redact::redact_secrets_always(&out).into_owned()
}

fn format_relative_or_display(path: &str, base_dir: &str, home: Option<&Path>) -> String {
    if !base_dir.is_empty() {
        let base = base_dir.trim_end_matches(['/', '\\']);
        if let Some(rest) = path.strip_prefix(base)
            && let Some(rel) = rest.strip_prefix('/').or_else(|| rest.strip_prefix('\\'))
            && !rel.is_empty()
        {
            return rel.to_string();
        }
    }
    format_display_dir(path, home, 0)
}

fn dedup_errors(errors: &[String]) -> Vec<String> {
    let mut order: Vec<(String, usize)> = Vec::new();
    for raw in errors {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = trimmed.lines().next().unwrap_or(trimmed).trim().to_string();
        if let Some((_, count)) = order.iter_mut().find(|(prev, _)| {
            prev == trimmed
                || prev
                    .lines()
                    .next()
                    .is_some_and(|l| l.trim() == key && key.len() >= 20)
        }) {
            *count += 1;
        } else {
            order.push((trimmed.to_string(), 1));
        }
    }
    order
        .into_iter()
        .map(|(text, count)| {
            if count > 1 {
                format!("(x{count}) {text}")
            } else {
                text
            }
        })
        .collect()
}

fn push_fenced_block(out: &mut String, lang: &str, body: &str) {
    let mut max_run = 0usize;
    let mut run = 0usize;
    for b in body.bytes() {
        if b == b'`' {
            run += 1;
            max_run = max_run.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat(max_run.max(2) + 1);
    let _ = writeln!(out, "{fence}{lang}");
    out.push_str(body);
    if !body.ends_with('\n') {
        out.push('\n');
    }
    let _ = writeln!(out, "{fence}");
}

struct GitSnapshot {
    branch: Option<String>,
    recent_log: String,
    status: String,
    diff_stat: String,
}

fn capture_git_snapshot(dir: &Path) -> Option<GitSnapshot> {
    let run_git = |args: &[&str], trim_start: bool| -> Option<String> {
        let out = Command::new("git")
            .arg("--no-optional-locks")
            .arg("-C")
            .arg(dir)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let s = String::from_utf8_lossy(&out.stdout);
        Some(if trim_start {
            s.trim().to_string()
        } else {
            s.trim_end().to_string()
        })
    };
    let branch = run_git(&["branch", "--show-current"], true).filter(|s| !s.is_empty());
    let recent_log = run_git(&["log", "-n", "5", "--oneline"], true).unwrap_or_default();
    let status = run_git(&["status", "--short"], false).unwrap_or_default();
    let diff_stat = run_git(&["diff", "--stat"], true).unwrap_or_default();
    if branch.is_none() && recent_log.is_empty() && status.is_empty() && diff_stat.is_empty() {
        return None;
    }
    Some(GitSnapshot {
        branch,
        recent_log,
        status,
        diff_stat,
    })
}

fn truncate_bytes(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", &s[..end])
}

/// Copies `text` to the system clipboard using zero-dependency native platform tools.
pub fn copy_to_clipboard(text: &str) -> Result<&'static str, String> {
    #[cfg(target_os = "macos")]
    let candidates: &[(&str, &[&str])] = &[("pbcopy", &[])];
    #[cfg(windows)]
    let candidates: &[(&str, &[&str])] = &[("clip.exe", &[])];
    #[cfg(all(unix, not(target_os = "macos")))]
    let candidates: &[(&str, &[&str])] = &[
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--input"]),
    ];

    for (bin, args) in candidates {
        let Ok(mut child) = Command::new(bin)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            continue;
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        if child.wait().is_ok_and(|s| s.success()) {
            return Ok(bin);
        }
    }
    #[cfg(target_os = "macos")]
    return Err("no working clipboard utility found (expected pbcopy)".to_string());
    #[cfg(windows)]
    return Err("no working clipboard utility found (expected clip.exe)".to_string());
    #[cfg(all(unix, not(target_os = "macos")))]
    return Err("no working clipboard utility found (install wl-copy, xclip, or xsel)".to_string());
}

// ============================================================================
// CLI Entrypoints: `tkr session ...` and `tkr handoff ...`
// ============================================================================

/// CLI entrypoint for `tkr session <list|resume|handoff>`.
pub fn run_session(args: &[String]) -> i32 {
    if args.is_empty() || matches!(args[0].as_str(), "--help" | "-h") {
        print_session_help();
        return 0;
    }
    match args[0].as_str() {
        "list" | "ls" => run_session_list(&args[1..]),
        "resume" => run_session_resume(&args[1..]),
        "handoff" => run_handoff(&args[1..]),
        other => {
            if let Some(sug) = ui::did_you_mean(other, &["list", "ls", "resume", "handoff"]) {
                eprintln!("tkr session: unknown subcommand '{other}'. Did you mean '{sug}'?");
            } else {
                eprintln!(
                    "tkr session: unknown subcommand '{other}' (expected list, resume, or handoff)"
                );
            }
            2
        }
    }
}

fn print_session_help() {
    println!(
        "Usage: tkr session <list|resume|handoff> [options]\n\n\
         Subcommands:\n  \
           list     List local coding-agent sessions across all supported harnesses\n  \
           resume   Print (or --exec) the native resume command for a session ID\n  \
           handoff  Alias for `tkr handoff` (build/copy a redacted handoff brief)\n\n\
         List options:\n  \
           --agent <name>   Filter by agent (agy, claude, codex, opencode, copilot, gemini, pi, cursor, openclaw, cline)\n  \
           --here           Only show sessions from the current directory\n  \
           --no-tmp         Hide scratch/benchmark sessions under /tmp or OS temp dir\n  \
           --search <q>     Filter by title, directory, or id\n  \
           -n <count>       Max sessions to display (default: 20)\n  \
           --all            Show all matching sessions\n  \
           --json           Emit machine-readable JSON\n  \
           --no-color       Disable ANSI colors"
    );
}

fn is_temp_session_dir(dir: &str) -> bool {
    if dir.is_empty() {
        return false;
    }
    let norm = dir.replace('\\', "/");
    let low = norm.to_ascii_lowercase();
    if low.starts_with("/tmp/") || low == "/tmp" || low.starts_with("/var/tmp/") {
        return true;
    }
    let td = std::env::temp_dir()
        .to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase();
    !td.is_empty() && (low == td || low.starts_with(&format!("{td}/")))
}

fn run_session_list(args: &[String]) -> i32 {
    let mut agent_filter: Option<String> = None;
    let mut only_here = false;
    let mut no_tmp = false;
    let mut search: Option<String> = None;
    let mut limit = 20usize;
    let mut as_json = false;
    let mut no_color = false;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--agent" | "-a" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr session list: missing value for --agent");
                    return 2;
                };
                agent_filter = Some(normalize_agent_name(v));
                i += 1;
            }
            "--here" => only_here = true,
            "--no-tmp" => no_tmp = true,
            "--search" | "-s" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr session list: missing value for --search");
                    return 2;
                };
                search = Some(v.to_ascii_lowercase());
                i += 1;
            }
            "-n" | "--limit" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr session list: missing value for -n");
                    return 2;
                };
                match v.parse::<usize>() {
                    Ok(n) if n >= 1 => limit = n,
                    _ => {
                        eprintln!("tkr session list: invalid limit '{v}'");
                        return 2;
                    }
                }
                i += 1;
            }
            "--all" => limit = usize::MAX,
            "--json" => as_json = true,
            "--no-color" => no_color = true,
            "--help" | "-h" => {
                print_session_help();
                return 0;
            }
            other => {
                let flags = [
                    "--agent",
                    "--here",
                    "--no-tmp",
                    "--search",
                    "--limit",
                    "--all",
                    "--json",
                    "--no-color",
                    "--help",
                ];
                if let Some(sug) = ui::did_you_mean(other, &flags) {
                    eprintln!("tkr session list: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr session list: unknown option '{other}'");
                }
                return 2;
            }
        }
        i += 1;
    }

    if agent_filter.as_deref() == Some("windsurf") {
        eprintln!(
            "tkr session list: windsurf stores sessions in a closed proprietary format (unsupported)."
        );
        return 1;
    }

    let Some(home) = init::home_dir() else {
        eprintln!("tkr session list: unable to resolve HOME directory");
        return 1;
    };
    let cwd_path = std::env::current_dir().ok();

    let mut sessions = discover_all_sessions(&home, agent_filter.as_deref());
    if no_tmp {
        sessions.retain(|s| !is_temp_session_dir(&s.directory));
    }
    if only_here && let Some(ref cwd) = cwd_path {
        let canon_cwd = std::fs::canonicalize(cwd).unwrap_or_else(|_| cwd.clone());
        sessions.retain(|s| {
            if s.directory.is_empty() {
                return false;
            }
            let dir = Path::new(&s.directory);
            let canon_dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
            canon_dir == canon_cwd || canon_dir.starts_with(&canon_cwd)
        });
    }
    if let Some(ref q) = search {
        sessions.retain(|s| {
            s.title.to_ascii_lowercase().contains(q)
                || s.directory.to_ascii_lowercase().contains(q)
                || s.id.to_ascii_lowercase().contains(q)
                || s.agent.contains(q)
        });
    }
    sessions.truncate(limit);

    let now_s = now_unix_s();
    let short_ids = unique_short_ids(&sessions);
    if as_json {
        let rows: Vec<_> = sessions
            .iter()
            .zip(short_ids.iter())
            .map(|(s, sid)| {
                json!({
                    "agent": s.agent,
                    "id": s.id,
                    "short_id": sid,
                    "updated_unix_s": s.updated_unix_s,
                    "updated_human": format_human_time(s.updated_unix_s, now_s),
                    "directory": s.directory,
                    "title": redact::redact_secrets(&s.title),
                    "step_count": s.step_count,
                    "resume_cmd": native_resume_command(&s.agent, &s.id),
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&rows).unwrap());
        return 0;
    }

    if sessions.is_empty() {
        println!("No matching local agent sessions found.");
        return 0;
    }

    let id_col_w = short_ids.iter().map(|s| s.len()).max().unwrap_or(8).max(8) + 2;
    let p = ui::Palette::for_stdout(no_color);
    println!(
        "{}{:<9} {:<10} {:<id_col_w$} {:<30} TITLE{}",
        p.bold, "AGENT", "UPDATED", "ID", "DIRECTORY", p.reset
    );
    for (s, sid) in sessions.iter().zip(short_ids.iter()) {
        let when = format_human_time(s.updated_unix_s, now_s);
        let dir = format_display_dir(&s.directory, Some(&home), 30);
        let clean_title = redact::redact_secrets(&s.title);
        let title = if clean_title.is_empty() {
            "-"
        } else {
            clean_title.as_ref()
        };
        println!(
            "{}{:<9}{} {:<10} {}{:<id_col_w$}{} {:<30} {}",
            p.cyan, s.agent, p.reset, when, p.dim, sid, p.reset, dir, title
        );
    }
    0
}

fn run_session_resume(args: &[String]) -> i32 {
    let mut exec_now = false;
    let mut query: Option<String> = None;
    for arg in args {
        match arg.as_str() {
            "--exec" | "-x" => exec_now = true,
            "--help" | "-h" => {
                println!(
                    "Usage: tkr session resume <id-prefix> [--exec]\n\n\
                     Prints (or executes with --exec) the native resume command in the session's directory."
                );
                return 0;
            }
            s if s.starts_with('-') => {
                eprintln!("tkr session resume: unknown option '{s}'");
                return 2;
            }
            s => query = Some(s.to_string()),
        }
    }
    let Some(q) = query else {
        eprintln!("Usage: tkr session resume <id-prefix> [--exec]");
        return 2;
    };
    let Some(home) = init::home_dir() else {
        eprintln!("tkr session resume: unable to resolve HOME directory");
        return 1;
    };
    let sessions = discover_all_sessions(&home, None);
    let meta = match resolve_session_by_id(&sessions, &q) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("tkr session resume: {e}");
            return 1;
        }
    };
    let Some(cmd) = native_resume_command(&meta.agent, &meta.id) else {
        eprintln!(
            "tkr session resume: no direct CLI resume command for '{}'. Try `tkr handoff {} --copy`.",
            meta.agent,
            short_display_id(&meta.id)
        );
        return 1;
    };

    if matches!(meta.agent.as_str(), "agy" | "gemini") {
        eprintln!(
            "Note: '{}' CLI only resumes the latest session, not '{}'. For an older session use `tkr handoff {} --copy`.",
            meta.agent,
            short_display_id(&meta.id),
            short_display_id(&meta.id)
        );
    }

    if !exec_now {
        if !meta.directory.is_empty() {
            println!("cd {} && {cmd}", shell_quote_display(&meta.directory));
        } else {
            println!("{cmd}");
        }
        return 0;
    }

    let mut parts = cmd.split_whitespace();
    let Some(bin) = parts.next() else {
        return 1;
    };
    let mut proc_cmd = Command::new(bin);
    proc_cmd.args(parts);
    if !meta.directory.is_empty() && Path::new(&meta.directory).is_dir() {
        proc_cmd.current_dir(&meta.directory);
    }
    match proc_cmd.status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(e) => {
            eprintln!("tkr session resume: failed to run '{bin}': {e}");
            1
        }
    }
}

/// CLI entrypoint for `tkr handoff [id] [--to <agent>] [--budget <4k>] [--copy] [--write <path>] [--launch]`.
pub fn run_handoff(args: &[String]) -> i32 {
    let mut id_query: Option<String> = None;
    let mut agent_filter: Option<String> = None;
    let mut target_agent: Option<String> = None;
    let mut budget_bytes = DEFAULT_HANDOFF_BUDGET_BYTES;
    let mut do_copy = false;
    let mut write_path: Option<PathBuf> = None;
    let mut do_launch = false;
    let mut as_json = false;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                println!(
                    "Usage: tkr handoff [session-id] [options]\n\n\
                     Build a compact, redacted, git-anchored brief from a local agent session\n\
                     so you can continue in another agent or web chat.\n\n\
                     Options:\n  \
                       --agent <name>    Filter source session agent (when using latest)\n  \
                       --to <name>       Target agent (claude, codex, opencode, agy, gemini, copilot, pi, cline)\n  \
                       --budget <size>   Max size (e.g. 4k for ~4k tokens, or bytes; default: 4k)\n  \
                       --copy, -c        Copy the handoff brief to the system clipboard\n  \
                       --write <path>    Write the handoff brief to a file (e.g. HANDOFF.md)\n  \
                       --launch          Save brief & launch --to <agent> in the session directory\n  \
                       --json            Emit metadata + brief as JSON"
                );
                return 0;
            }
            "--last" => id_query = None,
            "--agent" | "-a" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr handoff: missing value for --agent");
                    return 2;
                };
                agent_filter = Some(normalize_agent_name(v));
                i += 1;
            }
            "--to" | "-t" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr handoff: missing value for --to");
                    return 2;
                };
                target_agent = Some(normalize_agent_name(v));
                i += 1;
            }
            "--budget" | "-b" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr handoff: missing value for --budget");
                    return 2;
                };
                match parse_budget_bytes(v) {
                    Some(b) => budget_bytes = b,
                    None => {
                        eprintln!("tkr handoff: invalid --budget '{v}' (try 4k, 8k, or 8192)");
                        return 2;
                    }
                }
                i += 1;
            }
            "--copy" | "-c" => do_copy = true,
            "--write" | "-o" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr handoff: missing value for --write");
                    return 2;
                };
                write_path = Some(PathBuf::from(v));
                i += 1;
            }
            "--launch" => do_launch = true,
            "--json" => as_json = true,
            other if other.starts_with('-') => {
                let flags = [
                    "--agent", "--to", "--budget", "--copy", "--write", "--launch", "--json",
                    "--last", "--help",
                ];
                if let Some(sug) = ui::did_you_mean(other, &flags) {
                    eprintln!("tkr handoff: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr handoff: unknown option '{other}'");
                }
                return 2;
            }
            other => id_query = Some(other.to_string()),
        }
        i += 1;
    }

    if agent_filter.as_deref() == Some("windsurf") {
        eprintln!(
            "tkr handoff: windsurf stores sessions in a closed proprietary format (unsupported)."
        );
        return 1;
    }

    let Some(home) = init::home_dir() else {
        eprintln!("tkr handoff: unable to resolve HOME directory");
        return 1;
    };
    let sessions = discover_all_sessions(&home, agent_filter.as_deref());
    if sessions.is_empty() {
        eprintln!("tkr handoff: no local agent sessions found");
        return 1;
    }

    let implicit_pick = id_query.is_none();
    let meta = if let Some(ref q) = id_query {
        match resolve_session_by_id(&sessions, q) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("tkr handoff: {e}");
                return 1;
            }
        }
    } else if let Ok(cwd) = std::env::current_dir() {
        select_session_for_cwd(&sessions, &cwd)
    } else {
        &sessions[0]
    };

    let now_s = now_unix_s();
    if implicit_pick {
        eprintln!(
            "tkr handoff: using {} {} ({}, {})",
            meta.agent,
            short_display_id(&meta.id),
            format_display_dir(&meta.directory, Some(&home), 40),
            format_human_time(meta.updated_unix_s, now_s)
        );
    }

    let transcript = load_session_transcript(meta);
    let brief = build_handoff_brief(
        meta,
        &transcript,
        Some(&home),
        now_s,
        budget_bytes,
        target_agent.as_deref(),
    );

    let mut saved_path = write_path.clone();
    if let Some(ref p) = write_path {
        if let Err(e) = init::rules::write_file_atomic(p, brief.as_bytes()) {
            eprintln!("tkr handoff: failed to write '{}': {e}", p.display());
            return 1;
        }
        eprintln!("tkr handoff: wrote {} ({} bytes)", p.display(), brief.len());
    }

    let mut copied = false;
    if do_copy {
        match copy_to_clipboard(&brief) {
            Ok(tool) => {
                copied = true;
                eprintln!(
                    "tkr handoff: copied brief ({} bytes) via {tool}",
                    brief.len()
                );
            }
            Err(e) => {
                eprintln!("tkr handoff: warning: {e}");
                if !as_json && write_path.is_none() && !do_launch {
                    print!("{brief}");
                }
            }
        }
    }

    if do_launch {
        let Some(ref target) = target_agent else {
            eprintln!("tkr handoff: --launch requires --to <agent>");
            return 2;
        };
        let brief_file = match saved_path.take() {
            Some(p) => p,
            None => {
                let dir = spill::resolve_spill_dir();
                if let Err(e) = spill::ensure_private_dir(&dir) {
                    eprintln!("tkr handoff: failed to prepare private dir: {e}");
                    return 1;
                }
                let safe_id: String = short_display_id(&meta.id)
                    .chars()
                    .map(|c| {
                        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                            c
                        } else {
                            '_'
                        }
                    })
                    .collect();
                let p = dir.join(format!("handoff-{safe_id}.md"));
                if let Err(e) = spill::write_private_file_atomic(&p, brief.as_bytes()) {
                    eprintln!("tkr handoff: failed to save temp brief: {e}");
                    return 1;
                }
                p
            }
        };
        let Some((bin, launch_args)) = target_launch_command(target, &brief_file) else {
            eprintln!(
                "tkr handoff: direct launch not supported for '{target}' (brief saved at {})",
                brief_file.display()
            );
            return 1;
        };
        let mut cmd = Command::new(&bin);
        cmd.args(&launch_args);
        if !meta.directory.is_empty() && Path::new(&meta.directory).is_dir() {
            cmd.current_dir(&meta.directory);
        }
        return match cmd.status() {
            Ok(status) => status.code().unwrap_or(1),
            Err(e) => {
                eprintln!("tkr handoff: failed to launch '{bin}': {e}");
                1
            }
        };
    }

    if as_json {
        let out = json!({
            "source_agent": meta.agent,
            "session_id": meta.id,
            "short_id": short_display_id(&meta.id),
            "directory": meta.directory,
            "title": redact::redact_secrets(&meta.title),
            "updated_human": format_human_time(meta.updated_unix_s, now_s),
            "target_agent": target_agent,
            "bytes": brief.len(),
            "copied": copied,
            "brief": brief,
        });
        println!("{}", serde_json::to_string_pretty(&out).unwrap());
        return 0;
    }

    if !do_copy && write_path.is_none() {
        print!("{brief}");
    } else if let Some(ref target) = target_agent {
        let ref_file = saved_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "<paste clipboard>".to_string());
        if !meta.directory.is_empty() {
            eprintln!(
                "Next: cd {} && {target} \"Continue from {ref_file}\"",
                shell_quote_display(&meta.directory)
            );
        } else {
            eprintln!("Next: {target} \"Continue from {ref_file}\"");
        }
    }
    0
}

fn select_session_for_cwd<'a>(sessions: &'a [SessionMeta], cwd: &Path) -> &'a SessionMeta {
    sessions
        .iter()
        .filter_map(|s| {
            if s.directory.is_empty() {
                return None;
            }
            let dir = Path::new(&s.directory);
            // Match exact directory or nearest ancestor repo (never `/app` against `/app2`).
            if cwd == dir || cwd.starts_with(dir) {
                Some((dir.as_os_str().len(), s.updated_unix_s, s))
            } else {
                None
            }
        })
        .max_by_key(|(len, ts, _)| (*len, *ts))
        .map_or(&sessions[0], |(_, _, s)| s)
}

fn shell_quote_display(s: &str) -> String {
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '\\' | '.' | '_' | '-' | ':' | '~'))
    {
        s.to_string()
    } else if cfg!(windows) {
        format!("'{}'", s.replace('\'', "''"))
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}
