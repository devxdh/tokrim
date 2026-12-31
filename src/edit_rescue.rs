//! Edit-tool failure auto-context rescue (0 bytes added on passing edits).
//!
//! When an edit tool (`edit_file`, `Edit`, `MultiEdit`) fails with a target-not-found
//! mismatch, this module locates the closest matching region on disk and returns
//! verbatim ±15 lines with 1-based line numbers so the agent can retry without spending
//! an extra full `read_file` recovery turn.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::transformer::redact;

/// Default maximum size (bytes) for an edit-rescue context snippet.
pub const DEFAULT_RESCUE_BUDGET: usize = 3_500;

const MAX_RESCUE_FILE_BYTES: u64 = 2 * 1024 * 1024;
const CONTEXT_PAD_LINES: usize = 15;
const MIN_FUZZY_SCORE: f64 = 0.35;

/// Returns `true` when edit-failure rescue is explicitly disabled via env flags.
pub fn is_rescue_disabled() -> bool {
    std::env::var_os("TOKRIM_BYPASS").is_some_and(|v| v == "1")
        || std::env::var_os("TOKRIM_NO_RESCUE").is_some_and(|v| v == "1")
}

/// Returns `true` when the hook payload or tool output indicates a target-matching failure.
pub fn looks_like_edit_error(hook_val: &Value, raw_output: &str) -> bool {
    if hook_val
        .get("error")
        .and_then(Value::as_str)
        .is_some_and(is_mismatch_text)
    {
        return true;
    }
    if hook_val
        .get("error_message")
        .and_then(Value::as_str)
        .is_some_and(is_mismatch_text)
    {
        return true;
    }
    is_mismatch_text(raw_output)
}

fn is_mismatch_text(text: &str) -> bool {
    let low = text.to_ascii_lowercase();
    low.contains("target content not found")
        || low.contains("target not found")
        || low.contains("not found in file")
        || low.contains("could not find target")
        || low.contains("old_string not found")
        || low.contains("oldstring not found")
        || low.contains("string to replace not found")
        || low.contains("did not match")
        || low.contains("no match found")
        || low.contains("failed to apply edit")
        || low.contains("could not apply edit")
}

/// Extracts candidate file path from edit tool arguments, resolving relative paths against `cwd`.
pub fn extract_edit_path(args: &Value, cwd: Option<&str>) -> Option<PathBuf> {
    let raw = [
        "Path",
        "file_path",
        "path",
        "AbsolutePath",
        "TargetFile",
        "filePath",
    ]
    .into_iter()
    .find_map(|key| args.get(key).and_then(Value::as_str))
    .filter(|s| !s.trim().is_empty())?;
    let p = PathBuf::from(raw);
    if p.is_absolute() {
        Some(p)
    } else if let Some(base) = cwd.filter(|s| !s.is_empty()) {
        Some(Path::new(base).join(p))
    } else {
        Some(p)
    }
}

/// Extracts candidate target strings from edit tool arguments (`edit_file`, `Edit`, `MultiEdit`).
pub fn extract_edit_targets(args: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for key in [
        "Target",
        "TargetContent",
        "OldString",
        "old_string",
        "oldString",
        "oldText",
    ] {
        if let Some(s) = args.get(key).and_then(Value::as_str)
            && !s.trim().is_empty()
        {
            out.push(s.to_string());
        }
    }
    if out.is_empty() {
        for arr_key in ["Edits", "edits"] {
            if let Some(edits) = args.get(arr_key).and_then(Value::as_array) {
                for item in edits.iter().take(4) {
                    for key in [
                        "Target",
                        "TargetContent",
                        "OldString",
                        "old_string",
                        "oldString",
                        "oldText",
                    ] {
                        if let Some(s) = item.get(key).and_then(Value::as_str)
                            && !s.trim().is_empty()
                        {
                            out.push(s.to_string());
                            break;
                        }
                    }
                }
                if !out.is_empty() {
                    break;
                }
            }
        }
    }
    out
}

/// Builds a verbatim rescue snippet showing the closest matching lines on disk for failed target(s).
/// Returns `None` if no target has a confident match, all targets already match verbatim,
/// or the file is unreadable, oversized (`> 2 MB`), non-regular, or non-UTF-8 binary.
pub fn build_edit_rescue(path: &Path, targets: &[String], budget_bytes: usize) -> Option<String> {
    if targets.is_empty() || budget_bytes < 128 {
        return None;
    }
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_RESCUE_FILE_BYTES {
        return None;
    }
    let raw_bytes = fs::read(path).ok()?;
    let content = std::str::from_utf8(&raw_bytes).ok()?;
    let lines: Vec<&str> = content.lines().collect();
    if lines.is_empty() {
        return None;
    }

    let mut matched_windows: Vec<(usize, usize, &'static str)> = Vec::new();
    for target in targets {
        // Skip targets that actually match verbatim (in an `Edits` batch, only show the broken ones).
        if content.contains(target.as_str()) {
            continue;
        }
        if let Some((start_idx, end_idx, reason)) = find_closest_window(&lines, target) {
            let pad_s = start_idx.saturating_sub(CONTEXT_PAD_LINES);
            let pad_e = (end_idx + CONTEXT_PAD_LINES).min(lines.len() - 1);
            // Merge overlapping or adjacent windows.
            if let Some(last) = matched_windows.last_mut()
                && pad_s <= last.1 + 2
            {
                last.1 = last.1.max(pad_e);
            } else {
                matched_windows.push((pad_s, pad_e, reason));
            }
        }
        if matched_windows.len() >= 2 {
            break;
        }
    }

    if matched_windows.is_empty() {
        return None;
    }

    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let mut out = format!("\n\n[tkr edit-rescue: closest lines in {name} on disk]\n");
    let mut wrote_any = false;
    for (s_idx, e_idx, reason) in matched_windows {
        let header = format!("// L{}-L{} ({reason}):\n", s_idx + 1, e_idx + 1);
        if out.len() + header.len() + 64 > budget_bytes {
            break;
        }
        out.push_str(&header);
        for (i, line) in lines.iter().enumerate().take(e_idx + 1).skip(s_idx) {
            let mut row = format!("{:>4}: {line}\n", i + 1);
            if row.len() > 260 {
                let cut = floor_char_boundary(&row, 240);
                row.truncate(cut);
                row.push_str("...\n");
            }
            if out.len() + row.len() > budget_bytes {
                let _ = writeln!(out, "// ... (truncated at {budget_bytes} B)");
                return Some(redact::redact_secrets(&out).into_owned());
            }
            out.push_str(&row);
            wrote_any = true;
        }
    }

    if wrote_any {
        Some(redact::redact_secrets(&out).into_owned())
    } else {
        None
    }
}

/// Locates the closest `(start_line_0idx, end_line_0idx, reason)` for `target` in `lines`.
fn find_closest_window(lines: &[&str], target: &str) -> Option<(usize, usize, &'static str)> {
    let t_lines: Vec<&str> = target
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if t_lines.is_empty() {
        return None;
    }

    // Pass 1: exact whitespace-trimmed consecutive sequence match.
    if t_lines.len() <= lines.len() {
        let first = t_lines[0];
        for i in 0..lines.len() {
            if lines[i].trim() != first {
                continue;
            }
            let mut ti = 1usize;
            let mut li = i + 1;
            let mut last_match = i;
            while ti < t_lines.len() && li < lines.len() {
                let trimmed = lines[li].trim();
                if trimmed.is_empty() {
                    li += 1;
                    continue;
                }
                if trimmed == t_lines[ti] {
                    last_match = li;
                    ti += 1;
                    li += 1;
                } else {
                    break;
                }
            }
            if ti == t_lines.len() {
                return Some((i, last_match, "whitespace/indentation mismatch"));
            }
        }
    }

    // Pass 2: token-set Dice similarity sliding window (linear scan).
    let target_tokens = tokenize(target);
    if target_tokens.is_empty() {
        return None;
    }
    let win_len = target.lines().count().clamp(1, 24).min(lines.len());
    let anchor_tokens: HashSet<&str> = target_tokens.iter().copied().collect();

    let mut best_score = 0.0f64;
    let mut best_span: Option<(usize, usize)> = None;

    for start in 0..=lines.len().saturating_sub(win_len) {
        let mut hit = false;
        for line in &lines[start..start + win_len] {
            if anchor_tokens.iter().any(|tok| line.contains(tok)) {
                hit = true;
                break;
            }
        }
        if !hit {
            continue;
        }
        let mut win_tokens: HashSet<&str> = HashSet::new();
        for line in &lines[start..start + win_len] {
            for t in line_tokens(line) {
                win_tokens.insert(t);
            }
        }
        if win_tokens.is_empty() {
            continue;
        }
        let inter = target_tokens
            .iter()
            .filter(|t| win_tokens.contains(*t))
            .count();
        let score = (2.0 * inter as f64) / (target_tokens.len() + win_tokens.len()) as f64;
        if score > best_score {
            best_score = score;
            best_span = Some((start, start + win_len - 1));
        }
    }

    if best_score >= MIN_FUZZY_SCORE
        && let Some((s, e)) = best_span
    {
        return Some((s, e, "closest match"));
    }
    None
}

fn tokenize(s: &str) -> Vec<&str> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out = Vec::new();
    for tok in line_tokens(s) {
        if tok.len() >= 2 && seen.insert(tok) {
            out.push(tok);
        }
    }
    out
}

fn line_tokens(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|t| !t.is_empty())
}

fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}
