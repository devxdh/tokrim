//! Compacts CI logs from `gh run view --log` and `tkr pipe --log`.
//!
//! Processes logs line by line: resolves `\r` progress-bar overwrites, strips ANSI escape
//! codes and RFC3339 timestamps, groups `<job>\t<step>\t` prefixes into `=== job / step ===`
//! headers, and collapses consecutive duplicate lines into `(xN)` counts.

use std::borrow::Cow;

use crate::transformer::{TransformContext, TransformResult, Transformer};

/// Compacts CI logs (e.g., `gh run view --log` / `--log-failed`) by removing
/// repetitive job/step prefixes, ANSI color codes, RFC3339 timestamps, and
/// consecutive duplicate lines while keeping error traces intact.
pub struct LogsTransformer;

impl Transformer for LogsTransformer {
    fn transform(&self, input: &[u8], ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(raw_text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };
        let text = super::redact::redact_secrets(raw_text);

        let mut out = String::with_capacity(text.len());
        let mut prev_line: Option<String> = None;
        let mut repeat_count: usize = 0;
        let mut current_scope: Option<(String, String)> = None;

        for raw_line in text.lines() {
            // `\r` overwrites (e.g. download progress bars) only leave the final state visible;
            // trim trailing `\r` first so `"Error: ...\r\r\n"` isn't erased to `""`.
            let stripped_eol = raw_line.trim_end_matches('\r');
            let no_cr = stripped_eol.rsplit('\r').next().unwrap_or(stripped_eol);
            let mut no_ansi = strip_ansi(no_cr);
            if no_ansi.len() >= super::base64::MIN_RUN
                && let std::borrow::Cow::Owned(elided) = super::base64::elide(&no_ansi)
            {
                no_ansi = Cow::Owned(elided);
            }

            // `gh run view --log` prepends `<job>\t<step>\t` to every single line.
            // We emit `[job / step]` once per transition instead of repeating it thousands of times.
            let (scope, rest) = if ctx.tool == "gh" || looks_like_gh_log_line(&no_ansi) {
                split_gh_log_prefix(&no_ansi)
            } else {
                (None, no_ansi.as_ref())
            };
            let rest = rest.trim_start_matches('\u{feff}');
            let no_ts = strip_iso_timestamp(rest);
            let trimmed = no_ts.trim_end();

            if trimmed == "##[endgroup]" {
                continue;
            }
            if let Some(group_label) = trimmed.strip_prefix("##[group]") {
                // Keep `Run <cmd>` labels so multi-command CI steps preserve which command failed.
                if group_label.starts_with("Run ") {
                    if let Some(prev) = prev_line.take() {
                        flush_line(&mut out, &prev, repeat_count);
                        repeat_count = 0;
                    }
                    out.push_str(group_label);
                    out.push('\n');
                }
                continue;
            }

            if let Some((job, step)) = scope {
                let next_scope = (job.to_string(), step.to_string());
                if current_scope.as_ref() != Some(&next_scope) {
                    if let Some(prev) = prev_line.take() {
                        flush_line(&mut out, &prev, repeat_count);
                        repeat_count = 0;
                    }
                    out.push_str(&format!("\n=== {} / {} ===\n", job, step));
                    current_scope = Some(next_scope);
                }
            }

            if let Some(prev) = &prev_line {
                if prev == trimmed && !trimmed.is_empty() {
                    repeat_count += 1;
                    continue;
                } else {
                    flush_line(&mut out, prev, repeat_count);
                    repeat_count = 0;
                }
            }
            prev_line = Some(trimmed.to_string());
        }

        if let Some(prev) = &prev_line {
            flush_line(&mut out, prev, repeat_count);
        }

        // Second pass on normalized lines: fold vendor/stdlib stack frames and collapse
        // consecutive Drain-lite template-matching non-error progress lines.
        let out = fold_frames_and_templates(&out);

        let compacted = out.len() != input.len() || out.as_bytes() != input;
        TransformResult {
            output: out.into_bytes(),
            compacted,
        }
    }
}

/// Folds runs of `>= 3` consecutive vendor/stdlib stack frames and collapses runs of
/// `>= 4` consecutive non-error lines matching the same numeric/UUID template skeleton.
fn fold_frames_and_templates(input: &str) -> String {
    let lines: Vec<&str> = input.lines().collect();
    if lines.len() < 4 {
        return input.to_string();
    }

    // Pass A: fold consecutive external/framework stack frames (>= 3 frames).
    let mut after_frames: Vec<String> = Vec::with_capacity(lines.len());
    let mut i = 0usize;
    while i < lines.len() {
        if is_vendor_stack_frame(lines[i]) {
            let start = i;
            while i < lines.len()
                && (is_vendor_stack_frame(lines[i]) || is_python_frame_code_line(&lines, i))
            {
                i += 1;
            }
            let frame_lines = i - start;
            if frame_lines >= 3 {
                after_frames.push(format!(
                    "  [... {frame_lines} internal/vendor frame lines folded]"
                ));
            } else {
                for l in &lines[start..i] {
                    after_frames.push((*l).to_string());
                }
            }
            continue;
        }
        after_frames.push(lines[i].to_string());
        i += 1;
    }

    // Pass B: Drain-lite consecutive template dedup (>= 4 similar non-error lines).
    let mut out = String::with_capacity(input.len());
    let mut idx = 0usize;
    while idx < after_frames.len() {
        let line = &after_frames[idx];
        if !is_template_collapsible(line) {
            out.push_str(line);
            out.push('\n');
            idx += 1;
            continue;
        }
        let tmpl = log_template_skeleton(line);
        let mut end = idx + 1;
        while end < after_frames.len()
            && is_template_collapsible(&after_frames[end])
            && log_template_skeleton(&after_frames[end]) == tmpl
        {
            end += 1;
        }
        let run_len = end - idx;
        if run_len >= 4 {
            out.push_str(&after_frames[idx]);
            out.push('\n');
            out.push_str(&format!("  [... {} similar lines]\n", run_len - 2));
            out.push_str(&after_frames[end - 1]);
            out.push('\n');
        } else {
            for l in &after_frames[idx..end] {
                out.push_str(l);
                out.push('\n');
            }
        }
        idx = end;
    }

    if !input.ends_with('\n') && out.ends_with('\n') {
        out.pop();
    }
    out
}

fn is_vendor_stack_frame(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() {
        return false;
    }
    // JS/TS Node/bundler frames
    if t.starts_with("at ")
        && (t.contains("node_modules/")
            || t.contains("node_modules\\")
            || t.contains("node:internal/")
            || t.contains("(internal/"))
    {
        return true;
    }
    // Python stdlib / site-packages frames
    if t.starts_with("File \"")
        && (t.contains("site-packages/")
            || t.contains("site-packages\\")
            || t.contains("/usr/lib/python")
            || t.contains("File \"<frozen "))
    {
        return true;
    }
    // Rust stdlib / cargo registry backtrace frames
    if (t.starts_with("at /rustc/")
        || t.contains("/.cargo/registry/")
        || t.contains("\\.cargo\\registry\\")
        || t.contains("std::panicking::")
        || t.contains("core::ops::function::")
        || t.contains("test::__rust_begin_short_backtrace"))
        && !t.contains("panicked at")
    {
        return true;
    }
    // Go stdlib / mod cache frames
    t.contains("/usr/local/go/src/")
        || t.contains("/go/pkg/mod/")
        || t.contains("\\go\\pkg\\mod\\")
        || t.starts_with("testing.tRunner(")
}

/// Keeps the indented source-code preview line immediately after a folded Python `File "..."` line
/// grouped with its vendor frame.
fn is_python_frame_code_line(lines: &[&str], idx: usize) -> bool {
    idx > 0
        && lines[idx].starts_with("    ")
        && !lines[idx].trim_start().starts_with("File \"")
        && lines[idx - 1].trim_start().starts_with("File \"")
        && is_vendor_stack_frame(lines[idx - 1])
}

/// Returns true only for ordinary non-error log lines safe to collapse via template matching.
fn is_template_collapsible(line: &str) -> bool {
    let t = line.trim();
    if t.len() < 12
        || t.starts_with("===")
        || t.starts_with("Run ")
        || line.starts_with("  [...")
        || t.starts_with("[...")
        || t.starts_with("+++")
        || t.starts_with("---")
        || t.starts_with("@@")
    {
        return false;
    }
    // Require at least one digit so static prose or distinct text lines aren't grouped.
    if !t.bytes().any(|b| b.is_ascii_digit()) {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    ![
        "error",
        "warn",
        "fail",
        "panic",
        "exception",
        "traceback",
        "fatal",
        "assert",
        "exit code",
        "timeout",
        "killed",
        "oom",
        "denied",
        "refused",
        "crash",
        "abort",
        "segfault",
        "unauthorized",
        "forbidden",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

/// Masks digits, hex literals, and durations into `<#>` to detect Drain-lite log templates.
/// Keeps 3-digit HTTP `4xx`/`5xx` status codes unmasked so failures are never folded into `200` runs.
fn log_template_skeleton(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'0' && matches!(bytes.get(i + 1), Some(b'x' | b'X')) {
            i += 2;
            while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                i += 1;
            }
            out.push_str("<#>");
            continue;
        }
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_digit()
                    || bytes[i] == b'.'
                    || (bytes[i] == b'-' && bytes.get(i + 1).is_some_and(u8::is_ascii_hexdigit)))
            {
                i += 1;
            }
            let prev_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
            let next_ok = i == bytes.len() || !bytes[i].is_ascii_alphanumeric();
            if prev_ok
                && next_ok
                && i - start == 3
                && matches!(bytes[start], b'4' | b'5')
                && bytes[start + 1].is_ascii_digit()
                && bytes[start + 2].is_ascii_digit()
            {
                out.push_str(&line[start..i]);
                continue;
            }
            // Also fold trailing duration units (`ms`, `us`, `ns`, `s`).
            if bytes[i..].starts_with(b"ms")
                || bytes[i..].starts_with(b"us")
                || bytes[i..].starts_with(b"ns")
            {
                i += 2;
            } else if bytes.get(i) == Some(&b's')
                && !bytes.get(i + 1).is_some_and(u8::is_ascii_alphabetic)
            {
                i += 1;
            }
            out.push_str("<#>");
            continue;
        }
        let ch = line[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Returns true when a tabbed line has non-empty job/step fields followed by an RFC3339 timestamp.
fn looks_like_gh_log_line(line: &str) -> bool {
    if let Some((job, after_job)) = line.split_once('\t')
        && let Some((step, rest)) = after_job.split_once('\t')
    {
        return !job.trim().is_empty()
            && !step.trim().is_empty()
            && starts_with_rfc3339_timestamp(rest.trim_start_matches('\u{feff}'));
    }
    false
}

/// Splits a `gh run view --log` line into `((job, step), rest)` on its first two tabs.
fn split_gh_log_prefix(line: &str) -> (Option<(&str, &str)>, &str) {
    if let Some((job, after_job)) = line.split_once('\t')
        && let Some((step, rest)) = after_job.split_once('\t')
    {
        return (Some((job, step)), rest);
    }
    (None, line)
}

/// Writes a buffered line and appends `(xN)` when consecutive duplicates were collapsed.
fn flush_line(out: &mut String, line: &str, repeat_count: usize) {
    out.push_str(line);
    if repeat_count > 0 {
        out.push_str(&format!(" (x{})", repeat_count + 1));
    }
    out.push('\n');
}

/// Strips ANSI CSI (`\x1b[...`) and OSC (`\x1b]...\x07` / `\x1b]...\x1b\\`) escape sequences.
/// Returns `Cow::Borrowed` without allocating when no ESC byte is present.
pub(crate) fn strip_ansi(input: &str) -> Cow<'_, str> {
    let bytes = input.as_bytes();
    let Some(first_esc) = memchr::memchr(0x1b, bytes) else {
        return Cow::Borrowed(input);
    };
    let mut out = String::with_capacity(input.len());
    out.push_str(&input[..first_esc]);
    let mut i = first_esc;
    while i < bytes.len() {
        if bytes[i] == 0x1b && i + 1 < bytes.len() {
            if bytes[i + 1] == b'[' {
                i += 2;
                while i < bytes.len() && !(0x40..=0x7e).contains(&bytes[i]) {
                    i += 1;
                }
                if i < bytes.len() {
                    i += 1;
                }
                continue;
            }
            if bytes[i + 1] == b'(' || bytes[i + 1] == b')' {
                i += 2;
                if i < bytes.len() {
                    // Advance by a full UTF-8 character so malformed `\x1b(é` never lands mid-char.
                    i += input[i..].chars().next().map_or(0, char::len_utf8);
                }
                continue;
            }
            if bytes[i + 1] == b']' {
                i += 2;
                while i < bytes.len() {
                    if bytes[i] == 0x07 {
                        i += 1;
                        break;
                    }
                    if bytes[i] == 0x1b && i + 1 < bytes.len() && bytes[i + 1] == b'\\' {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    Cow::Owned(out)
}

/// Returns true when `line` begins with an RFC3339 timestamp (`YYYY-MM-DDTHH:MM:SS...`).
pub(crate) fn starts_with_rfc3339_timestamp(line: &str) -> bool {
    let b = line.as_bytes();
    b.len() >= 20
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && b[0..4].iter().all(u8::is_ascii_digit)
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[8..10].iter().all(u8::is_ascii_digit)
        && b[11..13].iter().all(u8::is_ascii_digit)
        && b[14..16].iter().all(u8::is_ascii_digit)
        && b[17..19].iter().all(u8::is_ascii_digit)
}

/// Strips leading GitHub Actions / RFC3339 timestamps like `2026-12-10T12:00:01.1000000Z `
/// or `2026-12-20T09:15:00+01:00 `, without scanning past the timezone suffix into the message.
fn strip_iso_timestamp(line: &str) -> &str {
    if !starts_with_rfc3339_timestamp(line) {
        return line;
    }

    let b = line.as_bytes();
    let mut pos = 19;

    if b.get(pos) == Some(&b'.') {
        pos += 1;
        let frac_start = pos;
        while b.get(pos).is_some_and(u8::is_ascii_digit) {
            pos += 1;
        }
        if pos == frac_start {
            return line;
        }
    }

    match b.get(pos) {
        Some(b'Z' | b'z') => pos += 1,
        Some(b'+' | b'-') => {
            let tail = &b[pos + 1..];
            if tail.len() >= 5
                && tail[0..2].iter().all(u8::is_ascii_digit)
                && tail[2] == b':'
                && tail[3..5].iter().all(u8::is_ascii_digit)
            {
                pos += 6;
            } else if tail.len() >= 4 && tail[0..4].iter().all(u8::is_ascii_digit) {
                pos += 5;
            } else {
                return line;
            }
        }
        _ => return line,
    }

    line[pos..].strip_prefix(' ').unwrap_or(&line[pos..])
}
