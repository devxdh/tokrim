//! Error-signature clustering, lockfile-backed checks, deduplicated rule formatting,
//! and redacted agent-handoff prompt export for `tkr learn`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use super::{LearnReport, LearnedFinding};
use crate::transformer::redact;

/// Matches unambiguous error text to a concrete, non-hallucinated rule.
///
/// Returns `(cluster_key, short_title, actionable_rule)`.
pub fn classify_error_signature(cmd: &str, err: &str) -> Option<(String, String, String)> {
    let low = err.to_ascii_lowercase();
    let bin = cmd.split_whitespace().next().unwrap_or("command");

    if let Some(pos) = low.find("no module named ") {
        let raw_mod = err[pos + "no module named ".len()..]
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim_matches(['\'', '"', '.', ',', ':', ';', ')']);
        if !raw_mod.is_empty() && raw_mod.len() <= 40 {
            let clean = redact::redact_secrets_always(raw_mod);
            return Some((
                format!("py-missing:{clean}"),
                format!("Missing Python module `{clean}`"),
                format!(
                    "Run Python/pytest via the project virtualenv or `uv run` (missing `{clean}`)."
                ),
            ));
        }
    }

    if low.contains("command not found")
        || low.contains("is not recognized as an internal or external command")
    {
        return Some((
            format!("missing-bin:{bin}"),
            format!("Missing binary `{bin}` in PATH"),
            format!("Do not call `{bin}` directly; it is not installed or not on PATH here."),
        ));
    }

    if low.contains("err_pnpm_no_script") || low.contains("missing script:") {
        let script = low
            .find("missing script:")
            .map(|p| {
                err[p + "missing script:".len()..]
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim_matches(['\'', '"', '.', ',', ':'])
            })
            .unwrap_or("");
        if !script.is_empty() && script.len() <= 40 {
            return Some((
                format!("missing-script:{script}"),
                format!("Missing package.json script `{script}`"),
                format!("Check `package.json` scripts before running `{script}`."),
            ));
        }
        return Some((
            "missing-script:generic".to_string(),
            "Missing package.json script".to_string(),
            "Check `package.json` scripts before calling npm/pnpm run scripts.".to_string(),
        ));
    }

    if low.contains("eaddrinuse") || low.contains("address already in use") {
        return Some((
            "port-in-use".to_string(),
            "Port already in use (EADDRINUSE)".to_string(),
            "Stop existing dev servers or pick a free port before starting a server.".to_string(),
        ));
    }

    if low.contains("no space left on device") {
        return Some((
            "disk-full".to_string(),
            "No space left on device".to_string(),
            "Free disk/build cache space before running large builds or installs.".to_string(),
        ));
    }

    if low.contains("permission denied") {
        return Some((
            format!("perm:{bin}"),
            format!("Permission denied running `{bin}`"),
            format!("Check file permissions or executable bit before retrying `{bin}`."),
        ));
    }

    None
}

/// Cross-checks repo lockfiles against actually failed commands so emitted rules are
/// anchored to real files on disk rather than guesses.
pub fn detect_manifest_findings(
    repo_root: &Path,
    failed_cmds: &[(String, String, String, String)], // (agent, short_id, norm_cmd, err_excerpt)
) -> Vec<LearnedFinding> {
    let has_pnpm = repo_root.join("pnpm-lock.yaml").exists();
    let has_bun = repo_root.join("bun.lock").exists() || repo_root.join("bun.lockb").exists();
    let has_yarn = repo_root.join("yarn.lock").exists();
    let has_uv = repo_root.join("uv.lock").exists();
    let has_cargo_lock = repo_root.join("Cargo.lock").exists();

    struct ManifestHit {
        title: String,
        rule: String,
        count: usize,
        sessions: BTreeSet<String>,
        agents: BTreeMap<String, usize>,
        example_session: String,
    }
    let mut hits: BTreeMap<&'static str, ManifestHit> = BTreeMap::new();

    let mut record = |key: &'static str, title: &str, rule: &str, agent: &str, short_id: &str| {
        let entry = hits.entry(key).or_insert_with(|| ManifestHit {
            title: title.to_string(),
            rule: rule.to_string(),
            count: 0,
            sessions: BTreeSet::new(),
            agents: BTreeMap::new(),
            example_session: short_id.to_string(),
        });
        entry.count += 1;
        entry.sessions.insert(short_id.to_string());
        *entry.agents.entry(agent.to_string()).or_insert(0) += 1;
    };

    for (agent, sid, norm, err) in failed_cmds {
        let bin = norm.split_whitespace().next().unwrap_or("");
        let err_low = err.to_ascii_lowercase();

        if has_pnpm && matches!(bin, "npm" | "yarn") {
            record(
                "pnpm-lock",
                "Wrong JS package manager (`pnpm-lock.yaml` present)",
                "Use `pnpm`, not `npm` or `yarn` (`pnpm-lock.yaml` present).",
                agent,
                sid,
            );
        } else if has_bun && matches!(bin, "npm" | "yarn" | "pnpm") {
            record(
                "bun-lock",
                "Wrong JS package manager (`bun` lockfile present)",
                "Use `bun`, not `npm`/`yarn`/`pnpm` (bun lockfile present).",
                agent,
                sid,
            );
        } else if has_yarn && !has_pnpm && bin == "npm" {
            record(
                "yarn-lock",
                "Wrong JS package manager (`yarn.lock` present)",
                "Use `yarn`, not `npm` (`yarn.lock` present).",
                agent,
                sid,
            );
        }

        if has_uv && matches!(bin, "pip" | "pip3" | "pytest") {
            record(
                "uv-lock",
                "Wrong Python runner (`uv.lock` present)",
                "Use `uv run` / `uv pip` instead of bare `pip` or `pytest` (`uv.lock` present).",
                agent,
                sid,
            );
        }

        if has_cargo_lock
            && bin == "cargo"
            && (err_low.contains("--locked") || err_low.contains("cannot update the lock file"))
        {
            record(
                "cargo-lock",
                "Cargo lockfile mismatch (`Cargo.lock` present)",
                "Pass `--locked` to `cargo` checks/tests so CI matches local lockfile state.",
                agent,
                sid,
            );
        }
    }

    hits.into_values()
        .map(|h| LearnedFinding {
            category: "manifest".to_string(),
            title: h.title,
            occurrences: h.count,
            session_count: h.sessions.len(),
            agents: h.agents,
            est_wasted_tokens: (h.count as u64) * 1_500,
            evidence: format!(
                "{}x failed across {} session(s) (confirmed by lockfile)",
                h.count,
                h.sessions.len()
            ),
            rule: h.rule,
            example_session: h.example_session,
        })
        .collect()
}

/// Builds a short, deduplicated `AGENTS.md` rule block.
///
/// Collapses multiple `edit-loop` or `full-read` findings into one rule each so the
/// 5-rule budget covers distinct lessons instead of repeating the same sentence per file.
pub fn format_deduped_rules(
    findings: &[LearnedFinding],
    include_loops: bool,
    max_rules: usize,
) -> String {
    if findings.is_empty() {
        return String::new();
    }

    let mut edit_items: Vec<&LearnedFinding> = Vec::new();
    let mut read_items: Vec<&LearnedFinding> = Vec::new();
    let mut other_items: Vec<&LearnedFinding> = Vec::new();

    for f in findings {
        match f.category.as_str() {
            "loop" if !include_loops => continue,
            "edit-loop" => edit_items.push(f),
            "full-read" => read_items.push(f),
            _ => other_items.push(f),
        }
    }

    let mut lines: Vec<String> = Vec::new();

    // Emit high-signal distinct rules first (manifest, swap, error-sig, truncation, secret).
    for f in other_items {
        if lines.len() >= max_rules {
            break;
        }
        lines.push(format!(
            "- {} ({}x, {} session(s))",
            f.rule, f.occurrences, f.session_count
        ));
    }

    // Collapse multiple edit hotspots into one concise rule.
    if !edit_items.is_empty() && lines.len() < max_rules {
        if edit_items.len() == 1 {
            let f = edit_items[0];
            lines.push(format!(
                "- {} ({}x, {} session(s))",
                f.rule, f.occurrences, f.session_count
            ));
        } else {
            let files: Vec<String> = edit_items
                .iter()
                .take(4)
                .map(|f| {
                    let name = extract_backticked(&f.title).unwrap_or(f.title.as_str());
                    format!("`{name}` ({}x)", f.occurrences)
                })
                .collect();
            let total: usize = edit_items.iter().map(|f| f.occurrences).sum();
            lines.push(format!(
                "- Read exact surrounding lines before editing high-churn files: {} ({total}x total).",
                files.join(", ")
            ));
        }
    }

    // Collapse multiple repeated full-read sinks into one concise rule.
    if !read_items.is_empty() && lines.len() < max_rules {
        if read_items.len() == 1 {
            let f = read_items[0];
            lines.push(format!(
                "- {} ({}x, {} session(s))",
                f.rule, f.occurrences, f.session_count
            ));
        } else {
            let files: Vec<String> = read_items
                .iter()
                .take(4)
                .map(|f| {
                    let name = extract_backticked(&f.title).unwrap_or(f.title.as_str());
                    format!("`{name}` ({}x)", f.occurrences)
                })
                .collect();
            lines.push(format!(
                "- Use `rg -n` or `tkr outline` before reading large files: {}.",
                files.join(", ")
            ));
        }
    }

    let mut out = String::new();
    for line in lines {
        let _ = writeln!(out, "{line}");
    }
    out
}

fn extract_backticked(s: &str) -> Option<&str> {
    let (_, rest) = s.split_once('`')?;
    let (inner, _) = rest.split_once('`')?;
    (!inner.is_empty()).then_some(inner)
}

/// Renders a concise, redacted prompt from mined receipts so users can paste it into
/// their own coding agent (Claude, Codex, AGY) for deeper semantic synthesis.
pub fn render_learn_prompt(report: &LearnReport) -> String {
    let mut out = String::new();
    let scope = report
        .repo_scope
        .as_deref()
        .map(|s| format!(" in repo `{s}`"))
        .unwrap_or_default();
    let _ = writeln!(
        out,
        "Review these real failure receipts from my last {}d ({} sessions{scope}).",
        report.days, report.sessions_scanned
    );
    let _ = writeln!(
        out,
        "Reply with at most 5 short, concrete rules for AGENTS.md (no boilerplate, no restating obvious repo structure)."
    );
    let _ = writeln!(
        out,
        "If an existing rule is bloated or references a deleted path, tell me what to remove.\n"
    );

    if !report.context_audits.is_empty() {
        out.push_str("## Existing context files\n");
        for a in &report.context_audits {
            let _ = write!(
                out,
                "- `{}`: {} lines (~{} tok/turn)",
                a.path, a.lines, a.est_tokens_per_turn
            );
            if a.bloated {
                out.push_str(" [bloated]");
            }
            if !a.ghost_paths.is_empty() {
                let _ = write!(out, " [dead paths: {}]", a.ghost_paths.join(", "));
            }
            out.push('\n');
        }
        out.push('\n');
    }

    if let Some(ref eff) = report.effectiveness {
        let _ = writeln!(
            out,
            "## Baseline delta (applied {})\n- Errors: {} -> {}\n- Edit mismatches: {} -> {}",
            eff.since_human, eff.prev_errors, eff.curr_errors, eff.prev_edits, eff.curr_edits
        );
        if !eff.stale_rules.is_empty() {
            out.push_str("- Possibly stale applied rules (no recent hits):\n");
            for r in eff.stale_rules.iter().take(5) {
                let _ = writeln!(out, "  - {r}");
            }
        }
        out.push('\n');
    }

    out.push_str("## Top recurring receipts (redacted)\n");
    if report.findings.is_empty() {
        out.push_str("- None above threshold.\n");
    } else {
        for f in report.findings.iter().take(10) {
            let title = redact::redact_secrets_always(&f.title);
            let ev = redact::redact_secrets_always(&f.evidence);
            let _ = writeln!(out, "- [{}] {title} ({ev})", f.category);
        }
    }
    out
}
