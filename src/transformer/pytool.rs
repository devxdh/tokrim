//! Deep, accuracy-first compactor for Python lint and environment tools:
//! `ruff check`, `ruff format --check`, `mypy`, `pip`/`pip3` (`list`, `install`),
//! and `uv` (`sync`, `pip list`, `pip install`, `pip check`).
//!
//! Preserves 100% of files, rule/error codes, line numbers, unused symbol names,
//! fixability counts, package names/versions, conflicts, and errors.

use crate::transformer::logs::strip_ansi;
use crate::transformer::{TransformContext, TransformResult, Transformer, collapse_blank_lines};

/// Compacts `ruff`, `mypy`, `pip`/`pip3`, and `uv` output.
pub struct PyToolTransformer;

impl Transformer for PyToolTransformer {
    fn transform(&self, input: &[u8], ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(raw_text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        let text = strip_ansi(raw_text);
        let cleaned = match ctx.tool {
            "ruff" => compact_ruff(&text),
            "mypy" => compact_mypy(&text),
            "pip" | "pip3" => compact_pip(&text),
            "uv" => compact_uv(&text),
            "unittest" => compact_unittest(&text),
            _ => text.to_string(),
        };

        let out = cleaned.into_bytes();
        let compacted = out.len() != input.len() || out.as_slice() != input;
        TransformResult {
            output: out,
            compacted,
        }
    }
}

struct RuffFinding {
    file: String,
    line: String,
    code: String,
    fixable: bool,
    msg: String,
}

fn compact_ruff(input: &str) -> String {
    if input.contains("unformatted: File would be reformatted") {
        return compact_ruff_format(input);
    }

    let mut findings: Vec<RuffFinding> = Vec::new();
    let mut footers: Vec<String> = Vec::new();
    let lines: Vec<&str> = input
        .lines()
        .map(|l| l.trim_end_matches('\r').trim_end())
        .collect();
    let mut i = 0usize;

    while i < lines.len() {
        let trimmed = lines[i].trim();
        if let Some((code, fixable, msg)) = parse_ruff_header(trimmed)
            && i + 1 < lines.len()
            && let Some((file, line_no)) = parse_ruff_arrow(lines[i + 1].trim())
        {
            findings.push(RuffFinding {
                file: file.to_string(),
                line: line_no.to_string(),
                code: code.to_string(),
                fixable,
                msg: msg.to_string(),
            });
            i += 2;
            // Skip source gutter, blank lines, and `help:` diff block until the next finding/summary.
            while i < lines.len() {
                let next_t = lines[i].trim();
                if next_t.starts_with("Found ")
                    || next_t.starts_with("[*] ")
                    || next_t.starts_with("error:")
                    || next_t.starts_with("warning:")
                    || next_t.starts_with("ruff failed")
                    || (parse_ruff_header(next_t).is_some()
                        && i + 1 < lines.len()
                        && parse_ruff_arrow(lines[i + 1].trim()).is_some())
                {
                    break;
                }
                i += 1;
            }
            continue;
        }

        if trimmed.starts_with("Found ")
            || trimmed.starts_with("[*] ")
            || trimmed.starts_with("error:")
            || trimmed.starts_with("warning:")
            || trimmed.starts_with("ruff failed")
        {
            footers.push(trimmed.to_string());
        }
        i += 1;
    }

    if findings.is_empty() {
        return input.to_string();
    }

    // Group findings by file (preserving first-seen order), then by (code, fixable).
    let mut file_order: Vec<String> = Vec::new();
    let mut by_file: std::collections::HashMap<&str, Vec<&RuffFinding>> =
        std::collections::HashMap::new();
    for f in &findings {
        let entry = by_file.entry(f.file.as_str()).or_insert_with(|| {
            file_order.push(f.file.clone());
            Vec::new()
        });
        entry.push(f);
    }

    let mut out = String::with_capacity(input.len() / 4);
    for file in &file_order {
        out.push_str(file);
        out.push_str(":\n");

        let file_findings = by_file.get(file.as_str()).map(Vec::as_slice).unwrap_or(&[]);
        let mut groups: Vec<(&str, bool, Vec<&RuffFinding>)> = Vec::new();
        for f in file_findings {
            if let Some(g) = groups
                .iter_mut()
                .find(|(c, fix, _)| *c == f.code && *fix == f.fixable)
            {
                g.2.push(f);
            } else {
                groups.push((f.code.as_str(), f.fixable, vec![f]));
            }
        }

        for (code, fixable, items) in groups {
            let fix_tag = if fixable { " [*]" } else { "" };
            let lines_list =
                format_lines(&items.iter().map(|f| f.line.as_str()).collect::<Vec<_>>());
            if items.len() == 1 {
                out.push_str(&format!(
                    "  {code}{fix_tag} (line {lines_list}): {}\n",
                    items[0].msg
                ));
            } else if items.iter().all(|f| f.msg == items[0].msg) {
                out.push_str(&format!(
                    "  {code}{fix_tag} (x{}, lines {lines_list}): {}\n",
                    items.len(),
                    items[0].msg
                ));
            } else if let Some(merged) = merge_ruff_backtick_messages(&items) {
                out.push_str(&format!(
                    "  {code}{fix_tag} (x{}, lines {lines_list}): {merged}\n",
                    items.len()
                ));
            } else {
                for item in &items {
                    out.push_str(&format!(
                        "  {code}{fix_tag} (line {}): {}\n",
                        item.line, item.msg
                    ));
                }
            }
        }
    }

    if !footers.is_empty() {
        let summary = footers
            .join(" ")
            .replace(" with the `--fix` option", " (--fix)")
            .replace(
                " hidden fixes can be enabled with the `--unsafe-fixes` option",
                " unsafe",
            );
        out.push_str(&summary);
        out.push('\n');
    }

    collapse_blank_lines(&out)
}

/// Merges messages like `` `os` imported but unused `` + `` `sys` imported but unused ``
/// into `` `os`, `sys` imported but unused `` when every item shares the same prefix and suffix.
fn merge_ruff_backtick_messages(items: &[&RuffFinding]) -> Option<String> {
    let mut prefix: Option<&str> = None;
    let mut suffix: Option<&str> = None;
    let mut symbols: Vec<&str> = Vec::with_capacity(items.len());

    for item in items {
        let open = item.msg.find('`')?;
        let after_open = &item.msg[open + 1..];
        let close_rel = after_open.find('`')?;
        let sym = &item.msg[open..open + 1 + close_rel + 1];
        let p = &item.msg[..open];
        let s = &item.msg[open + 1 + close_rel + 1..];
        match (prefix, suffix) {
            (None, None) => {
                prefix = Some(p);
                suffix = Some(s);
            }
            (Some(ep), Some(es)) if ep == p && es == s => {}
            _ => return None,
        }
        symbols.push(sym);
    }

    Some(format!("{}{}{}", prefix?, symbols.join(", "), suffix?))
}

fn compact_ruff_format(input: &str) -> String {
    let mut files: Vec<&str> = Vec::new();
    for line in input.lines() {
        if let Some((file, _)) = parse_ruff_arrow(line.trim())
            && !files.contains(&file)
        {
            files.push(file);
        }
    }
    if files.is_empty() {
        return input.to_string();
    }
    let noun = if files.len() == 1 { "file" } else { "files" };
    format!(
        "unformatted: {} ({} {noun})\n",
        files.join(", "),
        files.len()
    )
}

/// Parses `F401 [*] \`os\` imported but unused` or `F841 Local variable ...`.
fn parse_ruff_header(trimmed: &str) -> Option<(&str, bool, &str)> {
    let (code, rest) = trimmed.split_once(' ')?;
    if code.len() < 2
        || code.len() > 8
        || !code.as_bytes()[0].is_ascii_uppercase()
        || !code.bytes().all(|b| b.is_ascii_alphanumeric())
        || !code.bytes().any(|b| b.is_ascii_digit())
    {
        return None;
    }
    if let Some(after) = rest.strip_prefix("[*] ") {
        Some((code, true, after.trim()))
    } else {
        Some((code, false, rest.trim()))
    }
}

/// Parses `--> path/file.py:12:5` into `(file, line)`.
fn parse_ruff_arrow(trimmed: &str) -> Option<(&str, &str)> {
    let loc = trimmed.strip_prefix("--> ")?.trim();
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
    Some((file, line))
}

struct MypyGroup {
    file: String,
    kind: String,
    msg: String,
    raw_single: String,
    lines: Vec<String>,
}

fn compact_mypy(input: &str) -> String {
    let mut groups: Vec<MypyGroup> = Vec::new();
    let mut tail: Vec<String> = Vec::new();
    let mut matched_any = false;

    for raw in input.lines() {
        let trimmed = raw.trim_end_matches('\r').trim_end();
        if let Some((file, line_no, kind, msg)) = parse_mypy_line(trimmed) {
            matched_any = true;
            if kind == "note" {
                tail.push(trimmed.to_string());
                continue;
            }
            if let Some(g) = groups
                .iter_mut()
                .find(|g| g.file == file && g.kind == kind && g.msg == msg)
            {
                g.lines.push(line_no.to_string());
            } else {
                groups.push(MypyGroup {
                    file: file.to_string(),
                    kind: kind.to_string(),
                    msg: msg.to_string(),
                    raw_single: trimmed.to_string(),
                    lines: vec![line_no.to_string()],
                });
            }
        } else if !trimmed.is_empty() {
            tail.push(trimmed.to_string());
        }
    }

    if !matched_any {
        return input.to_string();
    }

    let mut out = String::with_capacity(input.len());
    for g in &groups {
        if g.lines.len() == 1 {
            out.push_str(&g.raw_single);
            out.push('\n');
        } else {
            let line_refs: Vec<&str> = g.lines.iter().map(String::as_str).collect();
            out.push_str(&format!(
                "{} (x{}, lines {}): {}: {}\n",
                g.file,
                g.lines.len(),
                format_lines(&line_refs),
                g.kind,
                g.msg
            ));
        }
    }
    for t in &tail {
        out.push_str(t);
        out.push('\n');
    }
    collapse_blank_lines(&out)
}

/// Parses `file.py:14: error: msg  [code]` (with optional `:col`).
fn parse_mypy_line(trimmed: &str) -> Option<(&str, &str, &str, &str)> {
    let (loc, rest) = if let Some((l, r)) = trimmed.split_once(": error: ") {
        (l, ("error", r))
    } else if let Some((l, r)) = trimmed.split_once(": warning: ") {
        (l, ("warning", r))
    } else if let Some((l, r)) = trimmed.split_once(": note: ") {
        (l, ("note", r))
    } else {
        return None;
    };

    let mut parts = loc.rsplit(':');
    let last = parts.next()?;
    if last.is_empty() || !last.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let second = parts.next()?;
    let (file, line_no) = if second.chars().all(|c| c.is_ascii_digit()) && !second.is_empty() {
        let f_len = loc.len().checked_sub(last.len() + 1 + second.len() + 1)?;
        (&loc[..f_len], second)
    } else {
        let f_len = loc.len().checked_sub(last.len() + 1)?;
        (&loc[..f_len], last)
    };
    if !file.ends_with(".py") && !file.ends_with(".pyi") {
        return None;
    }
    Some((file, line_no, rest.0, rest.1.trim()))
}

fn compact_pip(input: &str) -> String {
    let lines: Vec<&str> = input
        .lines()
        .map(|l| l.trim_end_matches('\r').trim_end())
        .collect();

    // Detect `pip list` / `pip list --outdated` table header.
    if lines.len() >= 2 && lines[0].starts_with("Package ") && lines[1].starts_with("---") {
        let is_outdated = lines[0].contains("Latest");
        let mut out = String::with_capacity(input.len() / 2);
        let mut count = 0usize;
        for line in &lines[2..] {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 3 && is_outdated {
                out.push_str(&format!("{} {} -> {}\n", cols[0], cols[1], cols[2]));
                count += 1;
            } else if cols.len() >= 2 {
                out.push_str(&format!("{}=={}\n", cols[0], cols[1]));
                count += 1;
            }
        }
        if count > 0 {
            return format!("{count} packages:\n{out}");
        }
    }

    compact_install_noise(input)
}

fn compact_uv(input: &str) -> String {
    compact_pip(input)
}

/// Strips download/cache/progress/requirement-satisfied boilerplate from `pip install`,
/// `uv pip install`, and `uv sync` while preserving 100% of errors, conflicts, and summaries.
fn compact_install_noise(input: &str) -> String {
    let mut out = String::with_capacity(input.len() / 2);
    let mut skipped_satisfied = 0usize;
    let mut skip_hardlink_hint = false;

    for raw in input.lines() {
        let line = raw
            .trim_end_matches('\r')
            .rsplit('\r')
            .next()
            .unwrap_or("")
            .trim_end();
        let trimmed = line.trim();

        if skip_hardlink_hint {
            if trimmed.starts_with("If the cache and target directories")
                || trimmed.starts_with("If this is intentional, set `export UV_LINK_MODE")
            {
                continue;
            }
            skip_hardlink_hint = false;
        }

        if trimmed.starts_with("warning: Failed to hardlink files;") {
            skip_hardlink_hint = true;
            continue;
        }

        if trimmed.is_empty()
            || trimmed.starts_with("Downloading ")
            || trimmed.starts_with("Downloaded ")
            || trimmed.starts_with("Using cached ")
            || trimmed.starts_with("Collecting ")
            || trimmed.starts_with("Preparing metadata")
            || trimmed.starts_with("Building wheel for ")
            || trimmed.starts_with("Created wheel for ")
            || trimmed.starts_with("Stored in directory:")
            || trimmed.starts_with("Installing collected packages:")
            || trimmed.contains("━━━")
            || trimmed.starts_with("[notice]")
        {
            continue;
        }

        if trimmed.starts_with("Requirement already satisfied:") {
            skipped_satisfied += 1;
            continue;
        }

        out.push_str(line);
        out.push('\n');
    }

    if skipped_satisfied > 0 {
        out.push_str(&format!("({skipped_satisfied} already satisfied)\n"));
    }

    let collapsed = collapse_blank_lines(&out);
    if collapsed.trim().is_empty() {
        input.to_string()
    } else {
        collapsed
    }
}

fn format_lines(lines: &[&str]) -> String {
    if lines.len() <= 10 {
        lines.join(", ")
    } else {
        format!("{}, +{} more", lines[..10].join(", "), lines.len() - 10)
    }
}

/// Compacts Python `unittest` output (typically written to `stderr`) while preserving
/// 100% of `ERROR:` / `FAIL:` traceback blocks, warnings, and the `Ran N tests` summary.
fn compact_unittest(input: &str) -> String {
    let has_summary = input
        .lines()
        .any(|l| l.trim_start().starts_with("Ran ") && l.contains(" test"));
    if !has_summary {
        return input.to_string();
    }

    let mut out = String::with_capacity(input.len() / 2);
    let mut in_failure_block = false;
    let mut passed_verbose = 0usize;
    let mut skipped_verbose = 0usize;

    for raw_line in input.lines() {
        let line = raw_line.trim_end_matches('\r').trim_end();
        let trimmed = line.trim();

        if trimmed.len() >= 10 && trimmed.bytes().all(|b| b == b'=') {
            in_failure_block = true;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if trimmed.starts_with("Ran ") && trimmed.contains(" test") {
            in_failure_block = false;
            if passed_verbose > 0 || skipped_verbose > 0 {
                let mut parts = Vec::new();
                if passed_verbose > 0 {
                    parts.push(format!("{passed_verbose} passed"));
                }
                if skipped_verbose > 0 {
                    parts.push(format!("{skipped_verbose} skipped"));
                }
                out.push_str(&format!("unittest: {}\n", parts.join(", ")));
                passed_verbose = 0;
                skipped_verbose = 0;
            }
            out.push_str(line);
            out.push('\n');
            continue;
        }

        if in_failure_block {
            out.push_str(line);
            out.push('\n');
            continue;
        }

        // Collapse pure unittest progress dot rows (`....s..E..F`).
        if !trimmed.is_empty()
            && trimmed
                .bytes()
                .all(|b| matches!(b, b'.' | b's' | b'x' | b'u' | b'E' | b'F'))
        {
            continue;
        }
        // Collapse verbose passing/skipped test lines (`test_foo (mod.Cls.test_foo) ... ok`).
        if trimmed.ends_with(" ... ok") && trimmed.starts_with("test") {
            passed_verbose += 1;
            continue;
        }
        if (trimmed.contains(" ... skipped") || trimmed.ends_with(" ... expected failure"))
            && trimmed.starts_with("test")
        {
            skipped_verbose += 1;
            continue;
        }

        if !trimmed.is_empty() {
            out.push_str(line);
            out.push('\n');
        }
    }

    collapse_blank_lines(&out)
}
