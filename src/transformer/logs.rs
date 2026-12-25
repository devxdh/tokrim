//! Compacts CI logs from `gh run view --log` and `tkr pipe --log`.
//!
//! Processes logs line by line: resolves `\r` progress-bar overwrites, strips ANSI escape
//! codes and RFC3339 timestamps, groups `<job>\t<step>\t` prefixes into `=== job / step ===`
//! headers, and collapses consecutive duplicate lines into `(xN)` counts.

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
                no_ansi = elided;
            }

            // `gh run view --log` prepends `<job>\t<step>\t` to every single line.
            // We emit `[job / step]` once per transition instead of repeating it thousands of times.
            let (scope, rest) = if ctx.tool == "gh" || looks_like_gh_log_line(&no_ansi) {
                split_gh_log_prefix(&no_ansi)
            } else {
                (None, no_ansi.as_str())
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

        let compacted = out.len() != input.len() || out.as_bytes() != input;
        TransformResult {
            output: out.into_bytes(),
            compacted,
        }
    }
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
pub(crate) fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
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
                i = (i + 3).min(bytes.len());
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
    out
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
