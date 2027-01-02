//! CLI entrypoint for `tkr undo`.

use std::path::PathBuf;

use serde_json::json;

use super::guard::{check_dangerous_command, is_guard_enabled, is_retry_enabled};
use super::snapshot::{
    diff_snapshot, file_exists_in_snapshot, find_git_root, is_safe_repo_rel_path, is_undo_enabled,
    list_snapshots, plan_restore, prune_snapshots, restore_single_file, restore_snapshot,
};
use crate::ui;

/// Runs `tkr undo [step] [options]`.
pub fn run_undo(args: &[String]) -> i32 {
    let mut show_list = false;
    let mut show_status = false;
    let mut show_diff = false;
    let mut dry_run = false;
    let mut show_all = false;
    let mut prune = false;
    let mut prune_days: Option<u64> = None;
    let mut single_file: Option<PathBuf> = None;
    let mut session_filter: Option<String> = None;
    let mut check_cmd: Option<String> = None;
    let mut as_json = false;
    let mut no_color = false;
    let mut target: Option<String> = None;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                print_undo_help();
                return 0;
            }
            "--list" | "-l" | "list" | "ls" => show_list = true,
            "--status" | "status" => show_status = true,
            "--diff" | "diff" => show_diff = true,
            "--dry-run" => dry_run = true,
            "--all" => show_all = true,
            "--prune" | "prune" => prune = true,
            "--days" | "-d" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr undo: missing value for --days");
                    return 2;
                };
                match v.parse::<u64>() {
                    Ok(n) if n >= 1 => prune_days = Some(n),
                    _ => {
                        eprintln!(
                            "tkr undo: invalid --days '{v}' (expected positive integer; omit --days to prune all)"
                        );
                        return 2;
                    }
                }
                i += 1;
            }
            "--file" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr undo: missing value for --file");
                    return 2;
                };
                single_file = Some(PathBuf::from(v));
                i += 1;
            }
            s if s.starts_with("--file=") => {
                let v = &s["--file=".len()..];
                if v.is_empty() {
                    eprintln!("tkr undo: missing value for --file");
                    return 2;
                }
                single_file = Some(PathBuf::from(v));
            }
            "--session" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr undo: missing value for --session");
                    return 2;
                };
                if v.is_empty() {
                    eprintln!("tkr undo: missing value for --session");
                    return 2;
                }
                session_filter = Some(v.to_string());
                i += 1;
            }
            s if s.starts_with("--session=") => {
                let v = &s["--session=".len()..];
                if v.is_empty() {
                    eprintln!("tkr undo: missing value for --session");
                    return 2;
                }
                session_filter = Some(v.to_string());
            }
            "--check" => {
                let rest = &args[i + 1..];
                if rest.is_empty() {
                    eprintln!("tkr undo: missing command for --check");
                    return 2;
                }
                check_cmd = Some(rest.join(" "));
                break;
            }
            "--json" => as_json = true,
            "--no-color" => no_color = true,
            other if other.starts_with('-') => {
                let flags = [
                    "--list",
                    "--diff",
                    "--status",
                    "--dry-run",
                    "--all",
                    "--prune",
                    "--days",
                    "--file",
                    "--session",
                    "--check",
                    "--json",
                    "--no-color",
                    "--help",
                ];
                if let Some(sug) = ui::did_you_mean(other, &flags) {
                    eprintln!("tkr undo: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr undo: unknown option '{other}'");
                }
                return 2;
            }
            pos => {
                if target.is_some() {
                    eprintln!("tkr undo: unexpected extra argument '{pos}'");
                    return 2;
                }
                target = Some(pos.to_string());
            }
        }
        i += 1;
    }

    if let Some(ref cmd) = check_cmd {
        return match check_dangerous_command(cmd) {
            Some(v) => {
                if as_json {
                    println!(
                        "{}",
                        json!({
                            "blocked": true,
                            "enforced": is_guard_enabled(),
                            "rule": v.rule,
                            "reason": v.reason
                        })
                    );
                } else {
                    eprintln!("WOULD BLOCK [{}]: {}", v.rule, v.reason);
                    if !is_guard_enabled() {
                        eprintln!("Note: set TOKRIM_GUARD=1 to enforce static command blocks.");
                    }
                }
                1
            }
            None => {
                if as_json {
                    println!("{}", json!({ "blocked": false }));
                } else {
                    println!("Allowed: {cmd}");
                }
                0
            }
        };
    }

    let Ok(cwd) = std::env::current_dir() else {
        eprintln!("tkr undo: unable to read current directory");
        return 1;
    };
    let Some(repo_root) = find_git_root(&cwd) else {
        eprintln!("tkr undo: not inside a git repository");
        return 1;
    };

    let p = ui::Palette::for_stdout(no_color);

    if prune {
        let removed = prune_snapshots(&repo_root, prune_days);
        if as_json {
            println!("{}", json!({ "removed_refs": removed }));
        } else {
            println!("Pruned {removed} undo ref(s).");
        }
        return 0;
    }

    // Load full history when resolving an explicit step/ID so older snapshots work without --all.
    let resolving_explicit =
        !show_list && !show_status && target.as_deref().is_some_and(|t| t != "latest");
    let max_items = if show_all || resolving_explicit {
        None
    } else {
        Some(20)
    };
    let records = list_snapshots(&repo_root, session_filter.as_deref(), max_items);

    if show_status {
        if as_json {
            println!(
                "{}",
                json!({
                    "repo": repo_root.to_string_lossy(),
                    "snapshots": records.len(),
                    "undo_enabled": is_undo_enabled(),
                    "retry_breaker_enabled": is_retry_enabled(),
                    "guard_enabled": is_guard_enabled(),
                    "latest": records.first(),
                })
            );
        } else {
            println!(
                "{}tkr undo{} · {} · {} snapshot(s)",
                p.bold,
                p.reset,
                repo_root.display(),
                records.len()
            );
            println!(
                "  Snapshots: {}  ·  Retry breaker: {}  ·  Guard: {}",
                if is_undo_enabled() {
                    "on"
                } else {
                    "off (TOKRIM_UNDO=0)"
                },
                if is_retry_enabled() {
                    "on"
                } else {
                    "off (TOKRIM_RETRY=0)"
                },
                if is_guard_enabled() {
                    "on (TOKRIM_GUARD=1)"
                } else {
                    "off (opt-in: TOKRIM_GUARD=1)"
                }
            );
            if let Some(latest) = records.first() {
                println!(
                    "  Latest:    #{} {} ({}) {}",
                    latest.index, latest.short_id, latest.when, latest.cmd
                );
            }
        }
        return 0;
    }

    if show_list {
        if as_json {
            println!(
                "{}",
                serde_json::to_string_pretty(&records).unwrap_or_else(|_| "[]".to_string())
            );
            return 0;
        }
        if records.is_empty() {
            println!("No `tkr undo` snapshots recorded for this repository yet.");
            println!(
                "Snapshots are saved automatically before agent shell commands once `tkr init --hook` is installed."
            );
            return 0;
        }
        println!(
            "{}#   ID        WHEN        AGENT     KIND      COMMAND{}",
            p.bold, p.reset
        );
        for rec in &records {
            let kind = if rec.kind == "pre-undo" {
                "backup"
            } else {
                rec.kind.as_str()
            };
            let agent_preview: String = rec.tool.chars().take(9).collect();
            let cmd_preview: String = rec.cmd.chars().take(52).collect();
            println!(
                "{:<3} {}{:<9}{} {:<11} {:<9} {:<9} {}",
                rec.index,
                p.cyan,
                rec.short_id,
                p.reset,
                rec.when,
                agent_preview,
                kind,
                cmd_preview
            );
        }
        println!(
            "\nRun {}tkr undo --diff{} to inspect changes, {}tkr undo{} to revert #1, or {}tkr undo --file <path>{}.",
            p.bold, p.reset, p.bold, p.reset, p.bold, p.reset
        );
        return 0;
    }

    if records.is_empty() {
        eprintln!("tkr undo: no snapshots found for this repository");
        return 1;
    }

    let chosen = if let Some(ref q) = target
        && q != "latest"
    {
        if let Ok(num) = q.parse::<usize>()
            && let Some(rec) = records.iter().find(|r| r.index == num)
        {
            rec
        } else if let Some(rec) = records
            .iter()
            .find(|r| r.commit.starts_with(q.as_str()) || r.short_id == *q)
        {
            rec
        } else {
            eprintln!("tkr undo: no snapshot matches '{q}' (run `tkr undo --list`)");
            return 1;
        }
    } else {
        // Default `tkr undo` picks the newest agent snapshot (skipping a pre-undo backup only when
        // explicitly targeting another index; #1 lets undo-the-undo toggle naturally).
        &records[0]
    };

    if show_diff {
        let use_color = !no_color && !as_json && !p.bold.is_empty();
        return match diff_snapshot(&repo_root, &chosen.commit, use_color) {
            Ok(diff) => {
                if as_json {
                    println!(
                        "{}",
                        json!({
                            "commit": chosen.commit,
                            "short_id": chosen.short_id,
                            "diff": diff,
                        })
                    );
                } else if diff.is_empty() {
                    println!(
                        "Working tree matches snapshot {} ({}).",
                        chosen.short_id, chosen.when
                    );
                } else {
                    print!("{diff}");
                }
                0
            }
            Err(e) => {
                eprintln!("tkr undo: {e}");
                1
            }
        };
    }

    if let Some(ref file) = single_file {
        let rel = file.to_string_lossy();
        let Some(safe_rel) = is_safe_repo_rel_path(&rel) else {
            eprintln!("tkr undo: invalid repository-relative path '{rel}'");
            return 1;
        };
        if dry_run {
            let exists = file_exists_in_snapshot(&repo_root, &chosen.commit, &safe_rel);
            let live_exists = repo_root.join(&safe_rel).exists();
            let action = if exists {
                "restore"
            } else if live_exists {
                "remove"
            } else {
                "missing"
            };
            if as_json {
                println!(
                    "{}",
                    json!({
                        "commit": chosen.commit,
                        "short_id": chosen.short_id,
                        "file": rel.as_ref(),
                        "action": action
                    })
                );
            } else if exists {
                println!(
                    "Would restore '{rel}' from snapshot {} ({}).",
                    chosen.short_id, chosen.when
                );
            } else if live_exists {
                println!(
                    "Would remove '{rel}' (not present in snapshot {} ({})).",
                    chosen.short_id, chosen.when
                );
            } else {
                eprintln!(
                    "tkr undo: file '{rel}' does not exist in snapshot {}",
                    chosen.short_id
                );
                return 1;
            }
            return 0;
        }
        return match restore_single_file(&repo_root, &chosen.commit, &rel) {
            Ok(()) => {
                println!(
                    "{}Restored{} {rel} from {} ({})",
                    p.green, p.reset, chosen.short_id, chosen.when
                );
                0
            }
            Err(e) => {
                eprintln!("tkr undo: {e}");
                1
            }
        };
    }

    if dry_run {
        return match plan_restore(&repo_root, &chosen.commit) {
            Ok(plan) => {
                if as_json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&plan).unwrap_or_default()
                    );
                } else if plan.modified_or_deleted.is_empty() && plan.added_after.is_empty() {
                    println!(
                        "Already matches snapshot {} ({}).",
                        plan.short_id, chosen.when
                    );
                } else {
                    println!("Would revert to {} ({}):", plan.short_id, chosen.when);
                    for f in &plan.modified_or_deleted {
                        println!("  restore  {f}");
                    }
                    for f in &plan.added_after {
                        println!("  remove   {f}");
                    }
                }
                0
            }
            Err(e) => {
                eprintln!("tkr undo: {e}");
                1
            }
        };
    }

    match restore_snapshot(&repo_root, &chosen.commit) {
        Ok(plan) => {
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&plan).unwrap_or_default()
                );
                return 0;
            }
            if plan.modified_or_deleted.is_empty() && plan.added_after.is_empty() {
                println!(
                    "Working tree already matches snapshot {} ({}).",
                    plan.short_id, chosen.when
                );
                return 0;
            }
            println!(
                "{}Restored{} {} file(s), removed {} new file(s) from snapshot {} ({}).",
                p.green,
                p.reset,
                plan.modified_or_deleted.len(),
                plan.added_after.len(),
                plan.short_id,
                chosen.when
            );
            println!("A safety backup was saved so running `tkr undo` again reverts this undo.");
            0
        }
        Err(e) => {
            eprintln!("tkr undo: {e}");
            1
        }
    }
}

fn print_undo_help() {
    println!(
        "Usage: tkr undo [step|id|latest] [options]\n\n\
         Restore working-tree files from hidden shadow Git snapshots captured before\n\
         agent shell commands (never touches git log, git branch, or git stash).\n\n\
         Options:\n  \
           -l, --list        Show recorded snapshots for this repo\n  \
           --diff            Show line diff between snapshot and working tree\n  \
           --file <path>     Restore only one file from the target snapshot\n  \
           --dry-run         Preview files that would be restored or removed\n  \
           --session <id>    Filter snapshots to one agent session\n  \
           --all             Show all snapshots instead of the latest 20\n  \
           --prune           Delete stored undo refs (combine with --days <N>)\n  \
           --days, -d <N>    Used with --prune to keep recent snapshots\n  \
           --status          Show snapshot count and guard status\n  \
           --check <cmd...>  Test whether the command guard blocks a command\n  \
           --json            Print JSON output\n  \
           --no-color        Disable ANSI colors\n  \
           -h, --help        Print this help\n\n\
         Env controls:\n  \
           TOKRIM_UNDO=0     Disable shadow Git snapshots (auto-prunes >14d daily)\n  \
           TOKRIM_RETRY=0    Disable 4x repeated-command pause\n  \
           TOKRIM_GUARD=1    Enable opt-in irreversible-command blocks\n\n\
         Examples:\n  \
           tkr undo --list\n  \
           tkr undo --diff\n  \
           tkr undo\n  \
           tkr undo 2 --dry-run\n  \
           tkr undo --file src/auth.rs"
    );
}
