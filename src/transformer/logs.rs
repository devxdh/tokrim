use crate::transformer::{TransformContext, TransformResult, Transformer};

/// Compacts CI logs (e.g., `gh run view --log` / `--log-failed`) by removing
/// repetitive job/step prefixes, ANSI color codes, RFC3339 timestamps, and
/// consecutive duplicate lines while keeping error traces intact.
pub struct LogsTransformer;

impl Transformer for LogsTransformer {
    fn transform(&self, input: &[u8], _ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        let mut out = String::with_capacity(text.len());
        let mut prev_line: Option<String> = None;
        let mut repeat_count: usize = 0;
        let mut current_scope: Option<(String, String)> = None;

        for raw_line in text.lines() {
            // `\r` overwrites (e.g. download progress bars) only leave the final state visible.
            let no_cr = raw_line.rsplit('\r').next().unwrap_or(raw_line);
            let no_ansi = strip_ansi(no_cr);

            // `gh run view --log` prepends `<job>\t<step>\t` to every single line.
            // We emit `[job / step]` once per transition instead of repeating it thousands of times.
            let (scope, rest) = split_gh_log_prefix(&no_ansi);
            let rest = rest.trim_start_matches('\u{feff}');
            let no_ts = strip_iso_timestamp(rest);
            let trimmed = no_ts.trim_end();

            if trimmed.starts_with("##[group]") || trimmed == "##[endgroup]" {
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

fn split_gh_log_prefix(line: &str) -> (Option<(&str, &str)>, &str) {
    if let Some((job, after_job)) = line.split_once('\t')
        && let Some((step, rest)) = after_job.split_once('\t')
    {
        return (Some((job, step)), rest);
    }
    (None, line)
}

fn flush_line(out: &mut String, line: &str, repeat_count: usize) {
    out.push_str(line);
    if repeat_count > 0 {
        out.push_str(&format!(" (x{})", repeat_count + 1));
    }
    out.push('\n');
}

/// Strips ANSI CSI (`\x1b[...`) and OSC (`\x1b]...\x07` / `\x1b]...\x1b\\`) escape sequences.
fn strip_ansi(input: &str) -> String {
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

/// Strips leading GitHub Actions / RFC3339 timestamps like `2026-12-10T12:00:01.1000000Z `.
fn strip_iso_timestamp(line: &str) -> &str {
    let b = line.as_bytes();
    if b.len() >= 20
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && b[0..4].iter().all(|c| c.is_ascii_digit())
        && let Some(z_pos) = line[19..].find('Z')
    {
        let after_z = 19 + z_pos + 1;
        return line[after_z..]
            .strip_prefix(' ')
            .unwrap_or(&line[after_z..]);
    }
    line
}
