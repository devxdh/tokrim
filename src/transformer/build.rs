//! Compactor for Java/Kotlin and C/C++ build and test runners:
//! - `mvn`/`mvnw` & `gradle`/`gradlew`: strips `Downloading from ...`, `Progress`, and
//!   `UP-TO-DATE` / `NO-SOURCE` / `FROM-CACHE` noise while preserving 100% of errors, failures,
//!   and `Tests run:` / `BUILD` summaries.
//! - `ctest`: drops `Start  N:` and passing rows while keeping 100% of failed tests, failure
//!   output blocks, and the `% tests passed` summary.
//! - `make` / `ninja`: drops `[N/M] Building/Linking ...` progress and compiler code gutters,
//!   groups repeated compiler warnings per `(file, message)`, and keeps 100% of errors/linker fails.

use crate::transformer::logs::strip_ansi;
use crate::transformer::{TransformContext, TransformResult, Transformer, collapse_blank_lines};

/// Compacts `mvn`, `gradle`, `ctest`, `make`, and `ninja` output.
pub struct BuildTransformer;

impl Transformer for BuildTransformer {
    fn transform(&self, input: &[u8], ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(raw_text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        let text = strip_ansi(raw_text);
        let cleaned = match ctx.tool {
            "ctest" => compact_ctest(&text),
            "make" | "ninja" => compact_make_ninja(&text),
            "mvn" | "mvnw" | "gradle" | "gradlew" => compact_jvm(&text),
            _ => text.into_owned(),
        };
        let out = cleaned.into_bytes();
        let compacted = out.len() != input.len() || out.as_slice() != input;
        TransformResult {
            output: out,
            compacted,
        }
    }
}

fn compact_ctest(input: &str) -> String {
    let mut out = String::with_capacity(input.len() / 4);
    let mut test_bufs: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    let mut current_id: Option<String> = None;
    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut saw_ctest = false;
    let mut in_failed_list = false;
    let mut saw_fail_summary = false;

    for raw in input.lines() {
        let line = raw
            .trim_end_matches('\r')
            .rsplit('\r')
            .next()
            .unwrap_or("")
            .trim_end();
        let trimmed = line.trim();

        if trimmed.is_empty() {
            continue;
        }

        // Skip redundant `The following tests FAILED:` list when we already printed each failure.
        if trimmed == "The following tests FAILED:" {
            saw_ctest = true;
            in_failed_list = true;
            continue;
        }
        if in_failed_list {
            if trimmed.starts_with("Errors while running CTest") {
                in_failed_list = false;
            }
            continue;
        }

        // Skip verbose CTest preamble boilerplate.
        if trimmed.starts_with("UpdateCTestConfiguration")
            || trimmed.starts_with("Test project ")
            || trimmed.starts_with("Constructing a list of tests")
            || trimmed.starts_with("Done constructing a list of tests")
            || trimmed.starts_with("Updating test list for fixtures")
            || trimmed.starts_with("Added ") && trimmed.contains("to meet fixture requirements")
            || trimmed.starts_with("Checking test dependency graph")
            || trimmed.starts_with("Total Test time ")
            || trimmed.starts_with("Errors while running CTest")
        {
            saw_ctest = true;
            continue;
        }

        // Drop duplicate native `% tests passed` summary line (replaced by compact `ctest:` footer).
        if trimmed.contains("% tests passed,") {
            saw_ctest = true;
            saw_fail_summary = true;
            continue;
        }

        // Start a new test block (verbose `test N` or standard `Start  N: name`).
        if let Some(rest) = trimmed.strip_prefix("test ")
            && !rest.is_empty()
            && rest.chars().all(|c| c.is_ascii_digit())
        {
            saw_ctest = true;
            current_id = Some(rest.to_string());
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("Start ")
            && let Some((id_part, _)) = rest.split_once(':')
        {
            saw_ctest = true;
            let id = id_part.trim();
            if !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) {
                current_id = Some(id.to_string());
            }
            continue;
        }

        // Result line: ` 1/26 Test  #1: pass_1 ......   Passed    0.00 sec`
        if trimmed.contains(" Test ")
            && trimmed.contains(" Passed ")
            && !trimmed.contains("***")
            && trimmed.ends_with(" sec")
        {
            saw_ctest = true;
            passed += 1;
            if let Some(id) = extract_ctest_test_id(trimmed) {
                test_bufs.remove(id);
            }
            continue;
        }
        if trimmed.contains(" Test ")
            && (trimmed.contains("Failed")
                || trimmed.contains("***Timeout")
                || trimmed.contains("***Exception")
                || trimmed.contains("***Bad command")
                || trimmed.contains("***Not Run"))
        {
            saw_ctest = true;
            failed += 1;
            out.push_str(&format_ctest_fail_header(trimmed));
            out.push('\n');
            let key = extract_ctest_test_id(trimmed)
                .map(str::to_string)
                .or_else(|| current_id.clone());
            if let Some(id) = key
                && let Some(buf) = test_bufs.remove(&id)
            {
                for b in buf {
                    let bt = b.trim();
                    // Drop verbose per-test metadata noise while preserving actual failure output.
                    if bt.contains(": Test command:")
                        || bt.contains(": Working Directory:")
                        || bt.contains(": Test timeout computed to be:")
                    {
                        continue;
                    }
                    out.push_str(&b);
                    out.push('\n');
                }
            }
            continue;
        }

        // Buffer per-test lines keyed by numeric prefix so parallel `ctest -V -jN` never clobbers.
        if let Some(prefix_id) = ctest_verbose_line_id(trimmed) {
            saw_ctest = true;
            test_bufs
                .entry(prefix_id.to_string())
                .or_default()
                .push(line.to_string());
            continue;
        }

        // Preserve any failure output lines emitted after `***Failed` (standard `--output-on-failure`).
        out.push_str(line);
        out.push('\n');
    }

    if !saw_ctest {
        return input.to_string();
    }

    if passed > 0 || failed > 0 || saw_fail_summary {
        out.push_str(&format!("ctest: {passed} passed, {failed} failed\n"));
    }
    collapse_blank_lines(&out)
}

fn ctest_verbose_line_id(trimmed: &str) -> Option<&str> {
    let (prefix, _) = trimmed.split_once(": ")?;
    (!prefix.is_empty() && prefix.bytes().all(|b| b.is_ascii_digit())).then_some(prefix)
}

fn extract_ctest_test_id(trimmed: &str) -> Option<&str> {
    let (_, rest) = trimmed.split_once("Test ")?;
    let (id_part, _) = rest.split_once(':')?;
    let id = id_part.trim().trim_start_matches('#');
    (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

/// Converts `26/26 Test #26: fail_case ........................***Failed    0.00 sec`
/// (and `***Timeout`, `***Exception: SegFault`, etc.) into a concise `FAIL #26 ...` line.
fn format_ctest_fail_header(trimmed: &str) -> String {
    if let Some((_, rest)) = trimmed.split_once("Test ")
        && let Some((id_part, after_id)) = rest.split_once(':')
    {
        let id = id_part.trim();
        let after_trim = after_id.trim();
        let name = after_trim
            .split("...")
            .next()
            .unwrap_or(after_trim)
            .split_whitespace()
            .next()
            .unwrap_or(after_trim);
        if let Some((_, tail)) = after_trim.split_once("***") {
            let reason = tail.trim();
            if let Some(dur) = reason.strip_prefix("Failed").map(str::trim) {
                return if dur.is_empty() {
                    format!("FAIL {id} {name}")
                } else {
                    format!("FAIL {id} {name} ({dur})")
                };
            }
            if !reason.is_empty() {
                return format!("FAIL {id} {name} [{reason}]");
            }
        }
        return format!("FAIL {id} {name}");
    }
    trimmed.to_string()
}

struct CompilerWarn {
    file: String,
    msg: String,
    raw_single: String,
    lines: Vec<String>,
}

fn compact_make_ninja(input: &str) -> String {
    let mut out = String::with_capacity(input.len() / 2);
    let mut warns: Vec<CompilerWarn> = Vec::new();
    let mut steps = 0usize;
    let mut cargo_steps = 0usize;
    let mut passed_subtests = 0usize;
    let mut skipped_subtests = 0usize;
    let mut skip_snippet = false;
    let mut pending_compile: Option<String> = None;

    for raw in input.lines() {
        let line = raw
            .trim_end_matches('\r')
            .rsplit('\r')
            .next()
            .unwrap_or("")
            .trim_end();
        let trimmed = line.trim();

        if trimmed.is_empty() {
            skip_snippet = false;
            continue;
        }

        // Collapse nested passing/ignored/skipped subtests even when other tests fail;
        // failure blocks, `FAILED`, `ERROR`, `panicked at`, and summaries are always preserved.
        if (trimmed.starts_with("test ") || trimmed.starts_with("test_"))
            && trimmed.ends_with(" ... ok")
        {
            passed_subtests += 1;
            continue;
        }
        if (trimmed.starts_with("test ")
            && (trimmed.ends_with(" ... ignored") || trimmed.contains(" ... ignored, ")))
            || (trimmed.starts_with("test_") && trimmed.contains(" ... skipped"))
        {
            skipped_subtests += 1;
            continue;
        }
        // Drop empty `test result: ok. 0 passed; 0 failed; 0 ignored;` cargo suite noise.
        if trimmed.starts_with("test result: ok. 0 passed; 0 failed; 0 ignored;") {
            cargo_steps += 1;
            continue;
        }

        // Skip GCC/Clang source-code snippet & caret lines right after a grouped warning.
        if skip_snippet && (trimmed.contains(" | ") || trimmed.starts_with('|')) {
            continue;
        }
        skip_snippet = false;

        // Collapse Ninja `[N/M] Building ...` / `Linking ...` progress lines.
        if is_ninja_progress(trimmed) {
            steps += 1;
            continue;
        }

        // Drop `Entering/Leaving directory` and `Nothing to be done` boilerplate (incl. `make[N]:`).
        let unprefixed = strip_make_prefix(trimmed);
        if unprefixed.starts_with("ninja: Entering directory")
            || unprefixed.starts_with("ninja: Leaving directory")
            || unprefixed.contains("Entering directory '")
            || unprefixed.contains("Leaving directory '")
            || unprefixed.starts_with("Nothing to be done for '")
            || unprefixed.ends_with(" is up to date.")
        {
            if let Some(_cmd) = pending_compile.take() {
                steps += 1;
            }
            continue;
        }

        // Collapse nested `cargo` progress lines inside `make build` / `make test` / `make check`.
        if is_cargo_progress_line(trimmed) {
            cargo_steps += 1;
            continue;
        }

        // Drop redundant `In function '...'` headers when warnings are grouped.
        if trimmed.contains(": In function ") {
            continue;
        }

        // Buffer C/C++ compile/link commands: count as collapsed on success, or flush verbatim
        // right before an error/failure so the agent keeps exact failing compiler flags.
        if is_cc_compile_cmd(trimmed) {
            if pending_compile.is_some() {
                steps += 1;
            }
            pending_compile = Some(line.to_string());
            continue;
        }

        // Group repeated compiler warnings (`file.c:2:34: warning: msg`).
        if let Some((file, line_no, msg)) = parse_cc_warning(trimmed) {
            skip_snippet = true;
            if pending_compile.is_some() {
                pending_compile = None;
                steps += 1;
            }
            if let Some(w) = warns.iter_mut().find(|w| w.file == file && w.msg == msg) {
                w.lines.push(line_no.to_string());
            } else {
                warns.push(CompilerWarn {
                    file: file.to_string(),
                    msg: msg.to_string(),
                    raw_single: trimmed.to_string(),
                    lines: vec![line_no.to_string()],
                });
            }
            continue;
        }

        if let Some(cmd_line) = pending_compile.take() {
            if is_build_error_line(trimmed) {
                out.push_str(&cmd_line);
                out.push('\n');
            } else {
                steps += 1;
            }
        }

        // Always keep errors, linker failures, summaries, and unexpected lines verbatim.
        out.push_str(line);
        out.push('\n');
    }

    if pending_compile.is_some() {
        steps += 1;
    }

    for w in &warns {
        if w.lines.len() == 1 {
            out.push_str(&w.raw_single);
            out.push('\n');
        } else {
            let lines_str = if w.lines.len() <= 8 {
                w.lines.join(", ")
            } else {
                format!("{}, +{} more", w.lines[..8].join(", "), w.lines.len() - 8)
            };
            out.push_str(&format!(
                "{} (x{}, lines {lines_str}): warning: {}\n",
                w.file,
                w.lines.len(),
                w.msg
            ));
        }
    }

    if passed_subtests > 0 || skipped_subtests > 0 {
        if skipped_subtests > 0 {
            out.push_str(&format!(
                "({passed_subtests} passing, {skipped_subtests} skipped tests hidden)\n"
            ));
        } else {
            out.push_str(&format!("({passed_subtests} passing tests hidden)\n"));
        }
    }
    let total_steps = steps + cargo_steps;
    if total_steps > 0 {
        out.push_str(&format!("({total_steps} build steps)\n"));
    }

    let collapsed = collapse_blank_lines(&out);
    if collapsed.trim().is_empty() {
        input.to_string()
    } else {
        collapsed
    }
}

/// Strips a leading `make: ` or `make[N]: ` prefix when checking directory/noop messages.
fn strip_make_prefix(trimmed: &str) -> &str {
    let Some(rest) = trimmed.strip_prefix("make") else {
        return trimmed;
    };
    if let Some(after) = rest.strip_prefix(": ") {
        return after;
    }
    if let Some(inner) = rest.strip_prefix('[')
        && let Some((num, after)) = inner.split_once("]: ")
        && !num.is_empty()
        && num.bytes().all(|b| b.is_ascii_digit())
    {
        return after;
    }
    trimmed
}

fn is_cargo_progress_line(trimmed: &str) -> bool {
    trimmed.starts_with("Compiling ")
        || trimmed.starts_with("Checking ")
        || trimmed.starts_with("Fresh ")
        || trimmed.starts_with("Downloading ")
        || trimmed.starts_with("Downloaded ")
        || trimmed.starts_with("Updating ")
        || trimmed.starts_with("Locking ")
        || trimmed.starts_with("Documenting ")
        || trimmed.starts_with("Fetching ")
        || trimmed.starts_with("Blocking waiting for file lock")
        || (trimmed.starts_with("Running ") && trimmed.contains("target/"))
        || (trimmed.starts_with("running ") && trimmed.ends_with(" tests"))
        || trimmed == "running 1 test"
}

fn is_cc_compile_cmd(trimmed: &str) -> bool {
    if trimmed.starts_with("libtool: compile:") || trimmed.starts_with("libtool: link:") {
        return true;
    }
    let mut parts = trimmed.split_whitespace();
    let Some(first) = parts.next() else {
        return false;
    };
    let bin_raw = first.rsplit(['/', '\\']).next().unwrap_or(first);
    let bin = bin_raw
        .strip_suffix(".exe")
        .or_else(|| bin_raw.strip_suffix(".EXE"))
        .unwrap_or(bin_raw);
    if matches!(
        bin,
        "gcc" | "cc" | "g++" | "c++" | "clang" | "clang++" | "ccache"
    ) {
        return trimmed.contains(" -c ") || trimmed.contains(" -o ");
    }
    if bin == "ar" {
        return parts.next().is_some_and(|f| f.contains('r'));
    }
    false
}

fn is_build_error_line(trimmed: &str) -> bool {
    let low = trimmed.to_ascii_lowercase();
    low.contains("error:")
        || low.contains("fatal error:")
        || low.contains("undefined reference")
        || low.contains("ld returned")
        || low.contains("collect2: error")
        || trimmed.contains(": *** [")
        || trimmed.contains(": *** ")
}

fn is_ninja_progress(trimmed: &str) -> bool {
    if !trimmed.starts_with('[') {
        return false;
    }
    let Some((bracket, rest)) = trimmed[1..].split_once(']') else {
        return false;
    };
    let Some((cur, total)) = bracket.split_once('/') else {
        return false;
    };
    !cur.is_empty()
        && !total.is_empty()
        && cur.bytes().all(|b| b.is_ascii_digit())
        && total.bytes().all(|b| b.is_ascii_digit())
        && rest.starts_with(' ')
}

/// Parses GCC/Clang `file.c:2:34: warning: msg` into `(file, line, msg)`.
fn parse_cc_warning(trimmed: &str) -> Option<(&str, &str, &str)> {
    let (loc, msg) = trimmed.split_once(": warning: ")?;
    let mut parts = loc.rsplitn(3, ':');
    let col = parts.next()?;
    let line = parts.next()?;
    let file = parts.next()?;
    if file.is_empty()
        || line.is_empty()
        || col.is_empty()
        || !line.chars().all(|c| c.is_ascii_digit())
        || !col.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    Some((file, line, msg))
}

fn compact_jvm(input: &str) -> String {
    let mut out = String::with_capacity(input.len() / 2);
    let mut skipped_downloads = 0usize;
    let mut skipped_tasks = 0usize;

    for raw in input.lines() {
        let line = raw
            .trim_end_matches('\r')
            .rsplit('\r')
            .next()
            .unwrap_or("")
            .trim_end();
        let trimmed = line.trim();

        if trimmed.is_empty() {
            continue;
        }

        // Maven / Gradle download & progress noise.
        if trimmed.starts_with("Downloading from ")
            || trimmed.starts_with("Downloaded from ")
            || trimmed.starts_with("Progress (")
            || trimmed.starts_with("[INFO] Downloading ")
            || trimmed.starts_with("[INFO] Downloaded ")
        {
            skipped_downloads += 1;
            continue;
        }

        // Gradle unchanged or skipped tasks.
        if trimmed.starts_with("> Task ")
            && (trimmed.ends_with(" UP-TO-DATE")
                || trimmed.ends_with(" NO-SOURCE")
                || trimmed.ends_with(" FROM-CACHE")
                || trimmed.ends_with(" SKIPPED"))
        {
            skipped_tasks += 1;
            continue;
        }

        // Maven decorative horizontal rule lines (`[INFO] -------`).
        if let Some(rest) = trimmed.strip_prefix("[INFO] ")
            && rest.len() >= 10
            && rest.bytes().all(|b| b == b'-')
        {
            continue;
        }

        // Preserve all errors, failures, test counts, and build summaries.
        out.push_str(line);
        out.push('\n');
    }

    if skipped_downloads > 0 || skipped_tasks > 0 {
        let mut notes = Vec::new();
        if skipped_downloads > 0 {
            notes.push(format!("{skipped_downloads} download lines omitted"));
        }
        if skipped_tasks > 0 {
            notes.push(format!("{skipped_tasks} cached/up-to-date tasks omitted"));
        }
        out.push_str(&format!("({})\n", notes.join(", ")));
    }

    let collapsed = collapse_blank_lines(&out);
    if collapsed.trim().is_empty() {
        input.to_string()
    } else {
        collapsed
    }
}
