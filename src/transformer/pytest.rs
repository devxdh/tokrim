//! Compacts `pytest` output while keeping 100% of failures, errors, assertion diffs,
//! captured stdout/stderr for failing tests, and the final summary line.
//!
//! Strips ANSI escapes, session banners, verbose `PASSED`/`SKIPPED`/`XFAIL` lines,
//! progress-dot rows, `-- Docs:` footers, and collapses duplicate warnings into `(xN)`.

use crate::transformer::logs::strip_ansi;
use crate::transformer::{TransformContext, TransformResult, Transformer, collapse_blank_lines};

/// Compacts `pytest` test runner output without dropping any failure or error detail.
pub struct PytestTransformer;

impl Transformer for PytestTransformer {
    fn transform(&self, input: &[u8], _ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(raw_text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        let text = strip_ansi(raw_text);
        let cleaned = compact_pytest(&text);
        let out = cleaned.into_bytes();
        let compacted = out.len() != input.len() || out.as_slice() != input;
        TransformResult {
            output: out,
            compacted,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Header,
    Errors,
    Failures,
    Warnings,
    SummaryInfo,
    Done,
}

fn compact_pytest(input: &str) -> String {
    if !looks_like_pytest(input) {
        return input.to_string();
    }

    let mut section = Section::Header;
    let mut out = String::with_capacity(input.len() / 2);
    let mut summary_line = String::new();
    let mut warnings: Vec<(String, usize)> = Vec::new();
    let mut warning_idx: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    let mut has_failures_or_errors = false;
    let mut saw_summary_failures = false;
    let mut header_failures: Vec<String> = Vec::new();

    for raw_line in input.lines() {
        // Handle carriage-return progress overwrites (`collecting ... \rcollected 37 items`).
        let line = raw_line
            .trim_end_matches('\r')
            .rsplit('\r')
            .next()
            .unwrap_or("")
            .trim_end();
        let trimmed = line.trim();

        if let Some(title) = parse_section_banner(trimmed, '=') {
            let lower = title.to_ascii_lowercase();
            if lower == "test session starts" {
                section = Section::Header;
                continue;
            }
            if lower == "errors" {
                section = Section::Errors;
                has_failures_or_errors = true;
                out.push_str("=== ERRORS ===\n");
                continue;
            }
            if lower == "failures" {
                section = Section::Failures;
                has_failures_or_errors = true;
                out.push_str("=== FAILURES ===\n");
                continue;
            }
            if lower == "warnings summary" {
                section = Section::Warnings;
                continue;
            }
            if lower == "short test summary info" {
                section = Section::SummaryInfo;
                continue;
            }
            if is_final_summary_title(&lower) {
                summary_line = title.to_string();
                section = Section::Done;
                continue;
            }
            // Unknown banner: preserve compactly.
            out.push_str(&format!("=== {} ===\n", title));
            continue;
        }

        match section {
            Section::Header => {
                // Buffer verbose FAILED/ERROR lines in case `--tb=no -rN` or timeout omits later sections.
                if is_verbose_failure_line(trimmed) {
                    header_failures.push(trimmed.to_string());
                    continue;
                }
                // Skip session metadata, collecting progress, verbose pass/skip/xfail lines, and dot rows.
                if trimmed.is_empty()
                    || is_header_noise(trimmed)
                    || is_progress_dot_line(trimmed)
                    || is_verbose_outcome_line(trimmed)
                {
                    continue;
                }
                // Keep unexpected non-noise lines (e.g., plugin warnings or fatal import messages).
                out.push_str(line);
                out.push('\n');
            }
            Section::Errors | Section::Failures => {
                // Shorten 80-char `____ test_name ____` and `---- Captured stdout ----` dividers
                // and strip redundant 4-space pytest indentation while keeping stdout/diffs intact.
                if let Some(title) = parse_section_banner(trimmed, '_') {
                    out.push_str(&format!("[{}]\n", title));
                } else if let Some(title) = parse_section_banner(trimmed, '-')
                    && title.starts_with("Captured ")
                {
                    let short = title
                        .replace("Captured stdout call", "stdout")
                        .replace("Captured stderr call", "stderr")
                        .replace("Captured log call", "log");
                    out.push_str(&format!("{short}:\n"));
                } else if !trimmed.is_empty() {
                    let compact = line.strip_prefix("    ").unwrap_or(line);
                    let compact = if let Some(rest) = compact.strip_prefix("> ") {
                        format!("> {}", rest.trim_start())
                    } else if let Some(rest) = compact.strip_prefix("E   ") {
                        format!("E {rest}")
                    } else {
                        compact.to_string()
                    };
                    out.push_str(&compact);
                    out.push('\n');
                }
            }
            Section::Warnings => {
                if trimmed.is_empty() || trimmed.starts_with("-- Docs: https://docs.pytest.org") {
                    continue;
                }
                // Keep warning message lines folded with `(xN)` and skip verbose traceback/source-hint lines.
                if let Some(&idx) = warning_idx.get(trimmed) {
                    warnings[idx].1 += 1;
                } else {
                    warning_idx.insert(trimmed.to_string(), warnings.len());
                    warnings.push((trimmed.to_string(), 1));
                }
            }
            Section::SummaryInfo => {
                // Keep failure summary reasons (`FAILED ... - AssertionError: ...`) when no
                // full ERRORS/FAILURES section is present (e.g. `pytest --tb=no`).
                if !has_failures_or_errors
                    && (trimmed.starts_with("FAILED ") || trimmed.starts_with("ERROR "))
                {
                    saw_summary_failures = true;
                    out.push_str(trimmed);
                    out.push('\n');
                }
            }
            Section::Done => {
                if !trimmed.is_empty() {
                    out.push_str(line);
                    out.push('\n');
                }
            }
        }
    }

    if !has_failures_or_errors && !saw_summary_failures && !header_failures.is_empty() {
        for f in &header_failures {
            out.push_str(f);
            out.push('\n');
        }
    }

    if !warnings.is_empty() {
        // Keep warning summary ultra-compact when tests pass; emit folded unique warning lines on failure.
        if has_failures_or_errors {
            out.push_str("=== warnings ===\n");
            for (msg, count) in &warnings {
                if *count > 1 {
                    out.push_str(&format!("{} (x{})\n", msg, count));
                } else {
                    out.push_str(msg);
                    out.push('\n');
                }
            }
        } else {
            // Surface up to 2 folded unique warning messages on passing runs (deduped across
            // line numbers by `(warning_type, message)`) so agents don't inspect `.raw` unnecessarily.
            let mut deduped: Vec<(String, usize)> = Vec::new();
            for (msg, count) in &warnings {
                if (msg.contains("Warning:") || msg.contains("warning:"))
                    && !msg.contains("site-packages")
                {
                    let key = warning_dedupe_key(msg);
                    if let Some((_, c)) = deduped.iter_mut().find(|(k, _)| k == &key) {
                        *c += *count;
                    } else {
                        deduped.push((key, *count));
                    }
                }
            }
            let mut emitted = 0usize;
            for (msg, count) in deduped.iter().take(2) {
                emitted += 1;
                if *count > 1 {
                    out.push_str(&format!("warning: {msg} (x{count})\n"));
                } else {
                    out.push_str(&format!("warning: {msg}\n"));
                }
            }
            if deduped.len() > 2 {
                out.push_str(&format!("... (+{} more warnings)\n", deduped.len() - 2));
            }
            if emitted == 0 && !summary_line.contains("warning") {
                let unique = warnings.len();
                let total: usize = warnings.iter().map(|(_, c)| *c).sum();
                out.push_str(&format!("warnings: {total} ({unique} unique)\n"));
            }
        }
    }

    if !summary_line.is_empty() {
        out.push_str(&summary_line);
        out.push('\n');
    }

    let collapsed = collapse_blank_lines(&out);
    if collapsed.trim().is_empty() {
        input.to_string()
    } else {
        collapsed
    }
}

/// Strips leading `path:line: ` prefix so identical warnings across different lines fold together.
fn warning_dedupe_key(msg: &str) -> String {
    if let Some((loc, rest)) = msg.split_once(": ")
        && let Some((_, line)) = loc.rsplit_once(':')
        && !line.is_empty()
        && line.bytes().all(|b| b.is_ascii_digit())
    {
        return rest.to_string();
    }
    msg.to_string()
}

fn looks_like_pytest(input: &str) -> bool {
    input.contains("test session starts")
        || input.contains("short test summary info")
        || input.contains("pytest-")
        || input.lines().any(|l| {
            parse_section_banner(l.trim(), '=')
                .is_some_and(|t| is_final_summary_title(&t.to_ascii_lowercase()))
        })
}

/// Parses a banner line like `==== FAILURES ====` or `____ test_foo ____` into `"FAILURES"` / `"test_foo"`.
fn parse_section_banner(trimmed: &str, ch: char) -> Option<&str> {
    if trimmed.len() < 8 {
        return None;
    }
    let left_count = trimmed.chars().take_while(|&c| c == ch).count();
    let right_count = trimmed.chars().rev().take_while(|&c| c == ch).count();
    if left_count < 3 || right_count < 3 {
        return None;
    }
    let inner = trimmed.trim_matches(ch).trim();
    if inner.is_empty() {
        return None;
    }
    Some(inner)
}

fn is_final_summary_title(lower: &str) -> bool {
    lower.contains(" in ")
        && (lower.contains("passed")
            || lower.contains("failed")
            || lower.contains("error")
            || lower.contains("skipped")
            || lower.contains("xfailed")
            || lower.contains("xpassed")
            || lower.contains("no tests ran")
            || lower.contains("deselected"))
}

fn is_header_noise(trimmed: &str) -> bool {
    trimmed.starts_with("platform ")
        || trimmed.starts_with("cachedir:")
        || trimmed.starts_with("rootdir:")
        || trimmed.starts_with("configfile:")
        || trimmed.starts_with("testpaths:")
        || trimmed.starts_with("plugins:")
        || trimmed.starts_with("collecting ")
        || trimmed.starts_with("collected ")
        || trimmed.starts_with("asyncio:")
}

/// Matches pytest progress-dot rows like `tests/test_a.py ...s..x   [ 45%]`.
fn is_progress_dot_line(trimmed: &str) -> bool {
    let Some(bracket_idx) = trimmed.rfind('[') else {
        return false;
    };
    let tail = trimmed[bracket_idx..].trim();
    if !tail.ends_with("%]") {
        return false;
    }
    let before = trimmed[..bracket_idx].trim();
    if before.is_empty() {
        return false;
    }
    // Either pure dot/status tokens (`....`) or `<path> <dots>`.
    let dots = before.split_whitespace().last().unwrap_or("");
    !dots.is_empty()
        && dots
            .chars()
            .all(|c| matches!(c, '.' | 'F' | 'E' | 's' | 'x' | 'X' | 'w'))
}

fn is_verbose_failure_line(trimmed: &str) -> bool {
    trimmed.contains("::") && (trimmed.contains(" FAILED") || trimmed.contains(" ERROR"))
}

/// Matches verbose outcome rows like `tests/test_a.py::test_ok PASSED   [ 10%]`.
fn is_verbose_outcome_line(trimmed: &str) -> bool {
    if !trimmed.contains("::") {
        return false;
    }
    // Keep FAILED / ERROR lines if they occur outside FAILURES? No, they reappear cleanly in FAILURES + summary info.
    trimmed.contains(" PASSED")
        || trimmed.contains(" SKIPPED")
        || trimmed.contains(" XFAIL")
        || trimmed.contains(" XPASS")
        || trimmed.contains(" FAILED")
        || trimmed.contains(" ERROR")
}
