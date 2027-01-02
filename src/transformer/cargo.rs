//! Compacts `cargo` output (`test`, `build`, `check`, `clippy`, `doc`, `bench`, `fmt --check`)
//! while preserving 100% of compiler errors, diagnostic spans, help/note lines, failing tests,
//! panic messages, captured stdout for failures, and summary lines.
//!
//! Strips ANSI escapes, crate progress lines (`Compiling`, `Checking`, `Downloading`, etc.),
//! verbose passing/ignored test lines (`test ... ok`), empty `running 0 tests` blocks, and
//! collapses identical warning blocks into `(xN)`.

use crate::transformer::logs::strip_ansi;
use crate::transformer::{TransformContext, TransformResult, Transformer, collapse_blank_lines};

/// Compacts `cargo` stdout and stderr output without hiding errors or failure details.
pub struct CargoTransformer;

impl Transformer for CargoTransformer {
    fn transform(&self, input: &[u8], ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(raw_text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        let text = strip_ansi(raw_text);
        let subcmd = cargo_subcommand(ctx.args);
        let cleaned = compact_cargo(&text, subcmd);
        let out = cleaned.into_bytes();
        let compacted = out.len() != input.len() || out.as_slice() != input;
        TransformResult {
            output: out,
            compacted,
        }
    }
}

fn cargo_subcommand(args: &[String]) -> Option<&str> {
    for a in args {
        if a.starts_with('+') || a.starts_with('-') {
            continue;
        }
        return Some(a.as_str());
    }
    None
}

fn compact_cargo(input: &str, subcmd: Option<&str>) -> String {
    if let Some(fmt_summary) = compact_cargo_fmt(input) {
        return fmt_summary;
    }
    if !looks_like_cargo(input) {
        return input.to_string();
    }

    let lines: Vec<&str> = input.lines().collect();
    let mut out = String::with_capacity(input.len() / 2);
    let mut warnings: Vec<(String, String, usize)> = Vec::new();
    let mut in_failures_block = false;
    let mut saw_failure_stdout = false;
    let mut in_dup_failure_list = false;
    let mut has_error_or_warning = false;
    let mut finished_dur: Option<String> = None;
    let mut current_suite_label: Option<String> = None;
    let mut ok_suites: Vec<(Option<String>, usize, usize, usize)> = Vec::new();
    let mut running_count = 0usize;
    let mut i = 0;

    while i < lines.len() {
        let raw_line = lines[i];
        // Handle carriage-return progress overwrites (`Building [==>  ]\rCompiling foo`).
        let line = raw_line
            .trim_end_matches('\r')
            .rsplit('\r')
            .next()
            .unwrap_or("")
            .trim_end();
        let trimmed = line.trim();

        // Inside `failures:` ... `test result: FAILED.`, preserve panic output verbatim while
        // skipping the redundant trailing `failures:\n    <name>` list when stdout blocks ran.
        if in_failures_block {
            if trimmed.starts_with("test result:") {
                in_failures_block = false;
                saw_failure_stdout = false;
                in_dup_failure_list = false;
                out.push_str(line);
                out.push('\n');
            } else if trimmed == "failures:" && saw_failure_stdout {
                in_dup_failure_list = true;
            } else if in_dup_failure_list {
                // Skip duplicate trailing test-name lines already shown under `---- <name> stdout ----`.
            } else {
                if trimmed.starts_with("---- ") && trimmed.ends_with(" stdout ----") {
                    saw_failure_stdout = true;
                }
                out.push_str(line);
                out.push('\n');
            }
            i += 1;
            continue;
        }

        if trimmed == "failures:" {
            in_failures_block = true;
            saw_failure_stdout = false;
            in_dup_failure_list = false;
            has_error_or_warning = true;
            out.push_str(line);
            out.push('\n');
            i += 1;
            continue;
        }

        // Aggregate passing test suites into one compact summary line.
        if trimmed.starts_with("running ") && trimmed.ends_with(" tests")
            || trimmed == "running 1 test"
        {
            i += 1;
            continue;
        }
        if let Some((passed, ignored, filtered)) = parse_ok_test_result(trimmed) {
            if passed > 0 || ignored > 0 || filtered > 0 {
                ok_suites.push((current_suite_label.take(), passed, ignored, filtered));
            } else {
                current_suite_label = None;
            }
            i += 1;
            continue;
        }

        // Count `Running ...` / `Doc-tests ...` headers (regardless of custom CARGO_TARGET_DIR);
        // capture short suite labels (`lib`, `guide_examples`, `doc`) for multi-suite summaries.
        if is_cargo_running_header(trimmed) {
            current_suite_label = extract_suite_label(trimmed);
            running_count += 1;
            i += 1;
            continue;
        }

        // Drop high-volume crate/download/doc progress noise.
        if is_progress_noise(trimmed) {
            i += 1;
            continue;
        }

        // Drop verbose passing/ignored individual test lines (counts remain in summary).
        if is_passing_test_line(trimmed) {
            i += 1;
            continue;
        }

        // Always keep compiler errors and their full diagnostic block verbatim.
        if is_error_header(trimmed) {
            has_error_or_warning = true;
            out.push_str(line);
            out.push('\n');
            i += 1;
            while i < lines.len() {
                let next_raw = lines[i]
                    .trim_end_matches('\r')
                    .rsplit('\r')
                    .next()
                    .unwrap_or("")
                    .trim_end();
                let next_trim = next_raw.trim();
                if is_block_boundary(next_trim) {
                    break;
                }
                out.push_str(next_raw);
                out.push('\n');
                i += 1;
            }
            continue;
        }

        // Capture warning blocks and deduplicate identical ones into `(xN)`.
        if trimmed.starts_with("warning:") && !is_warning_summary(trimmed) {
            has_error_or_warning = true;
            let mut block = String::new();
            block.push_str(line);
            block.push('\n');
            i += 1;
            while i < lines.len() {
                let next_raw = lines[i]
                    .trim_end_matches('\r')
                    .rsplit('\r')
                    .next()
                    .unwrap_or("")
                    .trim_end();
                let next_trim = next_raw.trim();
                if is_block_boundary(next_trim) {
                    break;
                }
                block.push_str(next_raw);
                block.push('\n');
                i += 1;
            }
            let block_trim = block.trim_end().to_string();
            let sig = super::normalize_diag_signature(&block_trim);
            if let Some((_, _, count)) = warnings.iter_mut().find(|(s, _, _)| s == &sig) {
                *count += 1;
            } else {
                warnings.push((sig, block_trim, 1));
            }
            continue;
        }

        // Defer `Finished ... in {dur}` until EOF so failing test runs never get prefixed with `ok (...)`.
        if trimmed.starts_with("Finished ")
            && let Some((_, dur)) = trimmed.rsplit_once(" in ")
            && !has_error_or_warning
        {
            finished_dur = Some(dur.to_string());
            i += 1;
            continue;
        }

        // Keep warning summary lines, `Finished`, `test ... FAILED`, etc.
        out.push_str(line);
        out.push('\n');
        i += 1;
    }

    if !has_error_or_warning
        && let Some(dur) = finished_dur
        && !out.contains("FAILED")
        && !out.contains("error[")
    {
        if ok_suites.is_empty() {
            match subcmd {
                Some("clippy") => {
                    out.push_str(&format!("cargo clippy: ok (0 warnings, 0 errors, {dur})\n"));
                }
                Some("check" | "c") => out.push_str(&format!("cargo check: ok ({dur})\n")),
                Some("build" | "b") => out.push_str(&format!("cargo build: ok ({dur})\n")),
                _ => out.push_str(&format!("ok ({dur})\n")),
            }
        } else {
            out.push_str(&format!("ok ({dur})\n"));
        }
    }

    if !ok_suites.is_empty() {
        let total_p: usize = ok_suites.iter().map(|&(_, p, _, _)| p).sum();
        let total_ig: usize = ok_suites.iter().map(|&(_, _, ig, _)| ig).sum();
        let total_filt: usize = ok_suites.iter().map(|&(_, _, _, f)| f).sum();
        let mut line = format!("ok: {total_p} passed, 0 failed");
        if total_ig > 0 {
            line.push_str(&format!(", {total_ig} ignored"));
        }
        if total_filt > 0 {
            line.push_str(&format!(", {total_filt} filtered"));
        }
        if ok_suites.len() > 1 {
            let n = ok_suites.len();
            let named: Vec<String> = ok_suites
                .iter()
                .filter_map(|(lbl, p, _, _)| lbl.as_ref().map(|l| format!("{l} {p}")))
                .collect();
            if named.len() == ok_suites.len() && ok_suites.len() <= 6 {
                line.push_str(&format!(" ({n} suites) [{}]", named.join(", ")));
            } else if ok_suites.len() <= 6 {
                let counts: Vec<String> =
                    ok_suites.iter().map(|(_, p, _, _)| p.to_string()).collect();
                line.push_str(&format!(" ({n} suites) [{}]", counts.join(" + ")));
            } else {
                line.push_str(&format!(" ({n} suites)"));
            }
        }
        line.push('\n');
        out.push_str(&line);
    }

    if running_count > 0 && has_error_or_warning {
        out.push_str(&format!("(ran {running_count} target(s))\n"));
    }

    if !warnings.is_empty() {
        let mut warn_out = String::new();
        for (_sig, block, count) in warnings {
            if count > 1 {
                if let Some((first, rest)) = block.split_once('\n') {
                    warn_out.push_str(&format!("{first} (x{count})\n{rest}\n"));
                } else {
                    warn_out.push_str(&format!("{block} (x{count})\n"));
                }
            } else {
                warn_out.push_str(&block);
                warn_out.push('\n');
            }
            warn_out.push('\n');
        }
        warn_out.push_str(&out);
        out = warn_out;
    }

    collapse_blank_lines(&out)
}

/// Compacts `cargo fmt --check` (`Diff in <file>:<line>:`) into a per-file hunk summary.
/// Returns `None` when the input is not `rustfmt` check output.
fn compact_cargo_fmt(input: &str) -> Option<String> {
    if !input.lines().any(|l| {
        let Some(rest) = l.strip_prefix("Diff in ") else {
            return false;
        };
        let loc = rest.trim_end().trim_end_matches(':');
        matches!(
            loc.rsplit_once(':'),
            Some((p, n)) if !p.is_empty() && !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())
        )
    }) {
        return None;
    }
    let mut files: Vec<(String, Vec<String>)> = Vec::new();
    let mut total_hunks = 0usize;

    for raw_line in input.lines() {
        let line = raw_line.trim_end();
        let Some(rest) = line.strip_prefix("Diff in ") else {
            continue;
        };
        let loc = rest.trim_end_matches(':');
        let (path, line_no) = match loc.rsplit_once(':') {
            Some((p, n)) if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => (p, n),
            _ => (loc, ""),
        };
        total_hunks += 1;
        if let Some((_, lines)) = files.iter_mut().find(|(p, _)| p == path) {
            if !line_no.is_empty() {
                lines.push(line_no.to_string());
            }
        } else {
            let mut lines = Vec::new();
            if !line_no.is_empty() {
                lines.push(line_no.to_string());
            }
            files.push((path.to_string(), lines));
        }
    }

    if total_hunks == 0 {
        return None;
    }

    let mut out = format!(
        "cargo fmt --check: {} file(s), {} diff hunk(s) need formatting\n",
        files.len(),
        total_hunks
    );
    for (path, lines) in files {
        let short_lines = if lines.len() <= 8 {
            lines.join(", ")
        } else {
            format!("{}, +{} more", lines[..8].join(", "), lines.len() - 8)
        };
        let hunk_word = if lines.len() == 1 { "hunk" } else { "hunks" };
        if short_lines.is_empty() {
            out.push_str(&format!("  {path}\n"));
        } else {
            out.push_str(&format!(
                "  {path} ({} {hunk_word}, lines {short_lines})\n",
                lines.len()
            ));
        }
    }
    Some(out)
}

fn looks_like_cargo(input: &str) -> bool {
    const MARKERS: &[&str] = &[
        "Compiling ",
        "Checking ",
        "Downloading ",
        "Downloaded ",
        "Updating ",
        "Locking ",
        "Documenting ",
        "Finished ",
        "Fresh ",
        "Running ",
        "Doc-tests ",
        "running ",
        "test result: ",
        "error[E",
        "error: could not compile",
        "warning: ",
        "Blocking waiting for file lock",
    ];
    input.lines().take(80).any(|l| {
        let t = l.trim_start();
        MARKERS.iter().any(|m| t.starts_with(m))
    }) || input.contains("test result: ")
        || input.contains("error[E")
        || input.contains("Finished `")
        || input.contains("Finished dev ")
        || input.contains("Finished release ")
}

fn is_progress_noise(trimmed: &str) -> bool {
    trimmed.starts_with("Compiling ")
        || trimmed.starts_with("Checking ")
        || trimmed.starts_with("Downloading ")
        || trimmed.starts_with("Downloaded ")
        || trimmed.starts_with("Updating ")
        || trimmed.starts_with("Locking ")
        || trimmed.starts_with("Adding ")
        || trimmed.starts_with("Removing ")
        || trimmed.starts_with("Fresh ")
        || trimmed.starts_with("Documenting ")
        || trimmed.starts_with("Fetching ")
        || trimmed.starts_with("Blocking waiting for file lock")
        || trimmed.starts_with("Building [")
}

fn is_passing_test_line(trimmed: &str) -> bool {
    // Some tests print partial text without a trailing newline right before `test <name> ... ok`.
    (trimmed.starts_with("test ") || trimmed.contains(" test "))
        && (trimmed.ends_with(" ... ok")
            || trimmed.ends_with(" ... ignored")
            || trimmed.contains(" ... ignored, "))
}

fn is_cargo_running_header(trimmed: &str) -> bool {
    trimmed.starts_with("Doc-tests ")
        || (trimmed.starts_with("Running ")
            && (trimmed.contains("target/")
                || trimmed.contains("target\\")
                || trimmed.starts_with("Running unittests ")
                || trimmed.starts_with("Running tests/")
                || trimmed.starts_with("Running benches/")
                || trimmed.starts_with("Running `")))
}

/// Extracts a concise suite label (`lib`, `guide_examples`, `doc`) from a Cargo `Running` header.
fn extract_suite_label(trimmed: &str) -> Option<String> {
    if trimmed.starts_with("Doc-tests ") {
        return Some("doc".to_string());
    }
    let rest = trimmed.strip_prefix("Running ")?;
    let head = rest.split(" (").next().unwrap_or(rest).trim();
    if let Some(src) = head.strip_prefix("unittests ") {
        let name = src.rsplit('/').next().unwrap_or(src);
        let stem = name.strip_suffix(".rs").unwrap_or(name);
        return Some(stem.to_string());
    }
    if let Some(test_path) = head.strip_prefix("tests/") {
        let stem = test_path.strip_suffix(".rs").unwrap_or(test_path);
        return Some(stem.to_string());
    }
    if let Some(bench_path) = head.strip_prefix("benches/") {
        let stem = bench_path.strip_suffix(".rs").unwrap_or(bench_path);
        return Some(stem.to_string());
    }
    None
}

/// Parses `test result: ok. P passed; 0 failed; I ignored; ...; F filtered out` into `(P, I, F)`.
fn parse_ok_test_result(trimmed: &str) -> Option<(usize, usize, usize)> {
    let rest = trimmed.strip_prefix("test result: ok. ")?;
    let mut passed = 0usize;
    let mut ignored = 0usize;
    let mut filtered = 0usize;
    for part in rest.split(';') {
        let p = part.trim();
        if let Some(n) = p.strip_suffix(" passed") {
            passed = n.trim().parse().ok()?;
        } else if let Some(n) = p.strip_suffix(" ignored") {
            ignored = n.trim().parse().ok()?;
        } else if let Some(n) = p.strip_suffix(" filtered out") {
            filtered = n.trim().parse().ok()?;
        }
    }
    Some((passed, ignored, filtered))
}

fn is_error_header(trimmed: &str) -> bool {
    trimmed.starts_with("error[") || trimmed.starts_with("error:")
}

fn is_warning_summary(trimmed: &str) -> bool {
    trimmed.contains("generated ") && trimmed.contains("warning")
}

fn is_block_boundary(trimmed: &str) -> bool {
    trimmed.is_empty()
        || is_progress_noise(trimmed)
        || is_error_header(trimmed)
        || trimmed.starts_with("warning:")
        || trimmed.starts_with("Finished ")
        || trimmed.starts_with("Running ")
}
