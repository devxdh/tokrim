//! Compacts JavaScript/TypeScript diagnostic tool output (`tsc`, `eslint`, `biome`, `prettier --check`)
//! while preserving every file path, `line:col`, error/rule code, diagnostic message, fix hint, and count.
//!
//! Strips ANSI escapes, `\r` progress overwrites, redundant `tsc` type-expansion repeats, `eslint`
//! spacing noise, `biome` decorative borders, and `prettier --check` progress lines.

use crate::transformer::logs::strip_ansi;
use crate::transformer::{TransformContext, TransformResult, Transformer, collapse_blank_lines};

/// Compacts `tsc`, `eslint`, `biome`, and `prettier --check` diagnostics.
pub struct JsDiagTransformer;

impl Transformer for JsDiagTransformer {
    fn transform(&self, input: &[u8], ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(raw_text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        let text = strip_ansi(raw_text);
        let cleaned = match ctx.tool {
            "tsc" => compact_tsc(&text),
            "eslint" => compact_eslint(&text),
            "biome" => compact_biome(&text),
            "prettier" => compact_prettier(&text),
            _ => compact_auto(&text),
        };
        let out = cleaned.into_bytes();
        let compacted = out.len() != input.len() || out.as_slice() != input;
        TransformResult {
            output: out,
            compacted,
        }
    }
}

fn compact_auto(input: &str) -> String {
    if input.contains(": error TS") || input.contains(" - error TS") {
        return compact_tsc(input);
    }
    if input.contains("Checking formatting...") || input.contains("[warn] ") {
        return compact_prettier(input);
    }
    if input.contains("Checked ") && input.contains(" file") {
        return compact_biome(input);
    }
    compact_eslint(input)
}

/// Compacts `tsc` output: keeps every `file(line,col): error TSXXXX: message` line,
/// folds repeated identical type-expansion continuation lines, and appends a per-code summary.
fn compact_tsc(input: &str) -> String {
    let mut out = String::with_capacity(input.len() / 2);
    let mut codes: Vec<(String, usize)> = Vec::new();
    let mut total_errors = 0usize;
    let mut prev_continuation = String::new();
    let mut prev_cont_count = 0usize;

    let flush_cont = |out: &mut String, prev: &mut String, count: &mut usize| {
        if !prev.is_empty() {
            if *count > 1 {
                out.push_str(&format!("{prev} (x{count})\n"));
            } else {
                out.push_str(prev);
                out.push('\n');
            }
            prev.clear();
            *count = 0;
        }
    };

    for raw_line in input.lines() {
        let line = clean_line(raw_line);
        let trimmed = line.trim();
        if trimmed.is_empty() {
            flush_cont(&mut out, &mut prev_continuation, &mut prev_cont_count);
            continue;
        }
        // Skip `Found N errors in M files.` verbose table rows (we emit a tighter summary).
        if trimmed.starts_with("Errors  Files")
            || trimmed.starts_with("Found ") && trimmed.contains(" error")
        {
            flush_cont(&mut out, &mut prev_continuation, &mut prev_cont_count);
            continue;
        }
        // Skip `tsc --pretty` source-code gutter lines (`12   const x: number = "a";` and `~~~`).
        if is_tsc_pretty_gutter(trimmed) {
            continue;
        }
        if let Some(code) = extract_ts_error_code(trimmed) {
            flush_cont(&mut out, &mut prev_continuation, &mut prev_cont_count);
            total_errors += 1;
            bump_count(&mut codes, code);
            out.push_str(line);
            out.push('\n');
            continue;
        }
        // Deduplicate consecutive identical continuation lines (`  Type 'X' is not assignable...`).
        if line.starts_with("  ") {
            if prev_continuation == line {
                prev_cont_count += 1;
            } else {
                flush_cont(&mut out, &mut prev_continuation, &mut prev_cont_count);
                prev_continuation = line.to_string();
                prev_cont_count = 1;
            }
            continue;
        }
        flush_cont(&mut out, &mut prev_continuation, &mut prev_cont_count);
        out.push_str(line);
        out.push('\n');
    }
    flush_cont(&mut out, &mut prev_continuation, &mut prev_cont_count);

    if total_errors > 0 {
        let code_summary: Vec<String> = codes
            .iter()
            .map(|(c, n)| {
                if *n > 1 {
                    format!("{c} x{n}")
                } else {
                    c.clone()
                }
            })
            .collect();
        out.push_str(&format!(
            "tsc: {total_errors} error(s) [{}]\n",
            code_summary.join(", ")
        ));
    }

    let collapsed = collapse_blank_lines(&out);
    if collapsed.trim().is_empty() {
        input.to_string()
    } else {
        collapsed
    }
}

/// Compacts `eslint` output: keeps file headers, `line:col`, severity, message, rule ID,
/// and summary/fixable hints while stripping blank lines and collapsing repeated rule padding.
fn compact_eslint(input: &str) -> String {
    let mut out = String::with_capacity(input.len() / 2);
    for raw_line in input.lines() {
        let line = clean_line(raw_line);
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Collapse runs of 2+ alignment spaces between columns (`10:5  error  msg  rule`) into ` | `.
        if is_eslint_issue_line(trimmed) {
            let parts = crate::transformer::split_multi_space(trimmed);
            out.push_str("  ");
            out.push_str(&parts.join(" | "));
            out.push('\n');
            continue;
        }
        out.push_str(trimmed);
        out.push('\n');
    }
    let collapsed = collapse_blank_lines(&out);
    if collapsed.trim().is_empty() {
        input.to_string()
    } else {
        collapsed
    }
}

/// Compacts `biome check` / `lint` / `format` output: keeps `file:line:col rule`, message,
/// fix hints, and `Checked N files` summary while stripping decorative box lines and context gutters.
fn compact_biome(input: &str) -> String {
    let mut out = String::with_capacity(input.len() / 2);
    for raw_line in input.lines() {
        let line = clean_line(raw_line);
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Skip box-drawing separators and unchanged code snippet lines (`  │ ...`, `> 1 │ ...`).
        if trimmed.chars().all(|c| c == '━' || c == '─' || c == '-')
            || trimmed.starts_with('│')
            || trimmed.starts_with("× ") && trimmed.contains("━━")
        {
            continue;
        }
        out.push_str(trimmed);
        out.push('\n');
    }
    let collapsed = collapse_blank_lines(&out);
    if collapsed.trim().is_empty() {
        input.to_string()
    } else {
        collapsed
    }
}

/// Compacts `prettier --check` output: drops spinner/progress lines and summarizes files to format.
fn compact_prettier(input: &str) -> String {
    let mut files: Vec<String> = Vec::new();
    let mut other = String::new();
    let mut saw_prettier = false;

    for raw_line in input.lines() {
        let line = clean_line(raw_line);
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "Checking formatting..." {
            saw_prettier = true;
            continue;
        }
        if trimmed.starts_with("All matched files use Prettier code style!") {
            return "prettier --check: ok (all files formatted)\n".to_string();
        }
        if let Some(rest) = trimmed.strip_prefix("[warn] ") {
            saw_prettier = true;
            if rest.contains("Code style issues found") {
                continue;
            }
            files.push(rest.to_string());
            continue;
        }
        other.push_str(trimmed);
        other.push('\n');
    }

    if !saw_prettier {
        return input.to_string();
    }

    let mut out = String::new();
    if !files.is_empty() {
        out.push_str(&format!(
            "prettier --check: {} file(s) need formatting\n",
            files.len()
        ));
        for f in files {
            out.push_str(&format!("  {f}\n"));
        }
    }
    out.push_str(&other);
    out
}

fn clean_line(raw_line: &str) -> &str {
    raw_line
        .trim_end_matches('\r')
        .rsplit('\r')
        .next()
        .unwrap_or("")
        .trim_end()
}

fn extract_ts_error_code(trimmed: &str) -> Option<&str> {
    let idx = trimmed.find("error TS")?;
    let rest = &trimmed[idx + 6..]; // starts at "TS"
    let end = rest[2..]
        .find(|c: char| !c.is_ascii_digit())
        .map(|off| 2 + off)
        .unwrap_or(rest.len());
    if end > 2 { Some(&rest[..end]) } else { None }
}

fn is_tsc_pretty_gutter(trimmed: &str) -> bool {
    if let Some((num, _)) = trimmed.split_once(' ')
        && !num.is_empty()
        && num.chars().all(|c| c.is_ascii_digit())
    {
        return trimmed.chars().all(|c| c != ':');
    }
    !trimmed.is_empty() && trimmed.chars().all(|c| c == '~' || c == '^' || c == ' ')
}

fn is_eslint_issue_line(trimmed: &str) -> bool {
    let Some((loc, _)) = trimmed.split_once(' ') else {
        return false;
    };
    let Some((line, col)) = loc.split_once(':') else {
        return false;
    };
    !line.is_empty()
        && !col.is_empty()
        && line.chars().all(|c| c.is_ascii_digit())
        && col.chars().all(|c| c.is_ascii_digit())
}

fn bump_count(counts: &mut Vec<(String, usize)>, key: &str) {
    if let Some((_, n)) = counts.iter_mut().find(|(k, _)| k == key) {
        *n += 1;
    } else {
        counts.push((key.to_string(), 1));
    }
}
