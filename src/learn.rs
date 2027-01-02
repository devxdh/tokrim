//! Deterministic cross-agent mistake miner and `AGENTS.md` rule generator (`tkr learn`).
//!
//! Scans local coding-agent sessions across all 10 supported harnesses (read-only,
//! offline, no hooks or model calls) to surface concrete recurring
//! failure -> recovery pairs, repeat-failure command loops, edit-mismatch hotspots,
//! large full-read sinks, host truncations, and secret exposure counts.
//!
//! Every emitted rule is backed by exact occurrence counts and redacted receipts from
//! local history. `--apply` writes a code-fence-aware, version-tagged HTML marker block
//! into `AGENTS.md` (or `--target`) without touching surrounding user rules.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::init;
use crate::sessions::{self, SessionMeta, SessionTimeline, load_session_timelines};
use crate::ui;

mod commands;
mod insights;
mod mine;
mod render;
mod store;

pub use commands::{has_top_level_chain, normalize_command};
pub use insights::{
    classify_error_signature, detect_manifest_findings, format_deduped_rules, render_learn_prompt,
};
pub use mine::{analyze_timelines, audit_context_files};
pub use render::render_learn_svg;
pub use store::{
    EffectivenessReport, LearnBaseline, evaluate_effectiveness, extract_rule_bullets,
    format_baseline_comment, format_pure_rules_markdown, learned_store_dir,
    read_baseline_from_file, read_baseline_json, repo_baseline_path, repo_rules_path,
    repo_store_key, write_baseline_json,
};

use commands::{find_repo_root, normalize_dir_for_match, select_balanced_sessions};
use mine::{category_priority, collect_failed_shell_cmds};
use render::render_terminal;

pub(crate) const LEARN_TAG: &str = "tokrim-learned";
const LEARN_HEADER: &str = "## Learned Guardrails (from local session history)\n";
const DEFAULT_DAYS: u64 = 30;
const DEFAULT_MIN_COUNT: usize = 2;
const DEFAULT_LIMIT: usize = 10;
pub(super) const MAX_SESSIONS_SCAN: usize = 250;
pub(super) const MAX_EMITTED_RULES: usize = 5;
pub(super) const CONTEXT_BLOAT_LINES: usize = 150;
pub(super) const CONTEXT_BLOAT_BYTES: usize = 8_192;

/// Health & drift audit of an existing `AGENTS.md` / `CLAUDE.md` file.
#[derive(Debug, Clone, Serialize)]
pub struct ContextFileAudit {
    pub path: String,
    pub lines: usize,
    pub bytes: usize,
    pub est_tokens_per_turn: u64,
    pub bloated: bool,
    pub ghost_paths: Vec<String>,
}

/// One evidence-backed mistake or wasted-token finding mined from local sessions.
#[derive(Debug, Clone, Serialize)]
pub struct LearnedFinding {
    pub category: String,
    pub title: String,
    pub occurrences: usize,
    pub session_count: usize,
    pub agents: BTreeMap<String, usize>,
    pub est_wasted_tokens: u64,
    pub evidence: String,
    pub rule: String,
    pub example_session: String,
}

/// Full result returned by [`build_learn_report`].
#[derive(Debug, Clone, Default, Serialize)]
pub struct LearnReport {
    pub days: u64,
    pub repo_scope: Option<String>,
    pub sessions_scanned: usize,
    pub sessions_with_findings: usize,
    pub agents_scanned: BTreeMap<String, usize>,
    pub total_errors: usize,
    pub total_truncations: usize,
    pub total_edit_mismatches: usize,
    pub total_est_wasted_tokens: u64,
    pub context_audits: Vec<ContextFileAudit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effectiveness: Option<EffectivenessReport>,
    pub findings: Vec<LearnedFinding>,
    pub agents_md_block: String,
}

/// CLI entrypoint for `tkr learn`.
pub fn run_learn(args: &[String]) -> i32 {
    let mut days = DEFAULT_DAYS;
    let mut agent_filter: Option<String> = None;
    let mut repo_only = false;
    let mut repo_path_arg: Option<PathBuf> = None;
    let mut min_count = DEFAULT_MIN_COUNT;
    let mut limit = DEFAULT_LIMIT;
    let mut apply = false;
    let mut dry_run = false;
    let mut all_rules = false;
    let mut copy_clip = false;
    let mut emit_prompt = false;
    let mut target_path: Option<PathBuf> = None;
    let mut emit_svg = false;
    let mut out_path: Option<PathBuf> = None;
    let mut as_json = false;
    let mut no_color = false;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                print_learn_help();
                return 0;
            }
            "--days" | "-d" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr learn: missing value for --days");
                    return 2;
                };
                match v.parse::<u64>() {
                    Ok(n) if n >= 1 => days = n,
                    _ => {
                        eprintln!("tkr learn: invalid --days '{v}'");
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
                        eprintln!("tkr learn: invalid --days '{v}'");
                        return 2;
                    }
                }
            }
            "--agent" | "-a" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr learn: missing value for --agent");
                    return 2;
                };
                agent_filter = Some(sessions::normalize_agent_name(v));
                i += 1;
            }
            s if s.starts_with("--agent=") => {
                agent_filter = Some(sessions::normalize_agent_name(&s["--agent=".len()..]));
            }
            "--repo" => repo_only = true,
            "--all" => repo_only = false,
            "--min-count" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr learn: missing value for --min-count");
                    return 2;
                };
                match v.parse::<usize>() {
                    Ok(n) if n >= 1 => min_count = n,
                    _ => {
                        eprintln!("tkr learn: invalid --min-count '{v}'");
                        return 2;
                    }
                }
                i += 1;
            }
            s if s.starts_with("--min-count=") => {
                let v = &s["--min-count=".len()..];
                match v.parse::<usize>() {
                    Ok(n) if n >= 1 => min_count = n,
                    _ => {
                        eprintln!("tkr learn: invalid --min-count '{v}'");
                        return 2;
                    }
                }
            }
            "--limit" | "-n" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr learn: missing value for --limit");
                    return 2;
                };
                match v.parse::<usize>() {
                    Ok(n) if n >= 1 => limit = n.min(50),
                    _ => {
                        eprintln!("tkr learn: invalid --limit '{v}'");
                        return 2;
                    }
                }
                i += 1;
            }
            s if s.starts_with("--limit=") => {
                let v = &s["--limit=".len()..];
                match v.parse::<usize>() {
                    Ok(n) if n >= 1 => limit = n.min(50),
                    _ => {
                        eprintln!("tkr learn: invalid --limit '{v}'");
                        return 2;
                    }
                }
            }
            "--apply" => apply = true,
            "--dry-run" => dry_run = true,
            "--all-rules" => all_rules = true,
            "--copy" | "-c" => copy_clip = true,
            "--prompt" | "-p" => emit_prompt = true,
            "--target" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr learn: missing value for --target");
                    return 2;
                };
                target_path = Some(PathBuf::from(v));
                i += 1;
            }
            s if s.starts_with("--target=") => {
                target_path = Some(PathBuf::from(&s["--target=".len()..]));
            }
            "--svg" => emit_svg = true,
            "--out" | "-o" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr learn: missing value for --out");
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
                    "--days",
                    "--agent",
                    "--repo",
                    "--all",
                    "--min-count",
                    "--limit",
                    "--apply",
                    "--dry-run",
                    "--all-rules",
                    "--copy",
                    "--prompt",
                    "--target",
                    "--svg",
                    "--out",
                    "--json",
                    "--no-color",
                    "--help",
                ];
                if let Some(sug) = ui::did_you_mean(other, &flags) {
                    eprintln!("tkr learn: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr learn: unknown option '{other}'");
                }
                return 2;
            }
            pos => {
                if repo_path_arg.is_some() {
                    eprintln!("tkr learn: unexpected extra argument '{pos}'");
                    return 2;
                }
                repo_path_arg = Some(PathBuf::from(pos));
                repo_only = true;
            }
        }
        i += 1;
    }

    let Some(home) = init::home_dir() else {
        eprintln!("tkr learn: unable to resolve HOME directory");
        return 1;
    };

    let repo_root = if let Some(ref p) = repo_path_arg {
        let abs = if p.is_absolute() {
            p.clone()
        } else {
            match std::env::current_dir() {
                Ok(cwd) => cwd.join(p),
                Err(_) => p.clone(),
            }
        };
        let resolved = std::fs::canonicalize(&abs).unwrap_or(abs);
        if !resolved.is_dir() {
            eprintln!("tkr learn: directory not found '{}'", p.display());
            return 2;
        }
        Some(find_repo_root(&resolved))
    } else if repo_only {
        std::env::current_dir().ok().map(|cwd| find_repo_root(&cwd))
    } else {
        None
    };

    let mut report = build_learn_report(
        &home,
        days,
        agent_filter.as_deref(),
        repo_root.as_deref(),
        min_count,
        limit,
    );
    if all_rules {
        report.agents_md_block = format_deduped_rules(&report.findings, true, 12);
    }

    if emit_prompt {
        let prompt = render_learn_prompt(&report);
        if copy_clip {
            match sessions::copy_to_clipboard(&prompt) {
                Ok(tool) => eprintln!("Copied prompt ({} bytes) via {tool}", prompt.len()),
                Err(e) => {
                    eprintln!("tkr learn: clipboard copy failed ({e})");
                    return 1;
                }
            }
        }
        print!("{prompt}");
        return 0;
    }

    if emit_svg {
        let svg = render_learn_svg(&report);
        let dest = out_path.unwrap_or_else(|| PathBuf::from("tkr-learn.svg"));
        if let Err(e) = init::rules::write_file_atomic(&dest, svg.as_bytes()) {
            eprintln!("tkr learn: failed to write '{}': {e}", dest.display());
            return 1;
        }
        println!("Saved learn card: {}", dest.display());
        return 0;
    }

    if as_json {
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
        return 0;
    }

    let p = ui::Palette::for_stdout(no_color);
    render_terminal(&report, &p);

    if copy_clip {
        if report.agents_md_block.trim().is_empty() {
            eprintln!("tkr learn: no concrete rules to copy");
        } else {
            match sessions::copy_to_clipboard(&report.agents_md_block) {
                Ok(tool) => println!(
                    "\n{}Copied{} lean AGENTS.md block ({} bytes) via {tool}",
                    p.green,
                    p.reset,
                    report.agents_md_block.len()
                ),
                Err(e) => {
                    eprintln!("tkr learn: clipboard copy failed ({e})");
                    return 1;
                }
            }
        }
    }

    if apply || dry_run {
        if report.agents_md_block.trim().is_empty() {
            println!(
                "\n{}No recurring rules met --min-count {min_count}; nothing written.{}",
                p.dim, p.reset
            );
            return 0;
        }
        let baseline = LearnBaseline {
            applied_unix_s: sessions::now_unix_s(),
            errors: report.total_errors,
            edit_mismatches: report.total_edit_mismatches,
            applied_rules: extract_rule_bullets(&report.agents_md_block),
        };
        if let Some(ref dest) = target_path {
            match init::rules::apply_tagged_section_to_file(
                dest,
                LEARN_TAG,
                LEARN_HEADER,
                &report.agents_md_block,
                LEARN_HEADER.trim(),
                false,
                dry_run,
            ) {
                Ok(outcome) => {
                    let verb = match outcome {
                        init::rules::InitOutcome::Created(_) => "Created",
                        init::rules::InitOutcome::Appended(_) => "Appended learned rules to",
                        init::rules::InitOutcome::Updated(_) => "Updated learned rules in",
                        init::rules::InitOutcome::AlreadyPresent(_) => "Already up to date:",
                        init::rules::InitOutcome::WouldModify(_) => "Would update",
                        init::rules::InitOutcome::Removed(_) => "Removed from",
                    };
                    if !dry_run && let Some(store_dir) = learned_store_dir() {
                        let root = repo_root
                            .clone()
                            .or_else(|| dest.parent().map(find_repo_root))
                            .or_else(|| std::env::current_dir().ok().map(|c| find_repo_root(&c)))
                            .unwrap_or_else(|| dest.clone());
                        let _ =
                            write_baseline_json(&repo_baseline_path(&store_dir, &root), &baseline);
                    }
                    println!("\n{}{verb}{} {}", p.green, p.reset, dest.display());
                }
                Err(e) => {
                    eprintln!("tkr learn: failed to update '{}': {e}", dest.display());
                    return 1;
                }
            }
        } else {
            // Default: store pure Markdown rules outside every repo so git status stays clean.
            // Use `global.md` when scanning `--all` repos so cross-repo rules don't stamp cwd.
            let Some(store_dir) = learned_store_dir() else {
                eprintln!("tkr learn: unable to resolve config directory");
                return 1;
            };
            let (rules_file, baseline_file) = if let Some(ref r) = repo_root {
                (
                    repo_rules_path(&store_dir, r),
                    repo_baseline_path(&store_dir, r),
                )
            } else {
                (
                    store_dir.join("global.md"),
                    store_dir.join("global.baseline.json"),
                )
            };
            let pure_md = format_pure_rules_markdown(&report.agents_md_block);
            if dry_run {
                println!(
                    "\n{}Would write{} {} (repo files untouched)",
                    p.green,
                    p.reset,
                    rules_file.display()
                );
            } else {
                let already =
                    std::fs::read_to_string(&rules_file).is_ok_and(|existing| existing == pure_md);
                if already {
                    println!(
                        "\n{}Already up to date:{} {} (repo files untouched)",
                        p.green,
                        p.reset,
                        rules_file.display()
                    );
                } else {
                    if let Err(e) = init::rules::write_file_atomic(&rules_file, pure_md.as_bytes())
                    {
                        eprintln!("tkr learn: failed to write '{}': {e}", rules_file.display());
                        return 1;
                    }
                    let _ = write_baseline_json(&baseline_file, &baseline);
                    println!(
                        "\n{}Saved{} {} (repo files untouched)",
                        p.green,
                        p.reset,
                        rules_file.display()
                    );
                }
            }
        }
    } else if !report.findings.is_empty() {
        let first_id = report
            .findings
            .first()
            .map(|f| f.example_session.as_str())
            .unwrap_or("");
        println!("\n{}Next steps:{}", p.bold, p.reset);
        println!(
            "  Save rules outside the repo: {}tkr learn . --apply{} (or --target AGENTS.md)",
            p.cyan, p.reset
        );
        if !first_id.is_empty() {
            println!(
                "  Inspect the worst session:   {}tkr autopsy {first_id} --html{}",
                p.cyan, p.reset
            );
        } else {
            println!(
                "  Inspect the worst session:   {}tkr autopsy --worst --html{}",
                p.cyan, p.reset
            );
        }
        println!(
            "  Share a dark-mode card:      {}tkr learn --svg{}",
            p.cyan, p.reset
        );
    }

    0
}

fn print_learn_help() {
    println!(
        "Usage: tkr learn [path] [options]\n\n\
         Scan local coding-agent session logs (read-only, offline) for recurring\n\
         mistakes, failed-to-recovered command swaps, loops, edit spirals, and wasted tokens.\n\
         Pass `.` (or a path) to scope to one repository.\n\n\
         Options:\n  \
           --days, -d <N>    Look back N days (default: {DEFAULT_DAYS})\n  \
           --agent, -a <nm>  Filter to one harness (agy, claude, codex, opencode, ...)\n  \
           --repo            Scope to sessions from the current git repository (same as `.`)\n  \
           --all             Scan sessions across all repositories (default)\n  \
           --min-count <N>   Minimum occurrences to report a pattern (default: {DEFAULT_MIN_COUNT})\n  \
           --limit, -n <N>   Maximum findings to show (default: {DEFAULT_LIMIT})\n  \
           --apply           Save rules to ~/.config/tokrim/learned/<repo>.md (or --target)\n  \
           --dry-run         Preview --apply without modifying files\n  \
           --all-rules       Include generic failure-loop rules in output block\n  \
           --copy, -c        Copy the rule block (or --prompt) to clipboard\n  \
           --prompt, -p      Print a redacted prompt of receipts to paste into your agent\n  \
           --target <path>   Explicit file to update with tagged rules (e.g. AGENTS.md)\n  \
           --svg             Write a shareable dark-mode SVG card\n  \
           --out, -o <path>  Output path for --svg (default: tkr-learn.svg)\n  \
           --json            Emit machine-readable JSON\n  \
           --no-color        Disable ANSI colors\n  \
           -h, --help        Print this help\n\n\
         Examples:\n  \
           tkr learn\n  \
           tkr learn . --apply\n  \
           tkr learn . -p -c\n  \
           tkr learn --svg --out receipts.svg"
    );
}

/// Computes a [`LearnReport`] purely from local session stores under `home`.
pub fn build_learn_report(
    home: &Path,
    days: u64,
    agent_filter: Option<&str>,
    repo_root: Option<&Path>,
    min_count: usize,
    limit: usize,
) -> LearnReport {
    let now_s = sessions::now_unix_s();
    let window_s = days.min(365_000).saturating_mul(86_400) as i64;
    let cutoff_s = now_s.saturating_sub(window_s);

    let repo_str = repo_root.map(|p| normalize_dir_for_match(&p.to_string_lossy()));
    let all_metas: Vec<SessionMeta> = sessions::discover_all_sessions(home, agent_filter)
        .into_iter()
        .filter(|m| m.updated_unix_s == 0 || m.updated_unix_s >= cutoff_s)
        .filter(|m| {
            if let Some(ref target) = repo_str {
                let d = normalize_dir_for_match(&m.directory);
                !d.is_empty() && (d == *target || d.starts_with(&format!("{target}/")))
            } else {
                true
            }
        })
        .collect();

    // Balance scan budget across active harnesses so high-volume logs (e.g. agy)
    // don't crowd out other agents (e.g. opencode, claude, codex).
    let metas = select_balanced_sessions(all_metas, MAX_SESSIONS_SCAN);

    let mut agents_scanned: BTreeMap<String, usize> = BTreeMap::new();
    for m in &metas {
        *agents_scanned.entry(m.agent.clone()).or_insert(0) += 1;
    }
    let timelines: Vec<SessionTimeline> = load_session_timelines(&metas);

    let mut report = analyze_timelines(
        &timelines,
        days,
        repo_root.map(|p| p.to_string_lossy().into_owned()),
        min_count,
        limit,
    );
    report.agents_scanned = agents_scanned;
    let effective_root = repo_root
        .map(Path::to_path_buf)
        .or_else(|| std::env::current_dir().ok().map(|cwd| find_repo_root(&cwd)));
    if let Some(ref root) = effective_root {
        report.context_audits = audit_context_files(root);
        let failed_cmds = collect_failed_shell_cmds(&timelines);
        let manifest_hits = detect_manifest_findings(root, &failed_cmds);
        if !manifest_hits.is_empty() {
            report.findings.extend(manifest_hits);
            report.findings.sort_by(|a, b| {
                let pa = category_priority(&a.category);
                let pb = category_priority(&b.category);
                pa.cmp(&pb)
                    .then_with(|| b.est_wasted_tokens.cmp(&a.est_wasted_tokens))
                    .then_with(|| b.occurrences.cmp(&a.occurrences))
                    .then_with(|| a.title.cmp(&b.title))
            });
            report.findings.truncate(limit);
            report.total_est_wasted_tokens =
                report.findings.iter().map(|f| f.est_wasted_tokens).sum();
            report.agents_md_block =
                format_deduped_rules(&report.findings, false, MAX_EMITTED_RULES);
        }
        // Prefer baseline JSON in tkr's own store; fall back to legacy embedded tags.
        let baseline = if repo_root.is_some() {
            learned_store_dir()
                .and_then(|dir| read_baseline_json(&repo_baseline_path(&dir, root)))
                .or_else(|| read_baseline_from_file(&root.join("AGENTS.md")))
                .or_else(|| read_baseline_from_file(&root.join("CLAUDE.md")))
        } else {
            learned_store_dir()
                .and_then(|dir| read_baseline_json(&dir.join("global.baseline.json")))
        };
        if let Some(b) = baseline {
            report.effectiveness = Some(evaluate_effectiveness(
                &b,
                report.total_errors,
                report.total_edit_mismatches,
                &report.findings,
                now_s,
            ));
        }
    }
    report
}
