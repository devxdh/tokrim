//! Pattern mining and context-file health auditing for `tkr learn`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use super::commands::{
    compact_file_label, has_top_level_chain, is_real_command_swap, is_trivial_shell,
    normalize_command,
};
use super::insights::{classify_error_signature, format_deduped_rules};
use super::render::redact_excerpt;
use super::{
    CONTEXT_BLOAT_BYTES, CONTEXT_BLOAT_LINES, ContextFileAudit, LearnReport, LearnedFinding,
    MAX_EMITTED_RULES,
};
use crate::sessions::{self, EventKind, SessionTimeline, ToolCategory};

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

pub(super) fn collect_failed_shell_cmds(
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

pub(super) fn category_priority(cat: &str) -> u8 {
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
