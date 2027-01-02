//! Deep compactor for JavaScript/TypeScript diagnostic tools (`tsc`, `eslint`, `oxlint`, `biome`,
//! `prettier --check`, `oxfmt --check`).
//!
//! Groups repeated identical diagnostics per file/rule/error-code with line references instead of
//! dumping hundreds of duplicated type-expansion trees, snippet gutters, or spacing-padded rows.
//! Preserves every unique file, error/rule code, severity, diagnostic message, fix hint, and count.

use crate::transformer::logs::strip_ansi;
use crate::transformer::{TransformContext, TransformResult, Transformer, collapse_blank_lines};

/// Compacts `tsc`, `eslint`, `oxlint`, `biome`, `prettier --check`, and `oxfmt --check` diagnostics.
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
            "oxlint" => compact_oxlint(&text),
            "biome" => compact_biome(&text),
            "prettier" => compact_prettier(&text),
            "oxfmt" => compact_oxfmt(&text),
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
    if input.contains("Format issues found")
        || input.contains("All matched files use the correct format")
    {
        return compact_oxfmt(input);
    }
    if input.contains("Checking formatting...") || input.contains("[warn] ") {
        return compact_prettier(input);
    }
    if input.contains("╭─[") || (input.contains("Found ") && input.contains("Finished in ")) {
        return compact_oxlint(input);
    }
    if input.contains("Checked ") && input.contains(" file") {
        return compact_biome(input);
    }
    compact_eslint(input)
}

/// Groups identical `(file, code, message + continuation)` diagnostics across lines while
/// keeping every unique error code, nested cause, line list, and total count.
fn compact_tsc(input: &str) -> String {
    let lines: Vec<&str> = input.lines().collect();
    let mut groups: Vec<TscGroup> = Vec::new();
    let mut codes: Vec<(String, usize)> = Vec::new();
    let mut other: Vec<String> = Vec::new();
    let mut total_errors = 0usize;
    let mut i = 0;

    while i < lines.len() {
        let line = clean_line(lines[i]);
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("Errors  Files")
            || (trimmed.starts_with("Found ") && trimmed.contains(" error"))
            || is_tsc_pretty_gutter(trimmed)
        {
            i += 1;
            continue;
        }

        if let Some((file, line_no, code, msg)) = parse_tsc_header(trimmed) {
            total_errors += 1;
            bump_count(&mut codes, code);

            // Fold indented continuation lines (`  Types of property...`) onto a single detail line.
            let mut details: Vec<String> = Vec::new();
            i += 1;
            while i < lines.len() {
                let next = clean_line(lines[i]);
                let next_trim = next.trim();
                if next_trim.is_empty()
                    || parse_tsc_header(next_trim).is_some()
                    || (next_trim.starts_with("Found ") && next_trim.contains(" error"))
                {
                    break;
                }
                if !is_tsc_pretty_gutter(next_trim) && next.starts_with("  ") {
                    details.push(next_trim.to_string());
                } else {
                    break;
                }
                i += 1;
            }
            let detail_joined = details.join(" -> ");
            if let Some(g) = groups.iter_mut().find(|g| {
                g.file == file && g.code == code && g.msg == msg && g.detail == detail_joined
            }) {
                g.lines.push(line_no.to_string());
            } else {
                groups.push(TscGroup {
                    file: file.to_string(),
                    code: code.to_string(),
                    msg: msg.to_string(),
                    detail: detail_joined,
                    lines: vec![line_no.to_string()],
                });
            }
            continue;
        }

        other.push(trimmed.to_string());
        i += 1;
    }

    if total_errors == 0 {
        return input.to_string();
    }

    let mut out = String::with_capacity(input.len() / 4);
    for g in &groups {
        let loc = fmt_line_list(&g.lines);
        if g.lines.len() == 1 {
            out.push_str(&format!("{}:{} error {}: {}\n", g.file, loc, g.code, g.msg));
        } else {
            out.push_str(&format!(
                "{} error {} (x{}, lines {}): {}\n",
                g.file,
                g.code,
                g.lines.len(),
                loc,
                g.msg
            ));
        }
        if !g.detail.is_empty() {
            out.push_str(&format!("  {}\n", g.detail));
        }
    }
    for line in other {
        out.push_str(&line);
        out.push('\n');
    }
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
    collapse_blank_lines(&out)
}

struct TscGroup {
    file: String,
    code: String,
    msg: String,
    detail: String,
    lines: Vec<String>,
}

/// Groups repeated `(severity, rule)` entries within each file while keeping the first
/// message, line references, summary totals, and fixable hints.
fn compact_eslint(input: &str) -> String {
    let mut out = String::with_capacity(input.len() / 4);
    let mut current_file: Option<String> = None;
    let mut file_groups: Vec<EslintGroup> = Vec::new();
    let mut saw_issue = false;

    let flush_file =
        |out: &mut String, file: &mut Option<String>, groups: &mut Vec<EslintGroup>| {
            if let Some(f) = file.take() {
                out.push_str(&format!("{f}\n"));
            }
            for g in groups.drain(..) {
                let msg = format_group_messages(&g.messages);
                if g.lines.len() == 1 {
                    out.push_str(&format!(
                        "  {} | {} | {} | {}\n",
                        g.lines[0], g.severity, msg, g.rule
                    ));
                } else {
                    out.push_str(&format!(
                        "  {} (x{}, lines {}): {} [{}]\n",
                        g.rule,
                        g.lines.len(),
                        fmt_line_list(&g.lines),
                        msg,
                        g.severity
                    ));
                }
            }
        };

    for raw_line in input.lines() {
        let line = clean_line(raw_line);
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((line_no, severity, msg, rule)) = parse_eslint_issue(trimmed) {
            saw_issue = true;
            if let Some(g) = file_groups
                .iter_mut()
                .find(|g| g.rule == rule && g.severity == severity)
            {
                g.lines.push(line_no.to_string());
                g.messages.push(msg.to_string());
            } else {
                file_groups.push(EslintGroup {
                    severity: severity.to_string(),
                    rule: rule.to_string(),
                    messages: vec![msg.to_string()],
                    lines: vec![line_no.to_string()],
                });
            }
            continue;
        }
        // Summary / fixable lines flush the active file block.
        if trimmed.starts_with('✖')
            || trimmed.starts_with("potentially fixable")
            || trimmed.contains("problems (")
            || trimmed.contains("problem (")
        {
            flush_file(&mut out, &mut current_file, &mut file_groups);
            out.push_str(trimmed);
            out.push('\n');
            continue;
        }
        // File header line (supports paths containing spaces, e.g. `C:\Users\John Doe\app.ts`).
        if !line.starts_with(' ') && !line.starts_with('\t') && is_eslint_file_header(trimmed) {
            flush_file(&mut out, &mut current_file, &mut file_groups);
            current_file = Some(trimmed.to_string());
            continue;
        }
        flush_file(&mut out, &mut current_file, &mut file_groups);
        out.push_str(trimmed);
        out.push('\n');
    }
    flush_file(&mut out, &mut current_file, &mut file_groups);

    if !saw_issue && out.trim().is_empty() {
        return input.to_string();
    }
    collapse_blank_lines(&out)
}

struct EslintGroup {
    severity: String,
    rule: String,
    messages: Vec<String>,
    lines: Vec<String>,
}

/// Formats grouped diagnostic messages without dropping distinct messages that do not share
/// a single-quote template.
fn format_group_messages(messages: &[String]) -> String {
    if let Some(merged) = merge_quoted_messages(messages) {
        return merged;
    }
    let mut unique: Vec<&str> = Vec::new();
    for m in messages {
        let t = m.as_str();
        if !t.is_empty() && !unique.contains(&t) {
            unique.push(t);
        }
    }
    unique.join("; ")
}

/// Merges duplicate diagnostic messages that share the same template around a single
/// quoted identifier (`'foo'`, `"foo"`, or `` `foo` ``) so all offending symbols survive grouping.
fn merge_quoted_messages(messages: &[String]) -> Option<String> {
    if messages.len() <= 1 {
        return messages.first().cloned();
    }
    let quote_char = messages.first().and_then(|m| {
        ["`", "'", "\""]
            .into_iter()
            .find(|q| m.matches(q).count() >= 2)
    })?;

    let mut prefix: Option<&str> = None;
    let mut suffix: Option<&str> = None;
    let mut symbols: Vec<&str> = Vec::with_capacity(messages.len());

    for msg in messages {
        let open = msg.find(quote_char)?;
        let after_open = &msg[open + quote_char.len()..];
        let close_rel = after_open.find(quote_char)?;
        let end = open + quote_char.len() + close_rel + quote_char.len();
        let sym = &msg[open..end];
        let p = &msg[..open];
        let s = &msg[end..];
        match (prefix, suffix) {
            (None, None) => {
                prefix = Some(p);
                suffix = Some(s);
            }
            (Some(ep), Some(es)) if ep == p && es == s => {}
            _ => return None,
        }
        if !symbols.contains(&sym) {
            symbols.push(sym);
        }
    }

    Some(format!("{}{}{}", prefix?, symbols.join(", "), suffix?))
}

/// Extracts `(file, line, rule, FIXABLE?)`, first `!`/`×` message, and fix hints from
/// `biome check`/`lint`/`format`/`ci`, dropping verbose snippet gutters and prose blocks.
fn compact_biome(input: &str) -> String {
    let lines: Vec<&str> = input.lines().collect();
    let mut groups: Vec<BiomeGroup> = Vec::new();
    let mut footer: Vec<String> = Vec::new();
    let mut saw_diag = false;
    let mut i = 0;

    while i < lines.len() {
        let trimmed = clean_line(lines[i]).trim();
        if let Some((file, line_no, rule, fixable)) = parse_biome_header(trimmed) {
            saw_diag = true;
            let mut msg = String::new();
            let mut fix_hint = String::new();
            i += 1;
            while i < lines.len() {
                let next = clean_line(lines[i]).trim();
                if parse_biome_header(next).is_some()
                    || next.starts_with("Checked ")
                    || next.starts_with("Found ")
                    || next.starts_with("check ")
                {
                    break;
                }
                if msg.is_empty()
                    && !next.contains("━━")
                    && let Some(rest) = next.strip_prefix("! ").or_else(|| next.strip_prefix("× "))
                {
                    msg = rest.trim().to_string();
                } else if fix_hint.is_empty()
                    && (next.starts_with("i Safe fix:") || next.starts_with("i Unsafe fix:"))
                    && let Some(rest) = next.strip_prefix("i ")
                {
                    fix_hint = rest.trim().to_string();
                }
                i += 1;
            }
            if let Some(g) = groups.iter_mut().find(|g| g.file == file && g.rule == rule) {
                g.lines.push(line_no.to_string());
                if !msg.is_empty() {
                    g.messages.push(msg);
                }
                if g.fix_hint.is_empty() && !fix_hint.is_empty() {
                    g.fix_hint = fix_hint;
                }
            } else {
                let messages = if msg.is_empty() {
                    Vec::new()
                } else {
                    vec![msg]
                };
                groups.push(BiomeGroup {
                    file: file.to_string(),
                    rule: rule.to_string(),
                    fixable,
                    messages,
                    fix_hint,
                    lines: vec![line_no.to_string()],
                });
            }
            continue;
        }
        if trimmed.starts_with("Checked ")
            || trimmed.starts_with("Found ")
            || trimmed.starts_with("check ")
            || trimmed.starts_with("lint ")
            || trimmed.starts_with("format ")
            || trimmed.starts_with("error")
            || trimmed.starts_with("Error")
        {
            footer.push(trimmed.to_string());
        }
        i += 1;
    }

    if !saw_diag && footer.is_empty() {
        return input.to_string();
    }

    let mut out = String::with_capacity(input.len() / 5);
    for g in &groups {
        let tag = if g.fixable { " [fixable]" } else { "" };
        if g.lines.len() == 1 {
            out.push_str(&format!("{}:{} {}{}", g.file, g.lines[0], g.rule, tag));
        } else {
            out.push_str(&format!(
                "{} {} (x{}, lines {}){}",
                g.file,
                g.rule,
                g.lines.len(),
                fmt_line_list(&g.lines),
                tag
            ));
        }
        let merged_msg = format_group_messages(&g.messages);
        if !merged_msg.is_empty() {
            out.push_str(&format!(" — {}", merged_msg));
        }
        if !g.fix_hint.is_empty() {
            out.push_str(&format!(" ({})", g.fix_hint));
        }
        out.push('\n');
    }
    for line in footer {
        out.push_str(&line);
        out.push('\n');
    }
    collapse_blank_lines(&out)
}

struct BiomeGroup {
    file: String,
    rule: String,
    fixable: bool,
    messages: Vec<String>,
    fix_hint: String,
    lines: Vec<String>,
}

/// Compacts `oxlint` diagnostic blocks (including `--type-aware` / `oxlint-tsgolint`):
/// extracts `(severity, rule, message, file:line:col, help)`, drops box-drawing snippet gutters,
/// groups repeated identical `(file, rule, severity, message)` hits, and preserves summary lines.
fn compact_oxlint(input: &str) -> String {
    let lines: Vec<&str> = input.lines().collect();
    let mut groups: Vec<OxlintGroup> = Vec::new();
    let mut footer: Vec<String> = Vec::new();
    let mut saw_diag = false;
    let mut i = 0;

    while i < lines.len() {
        let trimmed = clean_line(lines[i]).trim();
        if let Some((sev, rule, msg)) = parse_oxlint_header(trimmed) {
            saw_diag = true;
            let mut file = String::new();
            let mut line_col = String::new();
            let mut help = String::new();
            i += 1;
            while i < lines.len() {
                let next = clean_line(lines[i]).trim();
                if parse_oxlint_header(next).is_some()
                    || next.starts_with("Found ")
                    || next.starts_with("Finished in ")
                {
                    break;
                }
                if file.is_empty()
                    && let Some((f, lc)) = parse_oxlint_location(next)
                {
                    file = f.to_string();
                    line_col = lc.to_string();
                } else if help.is_empty()
                    && let Some(h) = extract_oxlint_help(next)
                {
                    help = h.to_string();
                }
                i += 1;
            }
            if file.is_empty() {
                file = "<unknown>".to_string();
            }
            if let Some(g) = groups
                .iter_mut()
                .find(|g| g.file == file && g.rule == rule && g.severity == sev && g.message == msg)
            {
                if !line_col.is_empty() {
                    g.locs.push(line_col);
                }
                if g.help.is_empty() && !help.is_empty() {
                    g.help = help;
                }
            } else {
                let locs = if line_col.is_empty() {
                    Vec::new()
                } else {
                    vec![line_col]
                };
                groups.push(OxlintGroup {
                    file,
                    severity: sev,
                    rule: rule.to_string(),
                    message: msg.to_string(),
                    help,
                    locs,
                });
            }
            continue;
        }
        if trimmed.starts_with("Found ")
            || trimmed.starts_with("Finished in ")
            || trimmed.starts_with("error")
            || trimmed.starts_with("Error")
        {
            footer.push(trimmed.to_string());
        }
        i += 1;
    }

    if !saw_diag && footer.is_empty() {
        return input.to_string();
    }

    let mut out = String::with_capacity(input.len() / 4);
    for g in &groups {
        let loc_str = match g.locs.as_slice() {
            [] => String::new(),
            [single] => format!(":{single}"),
            many => format!(" (x{}, lines {})", many.len(), fmt_line_list(many)),
        };
        out.push_str(&format!(
            "{} {}{} {} — {}",
            g.severity, g.file, loc_str, g.rule, g.message
        ));
        if !g.help.is_empty() {
            out.push_str(&format!(" (help: {})", g.help));
        }
        out.push('\n');
    }
    for line in footer {
        out.push_str(&line);
        out.push('\n');
    }
    collapse_blank_lines(&out)
}

struct OxlintGroup {
    file: String,
    severity: &'static str,
    rule: String,
    message: String,
    help: String,
    locs: Vec<String>,
}

/// Parses an Oxlint header line such as:
/// - `✖ eslint(no-debugger): \`debugger\` statement is not allowed`
/// - `⚠ eslint(no-unused-vars): Variable 'unused' is declared...`
/// - `× typescript-eslint(no-floating-promises): Promises must be awaited`
fn parse_oxlint_header(trimmed: &str) -> Option<(&'static str, &str, &str)> {
    let (sev, rest) = if let Some(r) = trimmed.strip_prefix("✖ ") {
        ("err", r)
    } else if let Some(r) = trimmed.strip_prefix("× ") {
        ("err", r)
    } else if let Some(r) = trimmed.strip_prefix("⚠ ") {
        ("warn", r)
    } else {
        let r = trimmed.strip_prefix("! ")?;
        ("warn", r)
    };
    let (rule, msg) = rest.split_once(": ")?;
    let rule = rule.trim();
    let msg = msg.trim();
    if rule.is_empty() || msg.is_empty() || rule.contains(' ') {
        return None;
    }
    Some((sev, rule, msg))
}

/// Parses Oxlint location box line `╭─[src/app.ts:12:5]` or `,-[src/app.ts:12:5]`.
fn parse_oxlint_location(trimmed: &str) -> Option<(&str, &str)> {
    let inner = trimmed
        .strip_prefix("╭─[")
        .or_else(|| trimmed.strip_prefix(",-["))
        .and_then(|s| s.strip_suffix(']'))?;
    // Split off trailing `:line:col` or `:line`.
    let mut parts = inner.rsplitn(3, ':');
    let p1 = parts.next()?;
    let p2 = parts.next()?;
    if let Some(file) = parts.next()
        && !file.is_empty()
        && p1.bytes().all(|b| b.is_ascii_digit())
        && p2.bytes().all(|b| b.is_ascii_digit())
    {
        return Some((file, &inner[file.len() + 1..]));
    }
    if !p2.is_empty() && p1.bytes().all(|b| b.is_ascii_digit()) {
        return Some((p2, p1));
    }
    None
}

fn extract_oxlint_help(trimmed: &str) -> Option<&str> {
    let idx = trimmed.find("help: ")?;
    let help = trimmed[idx + "help: ".len()..].trim();
    if help.is_empty() { None } else { Some(help) }
}

/// Compacts `oxfmt --check` output (stripping `Checking formatting...` and summarizing files),
/// while preserving all unformatted file paths, summaries, and parse/config errors.
fn compact_oxfmt(input: &str) -> String {
    let mut files: Vec<String> = Vec::new();
    let mut other = String::new();
    let mut saw_oxfmt = false;

    for raw_line in input.lines() {
        let trimmed = clean_line(raw_line).trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "Checking formatting..." {
            saw_oxfmt = true;
            continue;
        }
        if trimmed.contains("All matched files use the correct format") {
            return "oxfmt --check: ok (all files formatted)\n".to_string();
        }
        if trimmed.starts_with("Format issues found") {
            saw_oxfmt = true;
            continue;
        }
        if trimmed.starts_with("Finished in ") {
            saw_oxfmt = true;
            other.push_str(trimmed);
            other.push('\n');
            continue;
        }
        // Unformatted file path lines (no spaces, contains path sep or dot extension).
        if !trimmed.contains(' ') && (trimmed.contains('/') || trimmed.contains('.')) {
            files.push(trimmed.to_string());
            continue;
        }
        other.push_str(trimmed);
        other.push('\n');
    }

    if !saw_oxfmt {
        return input.to_string();
    }

    let mut out = String::new();
    if !files.is_empty() {
        out.push_str(&format!(
            "oxfmt --check: {} file(s) need formatting\n",
            files.len()
        ));
        for f in files {
            out.push_str(&format!("  {f}\n"));
        }
    }
    out.push_str(&other);
    out
}

/// Compacts `prettier --check`, handling Prettier's inline `path[warn] path` output when piped.
fn compact_prettier(input: &str) -> String {
    let mut files: Vec<String> = Vec::new();
    let mut other = String::new();
    let mut saw_prettier = false;

    for raw_line in input.lines() {
        let trimmed = clean_line(raw_line).trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "Checking formatting..." {
            saw_prettier = true;
            continue;
        }
        if trimmed.contains("All matched files use Prettier code style!") {
            return "prettier --check: ok (all files formatted)\n".to_string();
        }
        if let Some((_, rest)) = trimmed.split_once("[warn] ") {
            saw_prettier = true;
            if rest.contains("Code style issues found") {
                continue;
            }
            let r = rest.trim();
            if r.starts_with("Ignored unknown option")
                || r.starts_with("Unknown option")
                || r.starts_with("Deprecated")
            {
                other.push_str(trimmed);
                other.push('\n');
                continue;
            }
            files.push(r.to_string());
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

fn fmt_line_list(lines: &[String]) -> String {
    if lines.len() <= 8 {
        lines.join(", ")
    } else {
        format!("{}, +{} more", lines[..8].join(", "), lines.len() - 8)
    }
}

/// Parses `src/a.ts(10,5): error TS2322: msg` or `src/a.ts:10:5 - error TS2322: msg`.
fn parse_tsc_header(trimmed: &str) -> Option<(&str, &str, &str, &str)> {
    let (prefix, rest) = if let Some((p, r)) = trimmed.split_once("): error TS") {
        (p, r)
    } else if let Some((p, r)) = trimmed.split_once(" - error TS") {
        (p, r)
    } else {
        return None;
    };
    let (code_digits, msg) = rest.split_once(": ")?;
    if code_digits.is_empty() || !code_digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let code_end_check = trimmed
        .find("error TS")
        .or_else(|| trimmed.find(" - error TS"))
        .map(|i| {
            let start = trimmed[i..].find("TS").map(|t| i + t).unwrap_or(i);
            (start, start + 2 + code_digits.len())
        });
    let code = match code_end_check {
        Some((s, e))
            if e <= trimmed.len() && trimmed.is_char_boundary(s) && trimmed.is_char_boundary(e) =>
        {
            &trimmed[s..e]
        }
        _ => return None,
    };

    let (file, line_no) = if let Some((f, lc)) = prefix.rsplit_once('(') {
        let l = lc.split(',').next().unwrap_or("");
        (f, l)
    } else {
        let mut parts = prefix.rsplitn(3, ':');
        let _col = parts.next();
        let line = parts.next().unwrap_or("");
        let file = parts.next().unwrap_or(prefix);
        (file, line)
    };
    if line_no.is_empty() || !line_no.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((file, line_no, code, msg))
}

fn is_tsc_pretty_gutter(trimmed: &str) -> bool {
    if let Some((num, rest)) = trimmed.split_once(' ')
        && !num.is_empty()
        && num.chars().all(|c| c.is_ascii_digit())
    {
        return !rest.contains("error TS") && !rest.contains("warning TS");
    }
    !trimmed.is_empty() && trimmed.chars().all(|c| c == '~' || c == '^' || c == ' ')
}

fn is_eslint_file_header(trimmed: &str) -> bool {
    if trimmed.contains('/') || trimmed.contains('\\') {
        return true;
    }
    let low = trimmed.to_ascii_lowercase();
    [
        ".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".mts", ".cts", ".vue", ".svelte", ".json",
    ]
    .iter()
    .any(|ext| low.ends_with(ext))
}

/// Parses `10:5  error  'x' is unused  no-unused-vars` into `(line, severity, msg, rule)`.
fn parse_eslint_issue(trimmed: &str) -> Option<(&str, &str, String, &str)> {
    let parts = crate::transformer::split_multi_space(trimmed);
    if parts.len() < 4 {
        return None;
    }
    let (line_no, col) = parts[0].split_once(':')?;
    if line_no.is_empty()
        || col.is_empty()
        || !line_no.chars().all(|c| c.is_ascii_digit())
        || !col.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let severity = parts[1];
    if severity != "error" && severity != "warning" {
        return None;
    }
    let msg = parts[2..parts.len() - 1].join("  ");
    Some((line_no, severity, msg, parts[parts.len() - 1]))
}

/// Parses `src/a.js:1:1 lint/style/useConst  FIXABLE  ━━━` into `(file, line, rule, fixable)`.
fn parse_biome_header(trimmed: &str) -> Option<(&str, &str, &str, bool)> {
    if !trimmed.contains('━') {
        return None;
    }
    let before_bar = trimmed.split('━').next()?.trim();
    let mut tokens = before_bar.split_whitespace();
    let loc = tokens.next()?;
    let rule = tokens.next()?;
    let mut parts = loc.rsplitn(3, ':');
    let col = parts.next()?;
    let line_no = parts.next()?;
    let file = parts.next()?;
    if line_no.is_empty()
        || col.is_empty()
        || !line_no.chars().all(|c| c.is_ascii_digit())
        || !col.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let fixable = before_bar.contains("FIXABLE");
    Some((file, line_no, rule, fixable))
}

fn bump_count(counts: &mut Vec<(String, usize)>, key: &str) {
    if let Some((_, n)) = counts.iter_mut().find(|(k, _)| k == key) {
        *n += 1;
    } else {
        counts.push((key.to_string(), 1));
    }
}
