//! Language-specific symbol extraction and end-line range scanning for `tkr outline`.

use super::{MAX_SIG_CHARS, SymbolEntry};

/// Extracts language-specific declarations with 1-indexed line numbers from source text.
pub fn extract_symbols(ext: &str, content: &str) -> Vec<SymbolEntry> {
    match ext {
        "rs" => extract_rust(content),
        "py" | "pyi" => extract_python(content),
        "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" => extract_js_ts(content),
        "go" => extract_go(content),
        "java" | "kt" | "cs" => extract_jvm_cs(content),
        "c" | "h" | "cc" | "cpp" | "hpp" => extract_c_cpp(content),
        "sh" | "bash" | "zsh" => extract_shell(content),
        "md" | "markdown" => extract_markdown(content),
        _ => Vec::new(),
    }
}

fn truncate_sig(s: &str) -> String {
    let cleaned = s.trim().trim_end_matches('{').trim();
    if cleaned.chars().count() <= MAX_SIG_CHARS {
        return cleaned.to_string();
    }
    let mut out = String::with_capacity(MAX_SIG_CHARS + 3);
    for (idx, ch) in cleaned.chars().enumerate() {
        if idx >= MAX_SIG_CHARS - 3 {
            out.push_str("...");
            break;
        }
        out.push(ch);
    }
    out
}

fn leading_indent_level(line: &str) -> usize {
    let mut cols = 0usize;
    for b in line.bytes() {
        match b {
            b' ' => cols += 1,
            b'\t' => cols += 4,
            _ => break,
        }
    }
    cols / 4
}

fn first_ident(s: &str) -> String {
    s.trim_start()
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '$')
        .collect()
}

fn extract_rust(content: &str) -> Vec<SymbolEntry> {
    let mut syms = Vec::new();
    let mut in_block_comment = false;

    for (idx, raw_line) in content.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if in_block_comment {
            if trimmed.contains("*/") {
                in_block_comment = false;
            }
            continue;
        }
        if trimmed.starts_with("/*") && !trimmed.contains("*/") {
            in_block_comment = true;
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with('#') {
            continue;
        }

        let indent = leading_indent_level(raw_line);
        if indent > 2 {
            continue;
        }

        let (exported, rest) = strip_rust_vis(trimmed);
        let rest = strip_rust_fn_modifiers(rest);

        let name = if let Some(after) = rest.strip_prefix("fn ") {
            first_ident(after)
        } else if let Some(after) = rest.strip_prefix("struct ") {
            first_ident(after)
        } else if let Some(after) = rest.strip_prefix("enum ") {
            first_ident(after)
        } else if let Some(after) = rest.strip_prefix("trait ") {
            first_ident(after)
        } else if let Some(after) = rest.strip_prefix("mod ") {
            first_ident(after)
        } else if let Some(after) = rest.strip_prefix("type ") {
            first_ident(after)
        } else if let Some(after) = rest.strip_prefix("const ") {
            first_ident(after)
        } else if let Some(after) = rest.strip_prefix("static ") {
            let after = after.strip_prefix("mut ").unwrap_or(after).trim_start();
            first_ident(after)
        } else if let Some(after) = rest.strip_prefix("macro_rules! ") {
            first_ident(after)
        } else if rest.starts_with("impl ") || rest.starts_with("impl<") {
            rest.trim_start_matches("impl")
                .trim_end_matches('{')
                .trim()
                .to_string()
        } else {
            continue;
        };

        if name.is_empty() {
            continue;
        }
        syms.push(SymbolEntry {
            line: line_no,
            end_line: line_no,
            indent: if rest.starts_with("impl") { 0 } else { indent },
            name,
            signature: truncate_sig(trimmed),
            exported,
        });
    }
    syms
}

fn strip_rust_vis(s: &str) -> (bool, &str) {
    if let Some(rest) = s.strip_prefix("pub(")
        && let Some(close) = rest.find(')')
    {
        return (false, rest[close + 1..].trim_start());
    }
    if let Some(rest) = s.strip_prefix("pub ") {
        return (true, rest.trim_start());
    }
    (false, s)
}

fn strip_rust_fn_modifiers(mut s: &str) -> &str {
    loop {
        let next = s
            .strip_prefix("async ")
            .or_else(|| s.strip_prefix("unsafe "))
            .or_else(|| {
                s.strip_prefix("const ").filter(|r| {
                    let t = r.trim_start();
                    t.starts_with("fn ")
                        || t.starts_with("unsafe ")
                        || t.starts_with("async ")
                        || t.starts_with("extern ")
                })
            })
            .or_else(|| s.strip_prefix("default "));
        if let Some(n) = next {
            s = n.trim_start();
        } else if let Some(after_extern) = s.strip_prefix("extern ") {
            let after_abi = if let Some(q) = after_extern.strip_prefix('"') {
                q.find('"')
                    .map(|i| q[i + 1..].trim_start())
                    .unwrap_or(after_extern)
            } else {
                after_extern
            };
            s = after_abi;
        } else {
            return s;
        }
    }
}

fn extract_python(content: &str) -> Vec<SymbolEntry> {
    let mut syms = Vec::new();
    for (idx, raw_line) in content.lines().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = leading_indent_level(raw_line);
        if indent > 2 {
            continue;
        }
        let name = if let Some(after) = trimmed.strip_prefix("class ") {
            first_ident(after)
        } else if let Some(after) = trimmed.strip_prefix("async def ") {
            first_ident(after)
        } else if let Some(after) = trimmed.strip_prefix("def ") {
            first_ident(after)
        } else if indent == 0
            && let Some((lhs, _)) = trimmed.split_once('=')
            && !lhs.contains('!')
            && !lhs.contains('<')
            && !lhs.contains('>')
            && {
                let id = lhs.trim();
                id.len() >= 3
                    && id
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
                    && id.chars().next().is_some_and(|c| c.is_ascii_uppercase())
            }
        {
            lhs.trim().to_string()
        } else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        let exported = indent == 0 && !name.starts_with('_');
        syms.push(SymbolEntry {
            line: idx + 1,
            end_line: idx + 1,
            indent,
            name,
            signature: truncate_sig(trimmed.trim_end_matches(':')),
            exported,
        });
    }
    syms
}

fn extract_js_ts(content: &str) -> Vec<SymbolEntry> {
    let mut syms = Vec::new();
    let mut in_block_comment = false;

    for (idx, raw_line) in content.lines().enumerate() {
        let trimmed = raw_line.trim();
        if in_block_comment {
            if trimmed.contains("*/") {
                in_block_comment = false;
            }
            continue;
        }
        if trimmed.starts_with("/*") && !trimmed.contains("*/") {
            in_block_comment = true;
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }

        let indent = leading_indent_level(raw_line);
        if indent > 1 {
            continue;
        }

        let (exported, mut rest) = if let Some(r) = trimmed.strip_prefix("export default ") {
            (true, r.trim_start())
        } else if let Some(r) = trimmed.strip_prefix("export ") {
            (true, r.trim_start())
        } else {
            (false, trimmed)
        };
        rest = rest.strip_prefix("declare ").unwrap_or(rest).trim_start();
        rest = rest.strip_prefix("abstract ").unwrap_or(rest).trim_start();
        rest = rest.strip_prefix("async ").unwrap_or(rest).trim_start();

        let name = if let Some(after) = rest.strip_prefix("function ") {
            first_ident(after.trim_start_matches('*'))
        } else if let Some(after) = rest.strip_prefix("class ") {
            first_ident(after)
        } else if let Some(after) = rest.strip_prefix("interface ") {
            first_ident(after)
        } else if let Some(after) = rest.strip_prefix("type ") {
            first_ident(after)
        } else if let Some(after) = rest.strip_prefix("enum ") {
            first_ident(after)
        } else if let Some(after) = rest.strip_prefix("const ") {
            if exported
                || after.contains("=>")
                || after.contains("function(")
                || after.contains("function (")
            {
                first_ident(after)
            } else {
                continue;
            }
        } else {
            continue;
        };

        if name.is_empty() {
            continue;
        }
        syms.push(SymbolEntry {
            line: idx + 1,
            end_line: idx + 1,
            indent,
            name,
            signature: truncate_sig(trimmed),
            exported,
        });
    }
    syms
}

fn extract_go(content: &str) -> Vec<SymbolEntry> {
    let mut syms = Vec::new();
    for (idx, raw_line) in content.lines().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        let name = if let Some(after) = trimmed.strip_prefix("func ") {
            if let Some(after_recv) = after.strip_prefix('(')
                && let Some(close) = after_recv.find(')')
            {
                first_ident(after_recv[close + 1..].trim_start())
            } else {
                first_ident(after)
            }
        } else if let Some(after) = trimmed.strip_prefix("type ") {
            first_ident(after)
        } else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        let exported = name.chars().next().is_some_and(|c| c.is_ascii_uppercase());
        syms.push(SymbolEntry {
            line: idx + 1,
            end_line: idx + 1,
            indent: 0,
            name,
            signature: truncate_sig(trimmed),
            exported,
        });
    }
    syms
}

fn extract_jvm_cs(content: &str) -> Vec<SymbolEntry> {
    let mut syms = Vec::new();
    for (idx, raw_line) in content.lines().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with('*') {
            continue;
        }
        let indent = leading_indent_level(raw_line);
        if indent > 1 {
            continue;
        }
        let exported = trimmed.starts_with("public ");
        let mut rest = trimmed;
        for kw in [
            "public ",
            "private ",
            "protected ",
            "internal ",
            "static ",
            "final ",
            "abstract ",
            "sealed ",
            "data ",
            "open ",
            "override ",
            "suspend ",
            "async ",
        ] {
            if let Some(r) = rest.strip_prefix(kw) {
                rest = r.trim_start();
            }
        }
        let name = if let Some(after) = rest
            .strip_prefix("class ")
            .or_else(|| rest.strip_prefix("interface "))
            .or_else(|| rest.strip_prefix("enum "))
            .or_else(|| rest.strip_prefix("record "))
            .or_else(|| rest.strip_prefix("struct "))
            .or_else(|| rest.strip_prefix("fun "))
        {
            first_ident(after)
        } else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        syms.push(SymbolEntry {
            line: idx + 1,
            end_line: idx + 1,
            indent,
            name,
            signature: truncate_sig(trimmed),
            exported,
        });
    }
    syms
}

fn extract_c_cpp(content: &str) -> Vec<SymbolEntry> {
    let mut syms = Vec::new();
    for (idx, raw_line) in content.lines().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with('#') {
            continue;
        }
        if raw_line.starts_with(' ') || raw_line.starts_with('\t') {
            continue;
        }
        let name = if let Some(after) = trimmed
            .strip_prefix("struct ")
            .or_else(|| trimmed.strip_prefix("class "))
            .or_else(|| trimmed.strip_prefix("enum "))
            .or_else(|| trimmed.strip_prefix("namespace "))
        {
            first_ident(after.strip_prefix("class ").unwrap_or(after))
        } else if trimmed.contains('(')
            && !trimmed.ends_with(';')
            && !trimmed.starts_with("if")
            && !trimmed.starts_with("for")
            && !trimmed.starts_with("while")
            && !trimmed.starts_with("switch")
        {
            let before_paren = trimmed.split('(').next().unwrap_or("").trim_end();
            let cand = before_paren
                .split_whitespace()
                .last()
                .unwrap_or("")
                .trim_start_matches(['*', '&']);
            cand.to_string()
        } else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        syms.push(SymbolEntry {
            line: idx + 1,
            end_line: idx + 1,
            indent: 0,
            name,
            signature: truncate_sig(trimmed),
            exported: !trimmed.starts_with("static "),
        });
    }
    syms
}

fn extract_shell(content: &str) -> Vec<SymbolEntry> {
    let mut syms = Vec::new();
    for (idx, raw_line) in content.lines().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let name = if let Some(after) = trimmed.strip_prefix("function ") {
            first_ident(after)
        } else if let Some(before) = trimmed
            .strip_suffix("() {")
            .or_else(|| trimmed.strip_suffix("(){"))
        {
            first_ident(before)
        } else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        syms.push(SymbolEntry {
            line: idx + 1,
            end_line: idx + 1,
            indent: 0,
            name,
            signature: truncate_sig(trimmed),
            exported: true,
        });
    }
    syms
}

fn extract_markdown(content: &str) -> Vec<SymbolEntry> {
    let mut syms = Vec::new();
    let mut in_fence = false;
    for (idx, raw_line) in content.lines().enumerate() {
        let trimmed = raw_line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
        if (1..=3).contains(&hashes) && trimmed.as_bytes().get(hashes) == Some(&b' ') {
            let title = trimmed[hashes + 1..].trim();
            if !title.is_empty() {
                syms.push(SymbolEntry {
                    line: idx + 1,
                    end_line: idx + 1,
                    indent: hashes - 1,
                    name: title.to_string(),
                    signature: truncate_sig(trimmed),
                    exported: hashes <= 2,
                });
            }
        }
    }
    syms
}

/// Computes `end_line` spans for extracted symbols using brace matching, Python indentation,
/// or heading boundaries so callers can read exact declarations with `StartLine`/`EndLine`.
pub fn compute_end_lines(ext: &str, content: &str, syms: &mut [SymbolEntry]) {
    if syms.is_empty() {
        return;
    }
    let lines: Vec<&str> = content.lines().collect();
    let total = lines.len();
    match ext {
        "py" | "pyi" => {
            for sym in syms.iter_mut() {
                let start_idx = sym.line.saturating_sub(1);
                let base_indent = lines
                    .get(start_idx)
                    .map(|l| l.bytes().take_while(|&b| b == b' ' || b == b'\t').count())
                    .unwrap_or(0);
                let mut end = sym.line;
                for (i, line) in lines.iter().enumerate().skip(start_idx + 1) {
                    let t = line.trim();
                    if t.is_empty() || t.starts_with('#') {
                        continue;
                    }
                    let cur_indent = line
                        .bytes()
                        .take_while(|&b| b == b' ' || b == b'\t')
                        .count();
                    if cur_indent <= base_indent {
                        break;
                    }
                    end = i + 1;
                }
                sym.end_line = end.max(sym.line);
            }
        }
        "md" | "markdown" => {
            for idx in 0..syms.len() {
                let cur_indent = syms[idx].indent;
                let mut end = total;
                for next in &syms[idx + 1..] {
                    if next.indent <= cur_indent {
                        end = next.line.saturating_sub(1);
                        break;
                    }
                }
                syms[idx].end_line = end.max(syms[idx].line);
            }
        }
        _ => {
            // Brace-delimited languages (Rust, JS/TS, Go, Java/Kotlin/C#, C/C++, Shell).
            for sym in syms.iter_mut() {
                let start_idx = sym.line.saturating_sub(1);
                let mut depth: i32 = 0;
                let mut comment_depth = 0;
                let mut saw_open = false;
                let mut end = sym.line;
                for (i, line) in lines.iter().enumerate().skip(start_idx) {
                    let trimmed = line.trim();
                    // Single-line statement (`mod foo;`, `type X = Y;`, `const FOO: i32 = 1;`).
                    if !saw_open
                        && i == start_idx
                        && trimmed.ends_with(';')
                        && !trimmed.contains('{')
                    {
                        end = i + 1;
                        break;
                    }
                    // Track bracketed Rust const/static slices (`= &[ ... ];`) starting after `= &[`
                    // so type annotations like `&[&str]` don't prematurely close depth.
                    let is_bracket_rhs = ext == "rs" && lines[start_idx].contains("= &[");
                    let (open_ch, close_ch, scan): (u8, u8, &str) = if is_bracket_rhs {
                        let s: &str = if i == start_idx {
                            line.find("= &[").map(|pos| &line[pos + 3..]).unwrap_or("")
                        } else {
                            line
                        };
                        (b'[', b']', s)
                    } else {
                        (b'{', b'}', line)
                    };
                    let (delta, opened) = scan_delimiters_ignoring_literals(
                        scan,
                        open_ch,
                        close_ch,
                        &mut comment_depth,
                        ext == "rs",
                    );
                    if opened {
                        saw_open = true;
                    }
                    depth += delta;
                    end = i + 1;
                    if saw_open && depth <= 0 {
                        break;
                    }
                    // Safety cap: non-block declarations shouldn't walk the entire file.
                    if !saw_open && i.saturating_sub(start_idx) >= 5 {
                        end = sym.line;
                        break;
                    }
                }
                sym.end_line = end.max(sym.line);
            }
        }
    }
}

/// Counts `open_ch` (+1) and `close_ch` (-1) on a single source line while skipping
/// double/single-quoted literals and `//` / `/* ... */` comments so `{`/`}` inside
/// strings or char literals (e.g. `starts_with('{')`) never break end-line detection.
fn scan_delimiters_ignoring_literals(
    line: &str,
    open_ch: u8,
    close_ch: u8,
    comment_depth: &mut usize,
    nested_comments: bool,
) -> (i32, bool) {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    let mut delta = 0i32;
    let mut saw_open = false;
    let mut in_str: Option<u8> = None;

    while i < bytes.len() {
        let b = bytes[i];
        if *comment_depth > 0 {
            if nested_comments && bytes[i..].starts_with(b"/*") {
                *comment_depth += 1;
                i += 2;
                continue;
            }
            if b == b'*' && bytes.get(i + 1) == Some(&b'/') {
                *comment_depth -= 1;
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        if let Some(q) = in_str {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                in_str = None;
            }
            i += 1;
            continue;
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            break;
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            *comment_depth = 1;
            i += 2;
            continue;
        }
        if b == b'"' || b == b'`' {
            in_str = Some(b);
            i += 1;
            continue;
        }
        // Only treat `'...'` as a char literal (skipping Rust lifetimes like `'a` or `'static`).
        if b == b'\'' {
            if bytes.get(i + 1) == Some(&b'\\') && bytes.get(i + 3) == Some(&b'\'') {
                i += 4;
                continue;
            }
            if bytes.get(i + 2) == Some(&b'\'') {
                i += 3;
                continue;
            }
        }
        if b == open_ch {
            delta += 1;
            saw_open = true;
        } else if b == close_ch {
            delta -= 1;
        }
        i += 1;
    }
    (delta, saw_open)
}
