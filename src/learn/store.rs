//! User-level per-repo rule store and baseline effectiveness tracking for `tkr learn`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{LEARN_TAG, LearnedFinding};
use crate::init::{self, rules};
use crate::sessions;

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
