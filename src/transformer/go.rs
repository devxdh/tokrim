//! Deep, accuracy-first compactor for Go CLI output (`go test`, `go build`, `go vet`, `go doc`).
//!
//! Preserves 100% of failing tests (with `FAIL <TestName>` placed *above* its logs for
//! unambiguous attribution), `t.Log` output for failures, panics, stack traces, exact
//! `file:line:col` build/`vet` errors, and accurate test/package counts.
//!
//! Optimizations:
//! - Buffers `=== RUN   <name>` blocks and drops passing/skipped blocks (including verbose `t.Log`).
//! - Emits `FAIL <TestName>` *before* failure log lines instead of Go's inverted trailing footer.
//! - Drops indented passing/skipped subtest lines (`--- PASS: TestFoo/sub`) inside failing parents.
//! - Drops redundant `# <module/pkg>` headers and shortens `FAIL\tmodule/pkg` to `FAIL <short>`.
//! - Omits redundant `FAIL <pkg> [build failed]` when concrete diagnostics for `<pkg>` are shown.
//! - Groups repeated identical `(file, message)` compiler/`vet` diagnostics into `file (xN, lines ...)`.
//! - Collapses `?   <pkg> [no test files]` and passing `ok\t<pkg>` rows into one trailing summary.

use crate::transformer::logs::strip_ansi;
use crate::transformer::{TransformContext, TransformResult, Transformer, collapse_blank_lines};

/// Compacts `go test`, `go build`, `go vet`, and `go doc` output.
pub struct GoTransformer;

impl Transformer for GoTransformer {
    fn transform(&self, input: &[u8], _ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(raw_text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        let text = strip_ansi(raw_text);
        let cleaned = compact_go(&text);
        let out = cleaned.into_bytes();
        let compacted = out.len() != input.len() || out.as_slice() != input;
        TransformResult {
            output: out,
            compacted,
        }
    }
}

struct DiagGroup {
    file: String,
    msg: String,
    raw_single: String,
    lines: Vec<String>,
}

struct FailedPkg {
    short: String,
    reason: Option<String>,
}

fn compact_go(input: &str) -> String {
    if !looks_like_go(input) {
        return input.to_string();
    }

    let mut out = String::with_capacity(input.len() / 2);
    let mut test_bufs: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    let mut test_order: Vec<String> = Vec::new();
    let mut active_test: Option<String> = None;
    let mut diags: Vec<DiagGroup> = Vec::new();
    let mut failed_pkg_rows: Vec<FailedPkg> = Vec::new();
    let mut passed_tests = 0usize;
    let mut failed_tests = 0usize;
    let mut skipped_tests = 0usize;
    let mut ok_pkgs = 0usize;
    let mut no_test_pkgs = 0usize;
    let mut failed_pkgs = 0usize;
    let mut saw_fail = false;

    for raw_line in input.lines() {
        let line = raw_line
            .trim_end_matches('\r')
            .rsplit('\r')
            .next()
            .unwrap_or("")
            .trim_end();
        let trimmed = line.trim();

        // Track per-test buffers across `=== RUN`, `=== PAUSE`, and `=== CONT` so
        // nested `t.Run` subtests and `t.Parallel()` never leak passing parent logs.
        if let Some(rest) = trimmed.strip_prefix("=== RUN ") {
            let name = rest.trim().to_string();
            if !test_bufs.contains_key(&name) {
                test_order.push(name.clone());
                test_bufs.insert(name.clone(), Vec::new());
            }
            active_test = Some(name);
            continue;
        }
        if trimmed.starts_with("=== PAUSE ") {
            active_test = None;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("=== CONT ") {
            let name = rest.trim().to_string();
            if !test_bufs.contains_key(&name) {
                test_order.push(name.clone());
                test_bufs.insert(name.clone(), Vec::new());
            }
            active_test = Some(name);
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("--- PASS:") {
            passed_tests += 1;
            let name = strip_duration_suffix(rest.trim());
            test_bufs.remove(name);
            if active_test.as_deref() == Some(name) {
                active_test = None;
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("--- SKIP:") {
            skipped_tests += 1;
            let name = strip_duration_suffix(rest.trim());
            test_bufs.remove(name);
            if active_test.as_deref() == Some(name) {
                active_test = None;
            }
            continue;
        }
        if trimmed.starts_with("--- FAIL:") {
            failed_tests += 1;
            saw_fail = true;
            // Why: emit `FAIL <TestName>` *above* its logs so agents attribute every log line
            // to the right failing test without reading backwards.
            let name = extract_fail_test_name(trimmed);
            out.push_str(&format!("FAIL {name}\n"));
            if let Some(buf) = test_bufs.remove(name) {
                for b in buf {
                    let bt = b.trim();
                    if bt.starts_with("=== RUN ")
                        || bt.starts_with("--- PASS:")
                        || bt.starts_with("--- SKIP:")
                    {
                        continue;
                    }
                    out.push_str(strip_fail_indent(&b));
                    out.push('\n');
                }
            }
            if active_test.as_deref() == Some(name) {
                active_test = None;
            }
            continue;
        }

        if !line.starts_with(' ') && !line.starts_with('\t') && is_pkg_boundary(trimmed) {
            // Flush any unfinished test buffers (e.g. panic without `--- FAIL:`).
            for name in test_order.drain(..) {
                if let Some(buf) = test_bufs.remove(&name)
                    && !buf.is_empty()
                {
                    for b in buf {
                        out.push_str(&b);
                        out.push('\n');
                    }
                }
            }
            active_test = None;
        } else if let Some(ref cur_name) = active_test
            && let Some(buf) = test_bufs.get_mut(cur_name)
        {
            buf.push(line.to_string());
            continue;
        }

        // Collapse non-verbose `?   pkg   [no test files]` rows.
        if trimmed.starts_with('?') && trimmed.contains("[no test files]") {
            no_test_pkgs += 1;
            continue;
        }

        // Collapse passing package rows (`ok  \tmodule/pkg\t0.005s`).
        if trimmed.starts_with("ok\t") || trimmed.starts_with("ok  ") {
            ok_pkgs += 1;
            continue;
        }

        // Drop redundant standalone `PASS` line.
        if trimmed == "PASS" {
            continue;
        }

        // Drop redundant `# module/path/pkg` headers (file paths appear on the next line).
        if trimmed.starts_with("# ") && !trimmed.contains('(') && !trimmed.contains(':') {
            continue;
        }

        // Defer `FAIL\tmodule/pkg\t0.004s` and `FAIL\tmodule/pkg [build failed]` so we can
        // shorten package paths and deduplicate build-failure lines covered by diagnostics.
        if trimmed.starts_with("FAIL\t") || trimmed.starts_with("FAIL  ") {
            failed_pkgs += 1;
            saw_fail = true;
            let rest = trimmed.strip_prefix("FAIL").unwrap_or(trimmed).trim_start();
            let before_tab = rest.split('\t').next().unwrap_or(rest).trim();
            let (pkg_path, reason) = if let Some((p, r)) = before_tab.split_once(" [") {
                (p.trim(), Some(format!("[{r}")))
            } else {
                (before_tab, None)
            };
            failed_pkg_rows.push(FailedPkg {
                short: short_pkg(pkg_path).to_string(),
                reason,
            });
            continue;
        }

        // Drop redundant trailing standalone `FAIL`.
        if trimmed == "FAIL" && saw_fail {
            continue;
        }

        // Group repeated identical compiler / `go vet` diagnostics (`file.go:10:5: msg`).
        if let Some((file, line_no, msg)) = parse_go_diag(trimmed) {
            saw_fail = true;
            if let Some(g) = diags.iter_mut().find(|g| g.file == file && g.msg == msg) {
                g.lines.push(line_no.to_string());
            } else {
                diags.push(DiagGroup {
                    file: file.to_string(),
                    msg: msg.to_string(),
                    raw_single: trimmed.to_string(),
                    lines: vec![line_no.to_string()],
                });
            }
            continue;
        }

        // Compact standalone non-verbose `--- FAIL: TestName (0.00s)` headers (already above logs).
        if trimmed.starts_with("--- FAIL:") {
            failed_tests += 1;
            saw_fail = true;
            let name = extract_fail_test_name(trimmed);
            out.push_str(&format!("FAIL {name}\n"));
            continue;
        }
        if let Some(stripped) = line.strip_prefix("    ") {
            out.push_str(stripped);
            out.push('\n');
            continue;
        }

        // Preserve all panics, stack traces, and unexpected output verbatim.
        out.push_str(line);
        out.push('\n');
    }

    for name in test_order {
        if let Some(buf) = test_bufs.remove(&name) {
            for b in buf {
                out.push_str(&b);
                out.push('\n');
            }
        }
    }

    // Flush failing package rows (omitting `[build failed]` / `[setup failed]` when concrete
    // diagnostics for that package are emitted right below).
    for pkg in &failed_pkg_rows {
        let covered_by_diag = pkg.reason.is_some()
            && diags.iter().any(|d| {
                d.file.starts_with(&format!("{}/", pkg.short))
                    || d.file.starts_with(&format!("{}\\", pkg.short))
                    || d.file == pkg.short
            });
        if covered_by_diag {
            continue;
        }
        match &pkg.reason {
            Some(reason) => out.push_str(&format!("FAIL {} {reason}\n", pkg.short)),
            None => out.push_str(&format!("FAIL {}\n", pkg.short)),
        }
    }

    // Flush grouped compiler / `go vet` diagnostics.
    // Single diagnostics keep exact `file:line:col: msg`; repeated ones group line numbers.
    for g in &diags {
        if g.lines.len() == 1 {
            out.push_str(&g.raw_single);
            out.push('\n');
        } else {
            let lines_str = if g.lines.len() <= 8 {
                g.lines.join(", ")
            } else {
                format!("{}, +{} more", g.lines[..8].join(", "), g.lines.len() - 8)
            };
            out.push_str(&format!(
                "{} (x{}, lines {lines_str}): {}\n",
                g.file,
                g.lines.len(),
                g.msg
            ));
        }
    }

    // Append one accurate summary line at the very end.
    let mut parts: Vec<String> = Vec::new();
    if passed_tests > 0 {
        parts.push(format!("{passed_tests} passed"));
    }
    if failed_tests > 0 {
        parts.push(format!("{failed_tests} failed"));
    }
    if skipped_tests > 0 {
        parts.push(format!("{skipped_tests} skipped"));
    }
    if ok_pkgs > 0 {
        let label = if ok_pkgs == 1 { "pkg" } else { "pkgs" };
        parts.push(format!("{ok_pkgs} {label} ok"));
    }
    if no_test_pkgs > 0 {
        parts.push(format!("{no_test_pkgs} no-test"));
    }
    if failed_pkgs > 0 {
        let label = if failed_pkgs == 1 { "pkg" } else { "pkgs" };
        parts.push(format!("{failed_pkgs} {label} failed"));
    }
    if !parts.is_empty() {
        let prefix = if saw_fail { "summary" } else { "ok" };
        out.push_str(&format!("{prefix}: {}\n", parts.join(", ")));
    }

    let collapsed = collapse_blank_lines(&out);
    if collapsed.trim().is_empty() {
        input.to_string()
    } else {
        collapsed
    }
}

fn is_pkg_boundary(trimmed: &str) -> bool {
    trimmed.starts_with("ok ")
        || trimmed.starts_with("ok\t")
        || trimmed.starts_with("FAIL\t")
        || trimmed == "PASS"
        || trimmed == "FAIL"
        || trimmed.starts_with("?   \t")
        || trimmed.starts_with("? \t")
}

fn strip_fail_indent(line: &str) -> &str {
    line.strip_prefix("    ").unwrap_or(line)
}

fn extract_fail_test_name(trimmed: &str) -> &str {
    let rest = trimmed
        .strip_prefix("--- FAIL:")
        .unwrap_or(trimmed)
        .trim_start();
    strip_duration_suffix(rest)
}

fn short_pkg(pkg_path: &str) -> &str {
    pkg_path
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(pkg_path)
}

fn strip_duration_suffix(trimmed: &str) -> &str {
    if let Some((head, tail)) = trimmed.rsplit_once(" (")
        && tail.ends_with("s)")
        && tail[..tail.len() - 2]
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.')
    {
        return head;
    }
    trimmed
}

/// Parses `path/file.go:12:5: message` into `(file, line, msg)`.
fn parse_go_diag(trimmed: &str) -> Option<(&str, &str, &str)> {
    let (loc, msg) = trimmed.split_once(": ")?;
    let mut parts = loc.rsplitn(3, ':');
    let col = parts.next()?;
    let line = parts.next()?;
    let file = parts.next()?;
    if !file.ends_with(".go")
        || line.is_empty()
        || col.is_empty()
        || !line.chars().all(|c| c.is_ascii_digit())
        || !col.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    Some((file, line, msg))
}

fn looks_like_go(input: &str) -> bool {
    input.contains("=== RUN ")
        || input.contains("--- PASS:")
        || input.contains("--- FAIL:")
        || input.contains("--- SKIP:")
        || input.contains("[no test files]")
        || input.contains("ok  \t")
        || input.contains("FAIL\t")
        || input.contains("[build failed]")
        || input.contains("[setup failed]")
        || input.lines().any(|l| parse_go_diag(l.trim()).is_some())
}
