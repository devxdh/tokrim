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

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::init;
use crate::sessions::{
    self, EventKind, SessionMeta, SessionTimeline, ToolCategory, load_session_timelines,
};
use crate::transformer::redact;
use crate::ui;

mod insights;

pub use insights::{
    EffectivenessReport, LearnBaseline, classify_error_signature, detect_manifest_findings,
    evaluate_effectiveness, extract_rule_bullets, format_baseline_comment, format_deduped_rules,
    format_pure_rules_markdown, learned_store_dir, read_baseline_from_file, read_baseline_json,
    render_learn_prompt, repo_baseline_path, repo_rules_path, repo_store_key, write_baseline_json,
};

pub(crate) const LEARN_TAG: &str = "tokrim-learned";
const LEARN_HEADER: &str = "## Learned Guardrails (from local session history)\n";
const DEFAULT_DAYS: u64 = 30;
const DEFAULT_MIN_COUNT: usize = 2;
const DEFAULT_LIMIT: usize = 10;
const MAX_SESSIONS_SCAN: usize = 250;
const MAX_EMITTED_RULES: usize = 5;
const CONTEXT_BLOAT_LINES: usize = 150;
const CONTEXT_BLOAT_BYTES: usize = 8_192;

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

fn collect_failed_shell_cmds(
    timelines: &[SessionTimeline],
) -> Vec<(String, String, String, String)> {
    let mut out = Vec::new();
    for tl in timelines {
        let sid = sessions::short_display_id(&tl.meta.id);
        for ev in &tl.events {
            if let EventKind::Tool(t) = &ev.kind
                && t.category == ToolCategory::Shell
                && t.is_error
                && let Some(raw_cmd) = t.command.as_deref()
                && !has_top_level_chain(raw_cmd)
            {
                let norm = normalize_command(raw_cmd);
                if !norm.is_empty() && !is_trivial_shell(&norm) {
                    let err = redact_excerpt(t.error_excerpt.as_deref().unwrap_or(""));
                    out.push((tl.meta.agent.clone(), sid.clone(), norm, err));
                }
            }
        }
    }
    out
}

/// Runs deterministic mistake mining on already-loaded [`SessionTimeline`] slices.
pub fn analyze_timelines(
    timelines: &[SessionTimeline],
    days: u64,
    repo_scope: Option<String>,
    min_count: usize,
    limit: usize,
) -> LearnReport {
    let mut agents_scanned: BTreeMap<String, usize> = BTreeMap::new();
    let mut sessions_with_findings: BTreeSet<String> = BTreeSet::new();
    let mut total_errors = 0usize;
    let mut total_truncations = 0usize;

    // 1. Fail -> Recover command substitutions
    let mut subs: HashMap<(String, String), PatternAcc> = HashMap::new();
    // 2. Repeat-failure command loops
    let mut loops: HashMap<String, PatternAcc> = HashMap::new();
    // 3. Edit mismatch hotspots (by short file path)
    let mut edits: HashMap<String, EditAcc> = HashMap::new();
    // 4. Full-file read sinks (by short file path)
    let mut reads: HashMap<String, PatternAcc> = HashMap::new();
    // 5. Truncation cliffs (by normalized command)
    let mut truncs: HashMap<String, PatternAcc> = HashMap::new();
    // 6. Secret exposure hits
    let mut secret_acc = PatternAcc::default();
    // 7. Error-signature clusters
    let mut err_sigs: HashMap<String, (String, String, PatternAcc)> = HashMap::new();
    let mut total_edit_mismatches = 0usize;

    for tl in timelines {
        let short_id = sessions::short_display_id(&tl.meta.id);
        let agent = &tl.meta.agent;
        *agents_scanned.entry(agent.clone()).or_insert(0) += 1;

        let mut shell_history: Vec<(usize, String, bool, bool, usize, String)> = Vec::new();
        let mut prev_edit_fail_file: Option<String> = None;

        for (ev_i, ev) in tl.events.iter().enumerate() {
            let EventKind::Tool(t) = &ev.kind else {
                continue;
            };
            if t.is_error {
                total_errors += 1;
            }
            if t.truncated {
                total_truncations += 1;
            }
            if t.secret_redacted {
                secret_acc.record(
                    agent,
                    &short_id,
                    (t.output_bytes / 4) as u64,
                    "redacted secret marker in tool output",
                );
                sessions_with_findings.insert(tl.meta.id.clone());
            }

            if t.category == ToolCategory::FileRead {
                if let Some(prev_f) = prev_edit_fail_file.take() {
                    edits.entry(prev_f).or_default().followed_by_read += 1;
                }
                if (t.output_bytes >= 12_288 || t.line_span.is_some_and(|n| n >= 300))
                    && let Some(ref fp) = t.target
                    && !fp.ends_with(".raw")
                {
                    let key = compact_file_label(fp, &tl.meta.directory);
                    let est = if t.output_bytes > 0 {
                        (t.output_bytes / 4) as u64
                    } else {
                        t.line_span.unwrap_or(300) as u64 * 10
                    };
                    let detail = if let Some(lines) = t.line_span {
                        format!("{lines} lines read in full")
                    } else {
                        format!("{:.1} KB read in full", t.output_bytes as f64 / 1024.0)
                    };
                    reads
                        .entry(key)
                        .or_default()
                        .record(agent, &short_id, est, &detail);
                    sessions_with_findings.insert(tl.meta.id.clone());
                }
                continue;
            }

            if t.category == ToolCategory::FileEdit {
                let err_low = t
                    .error_excerpt
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if t.is_error
                    && (err_low.contains("target content not found")
                        || err_low.contains("old_string not found")
                        || err_low.contains("no edits were applied")
                        || err_low.contains("search block not found"))
                    && let Some(ref fp) = t.target
                {
                    let key = compact_file_label(fp, &tl.meta.directory);
                    let est = 1_500u64 + (t.output_bytes / 4) as u64;
                    let ex = redact_excerpt(t.error_excerpt.as_deref().unwrap_or("edit mismatch"));
                    total_edit_mismatches += 1;
                    edits
                        .entry(key.clone())
                        .or_default()
                        .acc
                        .record(agent, &short_id, est, &ex);
                    prev_edit_fail_file = Some(key);
                    sessions_with_findings.insert(tl.meta.id.clone());
                } else {
                    prev_edit_fail_file = None;
                }
                continue;
            }

            prev_edit_fail_file = None;

            if t.category == ToolCategory::Shell
                && let Some(raw_cmd) = t.command.as_deref()
            {
                let norm = normalize_command(raw_cmd);
                if norm.is_empty() || is_trivial_shell(&norm) {
                    continue;
                }
                if t.truncated {
                    let est = (t.output_bytes / 4).max(2_500) as u64;
                    truncs.entry(norm.clone()).or_default().record(
                        agent,
                        &short_id,
                        est,
                        "output hit host truncation cliff",
                    );
                    sessions_with_findings.insert(tl.meta.id.clone());
                }
                let is_chained = has_top_level_chain(raw_cmd);
                let excerpt = redact_excerpt(
                    t.error_excerpt
                        .as_deref()
                        .unwrap_or("command returned non-zero exit"),
                );
                shell_history.push((
                    ev_i,
                    norm.clone(),
                    is_chained,
                    t.is_error,
                    t.output_bytes,
                    excerpt.clone(),
                ));

                // Skip chained pipelines from single-verb loop attribution so a later stage
                // failure (e.g. `cargo fmt && cargo clippy`) isn't blamed on `cargo fmt`.
                if t.is_error && !is_chained {
                    if let Some((sig_key, sig_title, sig_rule)) =
                        classify_error_signature(&norm, &excerpt)
                    {
                        let est = 1_200u64 + (t.output_bytes / 4) as u64;
                        let entry = err_sigs
                            .entry(sig_key)
                            .or_insert_with(|| (sig_title, sig_rule, PatternAcc::default()));
                        entry.2.record(agent, &short_id, est, &excerpt);
                    }
                    let est = 1_200u64 + (t.output_bytes / 4) as u64;
                    loops.entry(norm).or_default().record(
                        agent,
                        &short_id,
                        est,
                        t.error_excerpt.as_deref().unwrap_or("failed command"),
                    );
                    sessions_with_findings.insert(tl.meta.id.clone());
                }
            }
        }

        // Pair failing shell commands with a genuine succeeding replacement within 5 shell calls.
        let mut matched_fail_indices: BTreeSet<usize> = BTreeSet::new();
        for i in 0..shell_history.len() {
            let (_, ref fail_cmd, fail_chained, fail_err, fail_bytes, ref fail_ex) =
                shell_history[i];
            if !fail_err || fail_chained || matched_fail_indices.contains(&i) {
                continue;
            }
            let fail_low = fail_ex.to_ascii_lowercase();
            let syntax_or_missing = fail_low.contains("command not found")
                || fail_low.contains("no such file or directory")
                || fail_low.contains("unknown flag")
                || fail_low.contains("unrecognized")
                || fail_low.contains("unexpected argument")
                || fail_low.contains("missing script")
                || fail_low.contains("unknown option");
            for &(_, ref ok_cmd, ok_chained, ok_err, _, _) in
                shell_history.iter().skip(i + 1).take(5)
            {
                if ok_err || ok_chained || ok_cmd == fail_cmd {
                    continue;
                }
                if is_real_command_swap(fail_cmd, ok_cmd, syntax_or_missing) {
                    let key = (fail_cmd.clone(), ok_cmd.clone());
                    let est = 1_500u64 + (fail_bytes / 4) as u64;
                    subs.entry(key)
                        .or_default()
                        .record(agent, &short_id, est, fail_ex);
                    matched_fail_indices.insert(i);
                    sessions_with_findings.insert(tl.meta.id.clone());
                    break;
                }
            }
        }
    }

    let mut findings: Vec<LearnedFinding> = Vec::new();
    let mut covered_fail_cmds: BTreeSet<String> = BTreeSet::new();

    for ((fail_cmd, ok_cmd), acc) in subs {
        if acc.count < min_count {
            continue;
        }
        covered_fail_cmds.insert(fail_cmd.clone());
        let rule = format!("Prefer `{ok_cmd}` instead of `{fail_cmd}`.");
        findings.push(LearnedFinding {
            category: "swap".to_string(),
            title: format!("`{fail_cmd}` failed -> recovered with `{ok_cmd}`"),
            occurrences: acc.count,
            session_count: acc.sessions.len(),
            agents: acc.agents,
            est_wasted_tokens: acc.est_tokens,
            evidence: format!(
                "{}x across {} session(s): {}",
                acc.count,
                acc.sessions.len(),
                redact_excerpt(&acc.sample)
            ),
            rule,
            example_session: acc.example_session,
        });
    }

    for (cmd, acc) in loops {
        if acc.count < min_count || covered_fail_cmds.contains(&cmd) {
            continue;
        }
        findings.push(LearnedFinding {
            category: "loop".to_string(),
            title: format!("Repeated failure: `{cmd}`"),
            occurrences: acc.count,
            session_count: acc.sessions.len(),
            agents: acc.agents,
            est_wasted_tokens: acc.est_tokens,
            evidence: format!(
                "{}x failed across {} session(s): {}",
                acc.count,
                acc.sessions.len(),
                redact_excerpt(&acc.sample)
            ),
            rule: format!(
                "Before running `{cmd}`, check its prerequisite/flags or run a narrow check first."
            ),
            example_session: acc.example_session,
        });
    }

    for (file, edit_acc) in edits {
        if edit_acc.acc.count < min_count {
            continue;
        }
        findings.push(LearnedFinding {
            category: "edit-loop".to_string(),
            title: format!("Edit mismatch hotspot: `{file}`"),
            occurrences: edit_acc.acc.count,
            session_count: edit_acc.acc.sessions.len(),
            agents: edit_acc.acc.agents,
            est_wasted_tokens: edit_acc.acc.est_tokens,
            evidence: format!(
                "{}x target-not-found ({}x triggered re-read) across {} session(s)",
                edit_acc.acc.count,
                edit_acc.followed_by_read,
                edit_acc.acc.sessions.len()
            ),
            rule: format!(
                "Read exact surrounding lines in `{file}` before editing it; avoid stale line guesses."
            ),
            example_session: edit_acc.acc.example_session,
        });
    }

    for (file, acc) in reads {
        if acc.count < min_count.max(2) {
            continue;
        }
        findings.push(LearnedFinding {
            category: "full-read".to_string(),
            title: format!("Repeated full read: `{file}`"),
            occurrences: acc.count,
            session_count: acc.sessions.len(),
            agents: acc.agents,
            est_wasted_tokens: acc.est_tokens,
            evidence: format!(
                "{}x across {} session(s): {}",
                acc.count,
                acc.sessions.len(),
                acc.sample
            ),
            rule: format!("Use `rg -n` or `tkr outline {file}` before reading ranges of `{file}`."),
            example_session: acc.example_session,
        });
    }

    for (cmd, acc) in truncs {
        if acc.count < min_count {
            continue;
        }
        findings.push(LearnedFinding {
            category: "truncation".to_string(),
            title: format!("Truncation cliff: `{cmd}`"),
            occurrences: acc.count,
            session_count: acc.sessions.len(),
            agents: acc.agents,
            est_wasted_tokens: acc.est_tokens,
            evidence: format!(
                "{}x truncated by host across {} session(s)",
                acc.count,
                acc.sessions.len()
            ),
            rule: format!(
                "Filter or bound `{cmd}` output (or route through `tkr`) so host truncation never cuts errors."
            ),
            example_session: acc.example_session,
        });
    }

    for (_key, (title, rule, acc)) in err_sigs {
        if acc.count < min_count {
            continue;
        }
        findings.push(LearnedFinding {
            category: "error-sig".to_string(),
            title,
            occurrences: acc.count,
            session_count: acc.sessions.len(),
            agents: acc.agents,
            est_wasted_tokens: acc.est_tokens,
            evidence: format!(
                "{}x across {} session(s): {}",
                acc.count,
                acc.sessions.len(),
                redact_excerpt(&acc.sample)
            ),
            rule,
            example_session: acc.example_session,
        });
    }

    if secret_acc.count > 0 {
        findings.push(LearnedFinding {
            category: "secret".to_string(),
            title: "Secret markers seen in session tool outputs".to_string(),
            occurrences: secret_acc.count,
            session_count: secret_acc.sessions.len(),
            agents: secret_acc.agents,
            est_wasted_tokens: 0,
            evidence: format!(
                "{}x redacted marker(s) across {} session(s) (values never printed)",
                secret_acc.count,
                secret_acc.sessions.len()
            ),
            rule: "Never print `.env`, API tokens, or credentials into stdout; redact with `tkr redact`.".to_string(),
            example_session: secret_acc.example_session,
        });
    }

    // Prioritize command swaps & loops, then impact (estimated wasted tokens + count).
    findings.sort_by(|a, b| {
        let pa = category_priority(&a.category);
        let pb = category_priority(&b.category);
        pa.cmp(&pb)
            .then_with(|| b.est_wasted_tokens.cmp(&a.est_wasted_tokens))
            .then_with(|| b.occurrences.cmp(&a.occurrences))
            .then_with(|| a.title.cmp(&b.title))
    });
    findings.truncate(limit);

    let total_est_wasted_tokens: u64 = findings.iter().map(|f| f.est_wasted_tokens).sum();
    let agents_md_block = format_deduped_rules(&findings, false, MAX_EMITTED_RULES);

    LearnReport {
        days,
        repo_scope,
        sessions_scanned: timelines.len(),
        sessions_with_findings: sessions_with_findings.len(),
        agents_scanned,
        total_errors,
        total_truncations,
        total_edit_mismatches,
        total_est_wasted_tokens,
        context_audits: Vec::new(),
        effectiveness: None,
        findings,
        agents_md_block,
    }
}

fn category_priority(cat: &str) -> u8 {
    match cat {
        "manifest" => 0,
        "swap" => 1,
        "error-sig" => 2,
        "loop" => 3,
        "edit-loop" => 4,
        "truncation" => 5,
        "secret" => 6,
        "full-read" => 7,
        _ => 8,
    }
}

/// Audits existing `AGENTS.md` / `CLAUDE.md` files in `repo_root` for bloat and ghost paths.
pub fn audit_context_files(repo_root: &Path) -> Vec<ContextFileAudit> {
    let mut audits = Vec::new();
    for name in ["AGENTS.md", "CLAUDE.md"] {
        let p = repo_root.join(name);
        let Ok(content) = std::fs::read_to_string(&p) else {
            continue;
        };
        let bytes = content.len();
        let lines = content.lines().count();
        let bloated = lines > CONTEXT_BLOAT_LINES || bytes > CONTEXT_BLOAT_BYTES;
        let ghost_paths = find_ghost_paths(&content, repo_root);
        audits.push(ContextFileAudit {
            path: name.to_string(),
            lines,
            bytes,
            est_tokens_per_turn: (bytes as u64) / 4,
            bloated,
            ghost_paths,
        });
    }
    audits
}

fn find_ghost_paths(content: &str, repo_root: &Path) -> Vec<String> {
    let mut ghosts: BTreeSet<String> = BTreeSet::new();
    let mut in_fence = false;
    for line in content.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let mut rest = line;
        while let Some((_, after_open)) = rest.split_once('`') {
            let Some((tok, after_close)) = after_open.split_once('`') else {
                break;
            };
            rest = after_close;
            let cand = tok
                .trim()
                .split('#')
                .next()
                .unwrap_or("")
                .split(':')
                .next()
                .unwrap_or("")
                .trim();
            if is_checkable_repo_path(cand) && !repo_root.join(cand).exists() {
                ghosts.insert(cand.to_string());
            }
        }
    }
    ghosts.into_iter().take(8).collect()
}

fn is_checkable_repo_path(tok: &str) -> bool {
    if tok.is_empty()
        || tok.len() > 80
        || tok.contains(' ')
        || tok.contains('*')
        || tok.contains('<')
        || tok.contains('>')
        || tok.contains('{')
        || tok.contains('}')
        || tok.contains("://")
        || tok.starts_with('/')
        || tok.starts_with('~')
        || tok.starts_with('-')
        || tok.starts_with('.')
        || tok.ends_with('/')
        || !tok.contains('/')
    {
        return false;
    }
    const EXTS: &[&str] = &[
        ".rs", ".ts", ".tsx", ".js", ".jsx", ".py", ".go", ".md", ".toml", ".json", ".yml",
        ".yaml", ".sh", ".ps1",
    ];
    EXTS.iter().any(|ext| tok.ends_with(ext))
}

fn render_terminal(report: &LearnReport, p: &ui::Palette) {
    let scope = report
        .repo_scope
        .as_deref()
        .map(|s| format!(" · repo {}", short_path_tail(s)))
        .unwrap_or_default();
    let agent_summary = if report.agents_scanned.is_empty() {
        "none".to_string()
    } else {
        report
            .agents_scanned
            .iter()
            .map(|(a, c)| format!("{a}:{c}"))
            .collect::<Vec<_>>()
            .join(" · ")
    };

    println!(
        "{}tkr learn{} (last {}d · {} sessions scanned{scope} · local only)\n",
        p.bold, p.reset, report.days, report.sessions_scanned
    );
    println!("  Harnesses:       {agent_summary}");
    println!(
        "  Tool errors:     {}  ·  Host truncations: {}  ·  Est. avoidable: ~{} tok",
        report.total_errors,
        report.total_truncations,
        format_k(report.total_est_wasted_tokens)
    );

    if !report.context_audits.is_empty() {
        println!("\n{}Context File Health:{}", p.bold, p.reset);
        for a in &report.context_audits {
            let status = if !a.ghost_paths.is_empty() {
                format!("{}[{} dead path(s)]{}", p.red, a.ghost_paths.len(), p.reset)
            } else if a.bloated {
                format!("{}[bloated]{}", p.yellow, p.reset)
            } else {
                format!("{}[lean]{}", p.green, p.reset)
            };
            println!(
                "  {status} {}: {} lines (~{} tok/turn)",
                a.path,
                a.lines,
                format_k(a.est_tokens_per_turn)
            );
            if a.bloated {
                println!(
                    "     {}Tip: keep root instructions under {CONTEXT_BLOAT_LINES} lines; long files dilute attention and burn tokens every turn.{}",
                    p.dim, p.reset
                );
            }
            if !a.ghost_paths.is_empty() {
                println!(
                    "     {}Dead paths: {} (not found on disk){}",
                    p.dim,
                    a.ghost_paths.join(", "),
                    p.reset
                );
            }
        }
    }

    if let Some(ref eff) = report.effectiveness {
        println!(
            "\n{}Rule Effectiveness (since {}):{}",
            p.bold, eff.since_human, p.reset
        );
        println!(
            "  Errors: {} -> {}  ·  Edit mismatches: {} -> {}",
            eff.prev_errors, eff.curr_errors, eff.prev_edits, eff.curr_edits
        );
        if !eff.stale_rules.is_empty() {
            println!(
                "  {}Stale rules (no recent hits, consider pruning):{}",
                p.yellow, p.reset
            );
            for r in eff.stale_rules.iter().take(5) {
                println!("    - {r}");
            }
        }
    }

    if report.findings.is_empty() {
        println!(
            "\n{}No recurring mistake patterns met the threshold. Try `--days 90` or `--min-count 1`.{}",
            p.dim, p.reset
        );
        return;
    }

    let actionable: Vec<&LearnedFinding> = report
        .findings
        .iter()
        .filter(|f| f.category != "loop")
        .collect();
    let loops_only: Vec<&LearnedFinding> = report
        .findings
        .iter()
        .filter(|f| f.category == "loop")
        .collect();

    if !actionable.is_empty() {
        println!("\n{}Actionable Fixes:{}", p.bold, p.reset);
        for (idx, f) in actionable.iter().enumerate() {
            print_finding(idx + 1, f, p);
        }
    }
    if !loops_only.is_empty() {
        println!(
            "\n{}Failure Diagnostics{} {}(kept out of AGENTS.md unless --all-rules):{}",
            p.bold, p.reset, p.dim, p.reset
        );
        for (idx, f) in loops_only.iter().enumerate() {
            print_finding(idx + 1, f, p);
        }
    }

    if !report.agents_md_block.trim().is_empty() {
        println!(
            "\n{}Learned Rules{} {}(capped at {MAX_EMITTED_RULES} concrete rules):{}",
            p.bold, p.reset, p.dim, p.reset
        );
        for line in report.agents_md_block.lines() {
            println!("  {line}");
        }
    }

    if report.agents_scanned.contains_key("claude") && report.days >= 30 {
        println!(
            "\n{}Note:{} Claude Code deletes transcripts after 30d by default (`cleanupPeriodDays` in ~/.claude/settings.json).",
            p.dim, p.reset
        );
    }
}

fn print_finding(num: usize, f: &LearnedFinding, p: &ui::Palette) {
    let badge = match f.category.as_str() {
        "manifest" => format!("{}[repo]{}", p.green, p.reset),
        "swap" => format!("{}[swap]{}", p.green, p.reset),
        "error-sig" => format!("{}[err]{}", p.yellow, p.reset),
        "loop" => format!("{}[loop]{}", p.red, p.reset),
        "edit-loop" => format!("{}[edit]{}", p.yellow, p.reset),
        "truncation" => format!("{}[trunc]{}", p.yellow, p.reset),
        "secret" => format!("{}[secret]{}", p.red, p.reset),
        _ => format!("{}[read]{}", p.cyan, p.reset),
    };
    let tok_note = if f.est_wasted_tokens > 0 {
        format!("  (~{} tok)", format_k(f.est_wasted_tokens))
    } else {
        String::new()
    };
    println!(
        "  {num}. {badge} {}{}{}{}",
        p.bold, f.title, p.reset, tok_note
    );
    println!("     {}{}{}", p.dim, f.evidence, p.reset);
    if f.category != "loop" {
        println!("     {}Rule:{} {}{}", p.reset, p.cyan, f.rule, p.reset);
    }
}

/// Renders a shareable dark-mode SVG card summarizing top `tkr learn` receipts.
pub fn render_learn_svg(report: &LearnReport) -> String {
    let agents = if report.agents_scanned.is_empty() {
        "none".to_string()
    } else {
        report
            .agents_scanned
            .iter()
            .take(5)
            .map(|(a, c)| format!("{a}: {c}"))
            .collect::<Vec<_>>()
            .join("  ·  ")
    };
    let mut rows = String::new();
    for (idx, f) in report.findings.iter().take(4).enumerate() {
        let y = 166 + (idx as i32) * 38;
        let color = match f.category.as_str() {
            "swap" => "#3fb950",
            "loop" | "secret" => "#f85149",
            "edit-loop" | "truncation" => "#e3b341",
            _ => "#58a6ff",
        };
        let tag = f.category.to_ascii_uppercase();
        let title = escape_xml(&truncate_chars(&f.title.replace('`', ""), 58));
        let count = format!("{}x", f.occurrences);
        let _ = writeln!(
            rows,
            r##"  <rect x="32" y="{ry}" width="78" height="22" rx="4" fill="#161b22" stroke="{color}" stroke-width="1"/>
  <text x="71" y="{ty}" fill="{color}" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="10" font-weight="700" text-anchor="middle">{tag}</text>
  <text x="122" y="{ty}" fill="#e6edf3" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="12.5">{title}</text>
  <text x="688" y="{ty}" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="12" font-weight="700" text-anchor="end">{count}</text>"##,
            ry = y - 15,
            ty = y,
        );
    }
    if rows.is_empty() {
        rows = r##"  <text x="32" y="180" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="13">No recurring mistake patterns found in this window.</text>"##.to_string();
    }

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="720" height="350" viewBox="0 0 720 350">
  <rect width="720" height="350" rx="14" fill="#0d1117" stroke="#30363d" stroke-width="1.5"/>
  <text x="32" y="44" fill="#f0f6fc" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="22" font-weight="700">tkr learn</text>
  <text x="164" y="44" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="13">last {days}d · {sessions} sessions · local only</text>
  <text x="32" y="70" fill="#58a6ff" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="12">{agents}</text>
  <line x1="32" y1="88" x2="688" y2="88" stroke="#21262d" stroke-width="1"/>
  <text x="32" y="118" fill="#f85149" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="22" font-weight="700">{errors}</text>
  <text x="32" y="136" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11">tool errors</text>
  <text x="180" y="118" fill="#e3b341" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="22" font-weight="700">{truncs}</text>
  <text x="180" y="136" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11">host truncations</text>
  <text x="360" y="118" fill="#3fb950" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="22" font-weight="700">~{wasted} tok</text>
  <text x="360" y="136" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11">est. avoidable</text>
  <text x="560" y="118" fill="#d2a8ff" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="22" font-weight="700">{findings_n}</text>
  <text x="560" y="136" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11">rules mined</text>
{rows}
  <line x1="32" y1="306" x2="688" y2="306" stroke="#21262d" stroke-width="1"/>
  <text x="32" y="328" fill="#6e7681" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11.5">github.com/devxdh/tokrim  ·  local only, secrets redacted</text>
</svg>
"##,
        days = report.days,
        sessions = report.sessions_scanned,
        agents = escape_xml(&agents),
        errors = report.total_errors,
        truncs = report.total_truncations,
        wasted = format_k(report.total_est_wasted_tokens),
        findings_n = report.findings.len(),
    )
}

// ============================================================================
// Normalization & Helper Functions
// ============================================================================

#[derive(Default)]
struct PatternAcc {
    count: usize,
    sessions: BTreeSet<String>,
    agents: BTreeMap<String, usize>,
    est_tokens: u64,
    sample: String,
    example_session: String,
}

impl PatternAcc {
    fn record(&mut self, agent: &str, short_id: &str, est_tokens: u64, sample: &str) {
        self.count += 1;
        self.sessions.insert(short_id.to_string());
        *self.agents.entry(agent.to_string()).or_insert(0) += 1;
        self.est_tokens = self.est_tokens.saturating_add(est_tokens);
        if self.sample.is_empty() && !sample.is_empty() {
            self.sample = sample.to_string();
        }
        if self.example_session.is_empty() {
            self.example_session = short_id.to_string();
        }
    }
}

#[derive(Default)]
struct EditAcc {
    acc: PatternAcc,
    followed_by_read: usize,
}

/// Normalizes a raw shell command to a stable, readable pattern for grouping mistakes.
///
/// Strips wrapper prefixes (`TOKRIM_HOOK=1`, `tkr`, `rtk`), leading `cd <dir> &&`,
/// safe stderr redirects, and trailing `| head`/`| tail` slices while preserving the
/// command binary, subcommand, and meaningful flags.
pub fn normalize_command(raw: &str) -> String {
    let mut s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    // Strip accidental outer JSON quote when transcripts double-encode heredoc commands.
    if s.starts_with('"') {
        s = s.trim_start_matches('"').trim();
    }
    let owned_unescaped = if s.contains("\\n") {
        s.replace("\\n", " ")
    } else {
        String::new()
    };
    if !owned_unescaped.is_empty() {
        s = owned_unescaped.trim();
    }
    // Strip leading `cd <dir> &&` chains.
    while let Some(rest) = s.strip_prefix("cd ") {
        if let Some((_, after)) = rest.split_once("&&") {
            s = after.trim();
        } else {
            break;
        }
    }
    // Keep only first segment if chained with `&&` or `;` when comparing command verbs.
    if let Some((first, _)) = s.split_once("&&") {
        s = first.trim();
    }
    if let Some((first, _)) = s.split_once(';') {
        s = first.trim();
    }
    // Strip trailing unquoted shell comment (`cmd arg # note`).
    if let Some(comment_pos) = find_inline_comment(s) {
        s = s[..comment_pos].trim();
    }
    // Repeatedly strip harmless stderr redirects, `|| true`, and pipe slicers until fixed point.
    loop {
        let before = s;
        for suffix in ["2>&1", "2>/dev/null", "|| true", "|| :"] {
            if let Some(trimmed) = s.strip_suffix(suffix) {
                s = trimmed.trim();
            }
        }
        if let Some((left, right)) = s.rsplit_once('|') {
            let r = right.trim();
            if r.starts_with("head") || r.starts_with("tail") || r.starts_with("tkr pipe") {
                s = left.trim();
            }
        }
        if s == before {
            break;
        }
    }

    let tokens: Vec<&str> = s.split_whitespace().collect();
    let mut i = 0usize;
    while i < tokens.len() {
        let tok = tokens[i];
        if tok == "TOKRIM_HOOK=1"
            || tok == "TOKRIM_BYPASS=1"
            || tok == "--hook"
            || (tok.contains('=') && is_env_assignment(tok))
        {
            i += 1;
            continue;
        }
        if tok == "tkr" || tok == "rtk" {
            i += 1;
            continue;
        }
        if tok == "--max-bytes" || tok == "--session" {
            i += 2;
            continue;
        }
        if tok.starts_with("--max-bytes=") || tok.starts_with("--session=") {
            i += 1;
            continue;
        }
        break;
    }

    let mut clean: Vec<String> = Vec::new();
    for tok in &tokens[i..] {
        if clean.len() >= 6 {
            break;
        }
        let redacted = redact::redact_secrets_always(tok);
        let t = redacted.as_ref();
        if t.starts_with("/tmp/") || t.starts_with("/var/tmp/") {
            clean.push("<tmp>".to_string());
        } else if t.len() >= 32 && t.bytes().all(|b| b.is_ascii_hexdigit()) {
            clean.push("<sha>".to_string());
        } else {
            clean.push(t.to_string());
        }
    }
    while clean.last().is_some_and(|t| t == "--") {
        clean.pop();
    }
    clean.join(" ")
}

fn select_balanced_sessions(all: Vec<SessionMeta>, max_total: usize) -> Vec<SessionMeta> {
    if all.len() <= max_total {
        return all;
    }
    let mut by_agent: BTreeMap<String, Vec<SessionMeta>> = BTreeMap::new();
    for m in all {
        by_agent.entry(m.agent.clone()).or_default().push(m);
    }
    let mut selected: Vec<SessionMeta> = Vec::with_capacity(max_total);
    let mut idx = 0usize;
    while selected.len() < max_total {
        let mut added_any = false;
        for list in by_agent.values() {
            if let Some(m) = list.get(idx) {
                selected.push(m.clone());
                added_any = true;
                if selected.len() >= max_total {
                    break;
                }
            }
        }
        if !added_any {
            break;
        }
        idx += 1;
    }
    selected.sort_by_key(|a| std::cmp::Reverse(a.updated_unix_s));
    selected
}

pub fn has_top_level_chain(raw: &str) -> bool {
    let mut s = raw.trim();
    if s.starts_with("set -e") || s.contains('\n') {
        return true;
    }
    while let Some(rest) = s.strip_prefix("cd ") {
        if let Some((_, after)) = rest.split_once("&&") {
            s = after.trim();
        } else {
            break;
        }
    }
    let mut in_single = false;
    let mut in_double = false;
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\'' if !in_double => in_single = !in_single,
            b'"' if !in_single => in_double = !in_double,
            b'&' if !in_single && !in_double && bytes.get(i + 1) == Some(&b'&') => return true,
            b';' if !in_single && !in_double => return true,
            _ => {}
        }
        i += 1;
    }
    false
}

/// Returns `true` only when `ok_cmd` is a genuine substitution or flag fix for `fail_cmd`.
fn is_real_command_swap(fail_cmd: &str, ok_cmd: &str, syntax_or_missing: bool) -> bool {
    let fail_fam = command_family(fail_cmd);
    let ok_fam = command_family(ok_cmd);
    let fail_toks: Vec<&str> = fail_cmd.split_whitespace().collect();
    let ok_toks: Vec<&str> = ok_cmd.split_whitespace().collect();
    let Some(&fail_bin) = fail_toks.first() else {
        return false;
    };
    let Some(&ok_bin) = ok_toks.first() else {
        return false;
    };

    if fail_bin != ok_bin && fail_fam != "other" && fail_fam == ok_fam {
        let f_sub = fail_toks.get(1).copied().unwrap_or("");
        let o_has_sub = !f_sub.is_empty() && ok_toks.contains(&f_sub);
        let runner_pair = matches!(
            (fail_bin, ok_bin),
            ("npm", "pnpm" | "yarn" | "bun")
                | ("pnpm", "npm" | "yarn" | "bun")
                | ("yarn", "npm" | "pnpm" | "bun")
                | ("pytest", "uv" | "python3" | "python")
                | ("pip" | "pip3", "uv")
                | ("python", "python3" | "uv")
                | ("python3", "uv")
                | ("grep", "rg")
                | ("find", "fd" | "rg")
        );
        return runner_pair
            && (o_has_sub || fail_bin == "pytest" || fail_bin == "grep" || fail_bin == "find");
    }

    if fail_bin == ok_bin {
        let f_sub = fail_toks.get(1).copied().unwrap_or("");
        let o_sub = ok_toks.get(1).copied().unwrap_or("");
        if f_sub != o_sub {
            return false;
        }
        return syntax_or_missing || ok_cmd.starts_with(fail_cmd);
    }

    false
}

fn find_inline_comment(s: &str) -> Option<usize> {
    let mut in_single = false;
    let mut in_double = false;
    let mut prev_ws = true;
    for (idx, ch) in s.char_indices() {
        match ch {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '#' if !in_single && !in_double && prev_ws => return Some(idx),
            _ => {}
        }
        prev_ws = ch.is_whitespace();
    }
    None
}

fn is_env_assignment(tok: &str) -> bool {
    let Some((k, _)) = tok.split_once('=') else {
        return false;
    };
    !k.is_empty()
        && k.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

fn is_trivial_shell(norm: &str) -> bool {
    matches!(
        norm,
        "ls" | "pwd" | "echo" | "true" | "false" | "clear" | "whoami" | "date"
    ) || norm.starts_with("echo ")
        || norm.starts_with("python3 -c ")
        || norm.starts_with("python -c ")
        || norm.starts_with("set -e")
        || norm.starts_with("set -euo")
        || norm.contains("<<'")
        || norm.contains("<<\"")
        || norm.contains("<<EOF")
        || norm.contains("<<PY")
        || norm.contains("<<'EOF'")
        || norm.contains("<<'PY'")
}

fn first_token(s: &str) -> &str {
    s.split_whitespace().next().unwrap_or("")
}

fn command_family(norm: &str) -> &'static str {
    let bin = first_token(norm);
    match bin {
        "npm" | "npx" | "pnpm" | "yarn" | "bun" | "bunx" | "vitest" | "jest" => "js",
        "python" | "python3" | "pytest" | "uv" | "pip" | "pip3" | "ruff" | "mypy" => "py",
        "cargo" | "rustc" | "rustup" => "rust",
        "go" | "golangci-lint" => "go",
        "git" => "git",
        "gh" | "glab" => "forge",
        "kubectl" | "helm" | "docker" => "infra",
        "make" | "ninja" | "ctest" | "cmake" => "build",
        "rg" | "grep" | "find" | "fd" => "search",
        "curl" | "wget" => "http",
        _ => "other",
    }
}

fn compact_file_label(path: &str, repo_dir: &str) -> String {
    let p = path.replace('\\', "/");
    let r = repo_dir.replace('\\', "/");
    let r_base = r.trim_end_matches('/');
    if !r_base.is_empty()
        && let Some(rest) = p.strip_prefix(r_base)
        && (rest.is_empty() || rest.starts_with('/'))
    {
        return rest.trim_start_matches('/').to_string();
    }
    if let Some(home) = init::home_dir() {
        let hs = home.to_string_lossy().replace('\\', "/");
        let h_base = hs.trim_end_matches('/');
        if !h_base.is_empty()
            && let Some(rest) = p.strip_prefix(h_base)
            && (rest.is_empty() || rest.starts_with('/'))
        {
            return format!("~{rest}");
        }
    }
    short_path_tail(&p)
}

fn short_path_tail(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if parts.len() <= 2 {
        return path.to_string();
    }
    format!("{}/{}", parts[parts.len() - 2], parts[parts.len() - 1])
}

fn normalize_dir_for_match(raw: &str) -> String {
    let mut s = raw.replace('\\', "/").trim_end_matches('/').to_string();
    let bytes = s.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        s = format!("{}{}", (bytes[0] as char).to_ascii_lowercase(), &s[1..]);
    }
    s
}

fn find_repo_root(start: &Path) -> PathBuf {
    let mut cur = start.to_path_buf();
    loop {
        if cur.join(".git").exists() {
            return cur;
        }
        if !cur.pop() {
            return start.to_path_buf();
        }
    }
}

fn redact_excerpt(s: &str) -> String {
    let red = redact::redact_secrets_always(s);
    truncate_chars(red.trim(), 120)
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
