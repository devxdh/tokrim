//! Higher-signal `tkr learn` heuristics: error-signature clustering, manifest-backed
//! repo rules, deduplicated rule formatting, optional agent-handoff prompt export,
//! and baseline effectiveness / stale-rule tracking.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::init::{self, rules};
use crate::learn::{LEARN_TAG, LearnReport, LearnedFinding};
use crate::sessions;
use crate::transformer::redact;

/// Baseline counters stored beside learned rules on `--apply` so later
/// `tkr learn` runs can measure error/edit-mismatch deltas and spot stale rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearnBaseline {
    pub applied_unix_s: i64,
    pub errors: usize,
    pub edit_mismatches: usize,
    pub applied_rules: Vec<String>,
}

/// Returns the user-level directory where `tkr learn` stores per-repo rules
/// outside every repository (`$XDG_CONFIG_HOME/tokrim/learned`, `%LOCALAPPDATA%\tokrim\learned`
/// on Windows, or `~/.config/tokrim/learned`).
pub fn learned_store_dir() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(xdg).join("tokrim").join("learned"));
    }
    #[cfg(windows)]
    if let Some(local_app) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(local_app).join("tokrim").join("learned"));
    }
    init::home_dir().map(|h| h.join(".config").join("tokrim").join("learned"))
}

/// Computes a stable, filesystem-safe `<slug>-<hash>` key for a repository root.
pub fn repo_store_key(repo_root: &Path) -> String {
    let mut norm = repo_root
        .to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_string();
    // Normalize Windows drive-letter case (`C:/...` vs `c:/...`) so hashes match.
    let bytes = norm.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        norm = format!("{}{}", (bytes[0] as char).to_ascii_lowercase(), &norm[1..]);
    }
    let raw_slug = norm
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("repo");
    let slug: String = raw_slug
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .take(28)
        .collect();
    let slug = slug.trim_matches('-');
    let slug = if slug.is_empty() { "repo" } else { slug };
    // Stable FNV-1a 64-bit hash (deterministic across platforms and Rust versions).
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in norm.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{slug}-{hash:012x}")
}

/// Returns the default pure-Markdown rules file path for `repo_root` inside `store_dir`.
pub fn repo_rules_path(store_dir: &Path, repo_root: &Path) -> PathBuf {
    store_dir.join(format!("{}.md", repo_store_key(repo_root)))
}

/// Returns the baseline JSON path paired with `repo_rules_path`.
pub fn repo_baseline_path(store_dir: &Path, repo_root: &Path) -> PathBuf {
    store_dir.join(format!("{}.baseline.json", repo_store_key(repo_root)))
}

/// Writes baseline JSON atomically to `path` (outside the Markdown rules the agent reads).
pub fn write_baseline_json(path: &Path, baseline: &LearnBaseline) -> std::io::Result<()> {
    let json = serde_json::to_string_pretty(baseline)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    rules::write_file_atomic(path, format!("{json}\n").as_bytes())
}

/// Reads a saved baseline JSON file from `path`.
pub fn read_baseline_json(path: &Path) -> Option<LearnBaseline> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<LearnBaseline>(&raw).ok()
}

/// Formats pure Markdown rules (no HTML metadata comments) for minimal prompt cost.
pub fn format_pure_rules_markdown(rules_block: &str) -> String {
    format!("## Learned Guardrails\n{rules_block}")
}

/// Extracts `- ...` rule bullets from a pure Markdown rules block.
pub fn extract_rule_bullets(rules_block: &str) -> Vec<String> {
    rules_block
        .lines()
        .filter_map(|l| l.trim().strip_prefix("- ").map(str::to_string))
        .collect()
}

/// Comparison between a previous `tkr learn --apply` baseline and current findings.
#[derive(Debug, Clone, Serialize)]
pub struct EffectivenessReport {
    pub since_unix_s: i64,
    pub since_human: String,
    pub prev_errors: usize,
    pub curr_errors: usize,
    pub prev_edits: usize,
    pub curr_edits: usize,
    pub stale_rules: Vec<String>,
}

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

/// Formats a compact baseline HTML comment stored inside the `tokrim-learned` block.
pub fn format_baseline_comment(now_s: i64, errors: usize, edit_mismatches: usize) -> String {
    format!("<!-- tkr-learn-baseline: ts={now_s} errors={errors} edits={edit_mismatches} -->\n")
}

/// Reads any existing `tokrim-learned` baseline and rule bullets from `path`.
pub fn read_baseline_from_file(path: &Path) -> Option<LearnBaseline> {
    let content = std::fs::read_to_string(path).ok()?;
    let (start, end, _) = rules::find_tagged_block(&content, LEARN_TAG)?;
    let block = &content[start..end];

    let mut ts = 0i64;
    let mut errors = 0usize;
    let mut edits = 0usize;
    let mut found_meta = false;
    let mut applied_rules = Vec::new();

    for line in block.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("<!-- tkr-learn-baseline:")
            && let Some(inner) = rest.strip_suffix("-->")
        {
            for tok in inner.split_whitespace() {
                if let Some(v) = tok.strip_prefix("ts=") {
                    ts = v.parse().unwrap_or(0);
                    found_meta = true;
                } else if let Some(v) = tok.strip_prefix("errors=") {
                    errors = v.parse().unwrap_or(0);
                } else if let Some(v) = tok.strip_prefix("edits=") {
                    edits = v.parse().unwrap_or(0);
                }
            }
        } else if let Some(rule) = trimmed.strip_prefix("- ") {
            applied_rules.push(rule.to_string());
        }
    }

    found_meta.then_some(LearnBaseline {
        applied_unix_s: ts,
        errors,
        edit_mismatches: edits,
        applied_rules,
    })
}

/// Compares a stored baseline against current counts and detects applied rules that
/// no longer match any recent finding (candidates to prune).
pub fn evaluate_effectiveness(
    baseline: &LearnBaseline,
    curr_errors: usize,
    curr_edits: usize,
    curr_findings: &[LearnedFinding],
    now_s: i64,
) -> EffectivenessReport {
    let curr_text: Vec<String> = curr_findings
        .iter()
        .map(|f| format!("{} {}", f.title, f.rule).to_ascii_lowercase())
        .collect();

    let mut stale_rules = Vec::new();
    for rule in &baseline.applied_rules {
        // Extract backticked targets (files/commands) to check whether this lesson still fires.
        let anchors: Vec<String> = collect_backticked(rule)
            .into_iter()
            .filter(|a| a.len() >= 3)
            .map(|a| a.to_ascii_lowercase())
            .collect();
        if anchors.is_empty() {
            continue;
        }
        let still_seen = anchors
            .iter()
            .any(|a| curr_text.iter().any(|t| t.contains(a.as_str())));
        if !still_seen {
            stale_rules.push(rule.clone());
        }
    }

    EffectivenessReport {
        since_unix_s: baseline.applied_unix_s,
        since_human: sessions::format_human_time(baseline.applied_unix_s, now_s),
        prev_errors: baseline.errors,
        curr_errors,
        prev_edits: baseline.edit_mismatches,
        curr_edits,
        stale_rules,
    }
}

fn collect_backticked(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some((_, after_open)) = rest.split_once('`') {
        let Some((inner, after_close)) = after_open.split_once('`') else {
            break;
        };
        if !inner.is_empty() {
            out.push(inner);
        }
        rest = after_close;
    }
    out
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
