//! Compactor for `rg` (ripgrep) and `grep` search outputs.
//!
//! Groups matches by file to eliminate repeated path prefixes, truncates giant
//! minified lines safely on UTF-8 boundaries, and caps per-file match floods
//! when total output is noisy while preserving exact match/file counts.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Write as _;

use crate::transformer::logs::strip_ansi;
use crate::transformer::{TransformContext, TransformResult, Transformer};

/// Below this raw byte size, clean search outputs (no giant lines) pass through untouched.
const SMALL_SEARCH_PASSTHROUGH_BYTES: usize = 512;
/// Per-line character cap for normal match lines before truncation.
const MAX_LINE_CHARS: usize = 300;
/// Tighter cap when a single line is clearly minified/bundled (`> 1000` chars).
const MINIFIED_THRESHOLD_CHARS: usize = 1000;
const MINIFIED_LINE_CHARS: usize = 200;
/// Below this total match count, every match is kept (only grouped and line-capped).
const FLOOD_TOTAL_MATCHES: usize = 80;
/// Maximum matches kept per file once total matches exceed [`FLOOD_TOTAL_MATCHES`].
const MAX_MATCHES_PER_FILE: usize = 25;

/// Compacts `rg` and `grep` stdout into file-grouped match listings.
pub struct SearchTransformer;

impl Transformer for SearchTransformer {
    fn transform(&self, input: &[u8], _ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(raw_text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        if raw_text.is_empty() {
            return TransformResult {
                output: Vec::new(),
                compacted: false,
            };
        }

        // Fast path: pass tiny, clean outputs straight through with zero formatting overhead.
        if raw_text.len() < SMALL_SEARCH_PASSTHROUGH_BYTES
            && raw_text.lines().all(|l| l.len() <= MAX_LINE_CHARS)
        {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        }

        // Fast path: avoid allocating a stripped copy when there are no ANSI escapes.
        let text: Cow<'_, str> = if raw_text.as_bytes().contains(&b'\x1b') {
            Cow::Owned(strip_ansi(raw_text))
        } else {
            Cow::Borrowed(raw_text)
        };

        let out = compact_search(&text);
        if out.len() >= input.len() {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        }
        let compacted = out.as_bytes() != input;
        TransformResult {
            output: out.into_bytes(),
            compacted,
        }
    }
}

struct SearchLine<'a> {
    /// Line number prefix and separator (e.g. `"42:"` or `"42-"` for context lines).
    line_num: Option<&'a str>,
    /// Match or context text with trailing `\r` trimmed.
    content: &'a str,
}

struct FileGroup<'a> {
    path: &'a str,
    lines: Vec<SearchLine<'a>>,
}

/// Groups `file:line:content` / `file:content` lines by file, truncates giant lines,
/// and applies adaptive per-file capping only when total matches exceed [`FLOOD_TOTAL_MATCHES`].
fn compact_search(text: &str) -> String {
    let mut groups: Vec<FileGroup<'_>> = Vec::new();
    let mut group_idx: HashMap<&str, usize> = HashMap::new();
    let mut ungrouped: Vec<Cow<'_, str>> = Vec::new();
    let mut total_matches = 0usize;

    for raw_line in text.lines() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if line.is_empty() || line == "--" {
            continue;
        }
        if let Some((path, line_num, content)) = parse_search_line(line) {
            total_matches += 1;
            let idx = *group_idx.entry(path).or_insert_with(|| {
                let next = groups.len();
                groups.push(FileGroup {
                    path,
                    lines: Vec::new(),
                });
                next
            });
            groups[idx].lines.push(SearchLine { line_num, content });
        } else {
            ungrouped.push(truncate_giant_line(line));
        }
    }

    // If nothing parsed as `file:...` (e.g. single-file search without `-H`),
    // only return line-truncated text so we never invent bogus headers.
    if groups.is_empty() {
        let mut out = String::with_capacity(text.len().min(64 * 1024));
        for line in ungrouped {
            out.push_str(&line);
            out.push('\n');
        }
        return out;
    }

    let apply_cap = total_matches > FLOOD_TOTAL_MATCHES;
    let mut out = String::with_capacity(text.len().min(64 * 1024));
    let mut hidden_total = 0usize;

    if groups.len() > 1 || apply_cap {
        let noun = if groups.len() == 1 { "file" } else { "files" };
        let _ = writeln!(
            out,
            "{} matches in {} {}:",
            total_matches,
            groups.len(),
            noun
        );
    }

    for group in &groups {
        if group.lines.len() == 1 {
            // Inline single-match files to avoid adding an extra header line & newline token.
            let item = &group.lines[0];
            let content = truncate_giant_line(item.content.trim_start());
            if let Some(prefix) = item.line_num {
                let _ = writeln!(out, "{}:{}{}", group.path, prefix, content);
            } else {
                let _ = writeln!(out, "{}:{}", group.path, content);
            }
            continue;
        }
        let _ = writeln!(out, "{} ({}):", group.path, group.lines.len());
        let limit = if apply_cap {
            MAX_MATCHES_PER_FILE
        } else {
            group.lines.len()
        };
        let shown = group.lines.len().min(limit);
        for item in &group.lines[..shown] {
            let content = truncate_giant_line(item.content.trim_start());
            if let Some(prefix) = item.line_num {
                let _ = writeln!(out, "{}{}", prefix, content);
            } else {
                let _ = writeln!(out, "{}", content);
            }
        }
        if group.lines.len() > shown {
            let hidden = group.lines.len() - shown;
            hidden_total += hidden;
            let _ = writeln!(out, "... (+{} more)", hidden);
        }
    }

    for line in ungrouped {
        out.push_str(&line);
        out.push('\n');
    }

    if hidden_total > 0 {
        let _ = writeln!(
            out,
            "... ({} matches hidden; narrow query or grep .raw)",
            hidden_total
        );
    }

    out
}

/// Parses a `rg`/`grep` output line into `(path, optional_lineno_with_sep, content)`.
/// Handles Windows drive prefixes (`C:\...`, `C:/...`), standard `file:line:text`,
/// context lines (`file-line-text`), and `file:text` without line numbers.
fn parse_search_line(line: &str) -> Option<(&str, Option<&str>, &str)> {
    if line.starts_with("Binary file ") || line.starts_with("grep: ") || line.starts_with("rg: ") {
        return None;
    }

    let bytes = line.as_bytes();
    // Skip Windows drive letter prefix like `C:\` or `C:/`.
    let search_start = if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        3
    } else {
        0
    };

    let sep_offset = bytes[search_start..].iter().position(|&b| b == b':');
    // Also support real `rg -C` / `grep -C` context lines formatted as `path-123-text`.
    if let Some(off) = sep_offset {
        let sep_idx = search_start + off;
        let path = &line[..sep_idx];
        if !path.is_empty()
            && !path.bytes().all(|b| b.is_ascii_digit())
            && !path.starts_with(char::is_whitespace)
            && !path.contains("://")
        {
            // Check if `path` itself is actually `real_path-123-code_with_colon`.
            if let Some(ctx_parsed) = parse_context_line(line, search_start)
                && ctx_parsed.0.len() < path.len()
            {
                return Some(ctx_parsed);
            }
            let rest = &line[sep_idx + 1..];
            // Only parse `123:` or `123-` as a line number when `123` is followed by `:` (match)
            // or `-` (context line), rejecting dates like `2026-12-21` after non-numbered matches.
            if let Some((num_part, after_num)) = split_line_number(rest) {
                return Some((path, Some(num_part), after_num));
            }
            return Some((path, None, rest));
        }
    }
    parse_context_line(line, search_start)
}

/// Parses real `rg -C` / `grep -C` context lines: `path/to/file.rs-42-let x = 1;`.
fn parse_context_line(line: &str, search_start: usize) -> Option<(&str, Option<&str>, &str)> {
    let bytes = line.as_bytes();
    let mut pos = search_start;
    while pos < bytes.len() {
        let rel = bytes[pos..].iter().position(|&b| b == b'-')?;
        let dash1 = pos + rel;
        let after_d1 = dash1 + 1;
        let digit_len = bytes[after_d1..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
        if digit_len > 0 && digit_len <= 9 {
            let dash2 = after_d1 + digit_len;
            if bytes.get(dash2) == Some(&b'-') {
                let path = &line[..dash1];
                if !path.is_empty()
                    && !path.bytes().all(|b| b.is_ascii_digit())
                    && !path.starts_with(char::is_whitespace)
                    && !path.contains("://")
                    && !path.contains(' ')
                {
                    return Some((path, Some(&line[after_d1..=dash2]), &line[dash2 + 1..]));
                }
            }
        }
        pos = dash1 + 1;
    }
    None
}

/// Splits `"123:text"` into `Some(("123:", "text"))` when leading bytes are ASCII digits
/// followed by `:` or `-`.
fn split_line_number(s: &str) -> Option<(&str, &str)> {
    let bytes = s.as_bytes();
    let digit_len = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
    if digit_len == 0 || digit_len > 9 || digit_len >= bytes.len() {
        return None;
    }
    let delim = bytes[digit_len];
    if delim == b':' || delim == b'-' {
        Some((&s[..digit_len + 1], &s[digit_len + 1..]))
    } else {
        None
    }
}

/// Truncates oversized/minified lines cleanly on a UTF-8 char boundary,
/// refusing to inflate lines where the `... [+N chars]` marker would be longer than the omitted tail.
fn truncate_giant_line(line: &str) -> Cow<'_, str> {
    if line.len() <= MAX_LINE_CHARS {
        return Cow::Borrowed(line);
    }
    if line.is_ascii() {
        let limit = if line.len() > MINIFIED_THRESHOLD_CHARS {
            MINIFIED_LINE_CHARS
        } else {
            MAX_LINE_CHARS
        };
        let omitted = line.len() - limit;
        if omitted <= 20 {
            return Cow::Borrowed(line);
        }
        return Cow::Owned(format!("{}... [+{} chars]", &line[..limit], omitted));
    }
    let char_count = line.chars().count();
    let limit = if char_count > MINIFIED_THRESHOLD_CHARS {
        MINIFIED_LINE_CHARS
    } else if char_count > MAX_LINE_CHARS {
        MAX_LINE_CHARS
    } else {
        return Cow::Borrowed(line);
    };

    let omitted = char_count - limit;
    if omitted <= 20 {
        return Cow::Borrowed(line);
    }
    let cut_byte = line
        .char_indices()
        .nth(limit)
        .map(|(idx, _)| idx)
        .unwrap_or(line.len());
    Cow::Owned(format!("{}... [+{} chars]", &line[..cut_byte], omitted))
}
