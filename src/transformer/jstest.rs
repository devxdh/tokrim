//! Compacts JavaScript/TypeScript test runner output (`vitest`, `jest`, `playwright test`,
//! `bun test`, `node --test`) while preserving 100% of failing test names, assertion diffs,
//! user stack frames, captured `console.log`/stdout lines, attachment paths, and summary counts.
//!
//! Strips ANSI escapes, `\r` progress overwrites, runner banners, dot-grid progress lines,
//! passing/skipped test rows, zero-value `node --test` summary rows, and internal runner stack
//! frames (`node:internal/test_runner`, `node_modules/vitest`, `node_modules/jest-*`,
//! `node_modules/@playwright/`, etc.).

use crate::transformer::logs::strip_ansi;
use crate::transformer::{TransformContext, TransformResult, Transformer, collapse_blank_lines};

/// Compacts `vitest`, `jest`, `playwright test`, `bun test`, and `node --test` output without dropping failures.
pub struct JsTestTransformer;

impl Transformer for JsTestTransformer {
    fn transform(&self, input: &[u8], ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(raw_text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        let text = strip_ansi(raw_text);
        let cleaned = compact_jstest(&text, ctx.tool == "bun");
        let out = cleaned.into_bytes();
        let compacted = out.len() != input.len() || out.as_slice() != input;
        TransformResult {
            output: out,
            compacted,
        }
    }
}

fn compact_jstest(input: &str, is_bun_context: bool) -> String {
    if !looks_like_jstest(input) {
        return input.to_string();
    }

    let is_node_test = input.contains("ℹ tests ") && input.contains("ℹ pass ");
    let mut node_summary = NodeSummary::default();
    let mut out = String::with_capacity(input.len() / 2);
    let mut pending_file_header: Option<String> = None;
    let mut in_node_failing_section = false;

    for raw_line in input.lines() {
        // Handle carriage-return spinner/progress overwrites.
        let line = raw_line
            .trim_end_matches('\r')
            .rsplit('\r')
            .next()
            .unwrap_or("")
            .trim_end();
        let trimmed = line.trim();

        // Track `node --test` summary rows into one compact line.
        if is_node_test && !in_node_failing_section && node_summary.absorb(trimmed) {
            continue;
        }
        if is_node_test && trimmed == "✖ failing tests:" {
            in_node_failing_section = true;
            if let Some(s) = node_summary.format_line() {
                out.push_str(&s);
                out.push('\n');
            }
            out.push_str("failing tests:\n");
            continue;
        }

        // Drop runner banners, Bun source-snippet gutters (only for bun), and zero-signal metadata.
        if is_banner_noise(trimmed) || (is_bun_context && is_bun_source_snippet(trimmed)) {
            continue;
        }

        // Buffer file header lines (e.g. `foo.test.js:`) so passing-only files vanish completely.
        if is_bun_file_header(trimmed) {
            pending_file_header = Some(trimmed.to_string());
            continue;
        }

        // Drop passing, skipped, and todo individual test rows (keep `▶ ` suites inside failing section).
        if is_passing_or_skipped_line(trimmed, in_node_failing_section) {
            continue;
        }

        // Drop internal framework stack frames while keeping all user stack frames.
        if is_internal_stack_frame(trimmed) {
            continue;
        }

        // Flush `node --test` summary on non-failure completion if not yet flushed.
        if trimmed.is_empty() {
            out.push('\n');
            continue;
        }

        // Flush pending bun file header only when a failure or console log appears under it.
        if let Some(header) = pending_file_header.take()
            && !is_bun_summary_line(trimmed)
        {
            out.push_str(&header);
            out.push('\n');
        }

        // Compact trailing micro-second precision on `bun`/`node` summary lines, and trim
        // verbose right-aligned padding on Bun assertion keys (`     actual: 4,` -> `actual: 4,`).
        let out_line = if is_bun_context && is_bun_assertion_key(trimmed) {
            trimmed
        } else {
            line
        };
        out.push_str(out_line);
        out.push('\n');
    }

    if is_node_test
        && !in_node_failing_section
        && node_summary.seen
        && let Some(s) = node_summary.format_line()
    {
        out.push_str(&s);
        out.push('\n');
    }

    let collapsed = collapse_blank_lines(&out);
    if collapsed.trim().is_empty() {
        // When `bun test` puts only its `bun test v...` banner on stdout (results on stderr),
        // return empty instead of falling back to the raw banner.
        let non_empty: Vec<&str> = input
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if is_bun_context
            && !non_empty.is_empty()
            && non_empty.iter().all(|l| l.starts_with("bun test v"))
        {
            return String::new();
        }
        input.to_string()
    } else {
        collapsed
    }
}

fn is_bun_assertion_key(trimmed: &str) -> bool {
    trimmed.starts_with("actual: ")
        || trimmed.starts_with("expected: ")
        || trimmed.starts_with("operator: ")
        || trimmed.starts_with("code: ")
}

#[derive(Default)]
struct NodeSummary {
    seen: bool,
    tests: usize,
    pass: usize,
    fail: usize,
    cancelled: usize,
    skipped: usize,
    todo: usize,
    duration_ms: Option<String>,
}

impl NodeSummary {
    fn absorb(&mut self, trimmed: &str) -> bool {
        let Some(rest) = trimmed.strip_prefix("ℹ ") else {
            return false;
        };
        let mut parts = rest.split_whitespace();
        let (Some(key), Some(val)) = (parts.next(), parts.next()) else {
            return false;
        };
        match key {
            "tests" => self.tests = val.parse().unwrap_or(0),
            "pass" => self.pass = val.parse().unwrap_or(0),
            "fail" => self.fail = val.parse().unwrap_or(0),
            "cancelled" => self.cancelled = val.parse().unwrap_or(0),
            "skipped" => self.skipped = val.parse().unwrap_or(0),
            "todo" => self.todo = val.parse().unwrap_or(0),
            "suites" => {}
            "duration_ms" => self.duration_ms = Some(val.to_string()),
            _ => return false,
        }
        self.seen = true;
        true
    }

    fn format_line(&self) -> Option<String> {
        if !self.seen {
            return None;
        }
        let mut parts = vec![format!("{} pass", self.pass)];
        if self.fail > 0 {
            parts.push(format!("{} fail", self.fail));
        }
        if self.cancelled > 0 {
            parts.push(format!("{} cancelled", self.cancelled));
        }
        if self.skipped > 0 {
            parts.push(format!("{} skipped", self.skipped));
        }
        if self.todo > 0 {
            parts.push(format!("{} todo", self.todo));
        }
        let dur = self
            .duration_ms
            .as_deref()
            .and_then(|d| d.parse::<f64>().ok())
            .map(|ms| format!(" ({ms:.0}ms)"))
            .unwrap_or_default();
        Some(format!("tests {}: {}{dur}", self.tests, parts.join(", ")))
    }
}

fn looks_like_jstest(input: &str) -> bool {
    input.contains("bun test v")
        || (input.contains("ℹ tests ") && input.contains("ℹ pass "))
        || input.contains("Test Files")
        || input.contains("Test Suites:")
        || input.contains("Ran ") && input.contains(" tests across ")
        || input.contains("RUN  v")
        || input.contains("PASS ")
        || input.contains("(pass) ")
        || input.contains("✔ ")
        || (input.contains("Running ") && input.contains(" worker"))
        || (input.contains(" › ") && (input.contains(" passed") || input.contains(" failed")))
}

fn is_banner_noise(trimmed: &str) -> bool {
    trimmed.starts_with("bun test v")
        || trimmed.starts_with("RUN  v")
        || trimmed.starts_with("Starting Vitest")
        || trimmed.contains("expect() calls")
        || trimmed.starts_with("PASS ")
        || trimmed == "generatedMessage: true,"
        || trimmed == "generatedMessage: false,"
        || is_playwright_dot_grid(trimmed)
}

/// Matches Playwright dot-reporter progress rows (e.g. `···F·S·`).
fn is_playwright_dot_grid(trimmed: &str) -> bool {
    trimmed.len() >= 4
        && trimmed
            .chars()
            .all(|c| matches!(c, '.' | '·' | 'F' | 'T' | 'S' | '×' | '±' | '-'))
        && trimmed.chars().any(|c| matches!(c, '.' | '·'))
}

/// Matches Bun numbered source-context lines (`2 | import ...`) and caret markers (`^`).
fn is_bun_source_snippet(trimmed: &str) -> bool {
    if trimmed == "^" {
        return true;
    }
    if let Some((num, _)) = trimmed.split_once(" | ") {
        return !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit());
    }
    if let Some(num) = trimmed.strip_suffix(" |") {
        return !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit());
    }
    false
}

fn is_bun_file_header(trimmed: &str) -> bool {
    trimmed.ends_with(':')
        && (trimmed.contains(".test.") || trimmed.contains(".spec."))
        && !trimmed.contains(' ')
}

fn is_bun_summary_line(trimmed: &str) -> bool {
    trimmed.starts_with("Ran ")
        || (trimmed
            .strip_suffix(" pass")
            .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit())))
        || (trimmed
            .strip_suffix(" fail")
            .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit())))
}

fn is_passing_or_skipped_line(trimmed: &str, in_node_failing_section: bool) -> bool {
    // Keep `✖` / `✗` / `×` / `✘` / `FAIL` lines; drop only pass/skip/todo rows.
    trimmed.starts_with("(pass) ")
        || trimmed.starts_with("(skip) ")
        || trimmed.starts_with("(todo) ")
        || trimmed.starts_with("✓ ")
        || trimmed.starts_with("✔ ")
        || trimmed.starts_with("↓ ")
        || trimmed.starts_with("○ ")
        || (!in_node_failing_section && trimmed.starts_with("▶ ") && !trimmed.contains("fail"))
        || is_playwright_passing_row(trimmed)
}

/// Matches Playwright list-reporter passing/skipped rows:
/// `[1/5] chromium > checkout.spec.ts > flow .... PASSED`
/// `  -  2 [chromium] › auth.spec.ts:12:5 › skipped test`
fn is_playwright_passing_row(trimmed: &str) -> bool {
    (trimmed.starts_with('[') && trimmed.ends_with(" PASSED"))
        || (trimmed.starts_with("- ") && trimmed.contains(" › "))
}

fn is_internal_stack_frame(trimmed: &str) -> bool {
    if !trimmed.starts_with("at ") {
        return false;
    }
    let norm = trimmed.replace('\\', "/");
    norm.contains("(node:internal/test_runner/")
        || norm.contains("(node:test:")
        || norm.contains("(node:async_hooks:")
        || norm.contains("node_modules/vitest/")
        || norm.contains("node_modules/@vitest/")
        || norm.contains("node_modules/jest-")
        || norm.contains("node_modules/@jest/")
        || norm.contains("node_modules/tinybench/")
        || norm.contains("node_modules/playwright/")
        || norm.contains("node_modules/playwright-core/")
        || norm.contains("node_modules/@playwright/")
}
