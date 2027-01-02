//! CLI entrypoints for `tkr session list|resume` and `tkr handoff`.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::json;

use super::{
    DEFAULT_HANDOFF_BUDGET_BYTES, SessionMeta, build_handoff_brief, copy_to_clipboard,
    discover_all_sessions, format_display_dir, format_human_time, load_session_transcript,
    native_resume_command, normalize_agent_name, now_unix_s, parse_budget_bytes,
    resolve_session_by_id, short_display_id, target_launch_command, unique_short_ids,
};
use crate::init;
use crate::spill;
use crate::transformer::redact;
use crate::ui;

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
    let canon_cwd = std::fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_path_buf());
    sessions
        .iter()
        .filter_map(|s| {
            if s.directory.is_empty() {
                return None;
            }
            let dir = Path::new(&s.directory);
            let canon_dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
            // Match exact directory or nearest ancestor repo (never `/app` against `/app2`).
            if canon_cwd == canon_dir || canon_cwd.starts_with(&canon_dir) {
                Some((canon_dir.as_os_str().len(), s.updated_unix_s, s))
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
