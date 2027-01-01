//! Zero-dependency structural code orientation (`tkr outline` and `tkr map`).
//!
//! Designed to cut blind full-file `Read` tokens (the largest token sink in everyday coding
//! sessions) without ever mutating `Read` or risking `Edit` mismatches:
//! - `tkr outline <file...>`: extracts exact 1-indexed line numbers and declaration signatures
//!   across Rust, TypeScript/JavaScript, Python, Go, Java/Kotlin/C#, C/C++, Shell, and Markdown.
//! - `tkr map [dir]`: builds a compact, bounded (`<= 4 KB` default), noise-pruned repository
//!   symbol map on demand so agents orient in 1 turn without bloating `AGENTS.md`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

const DEFAULT_MAX_SYMBOLS: usize = 120;
const DEFAULT_MAP_DEPTH: usize = 4;
const DEFAULT_MAP_FILES: usize = 60;
const DEFAULT_MAP_BYTES: usize = 4096;
const MAX_SIG_CHARS: usize = 100;
const MAX_FILE_READ_BYTES: u64 = 2 * 1024 * 1024;

const NOISE_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "dist",
    "build",
    ".next",
    ".nuxt",
    ".venv",
    "venv",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    "vendor",
    "coverage",
    ".cache",
    ".turbo",
    ".parcel-cache",
    ".idea",
    ".vscode",
    "out",
    "pkg",
];

/// A single extracted symbol declaration with 1-indexed line range and nesting depth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolEntry {
    pub line: usize,
    pub end_line: usize,
    pub indent: usize,
    pub name: String,
    pub signature: String,
    pub exported: bool,
}

/// Extracted outline for a single source file.
#[derive(Debug, Clone)]
pub struct FileOutline {
    pub path: String,
    pub total_lines: usize,
    pub symbols: Vec<SymbolEntry>,
    pub truncated: usize,
}

/// Entrypoint for `tkr outline <file...> [--max-symbols N] [--json]`.
pub fn run_outline(args: &[String]) -> i32 {
    if args.is_empty() || args.iter().any(|a| matches!(a.as_str(), "--help" | "-h")) {
        println!(
            "Usage: tkr outline <file...> [--max-symbols N] [--json]\n\n\
             Extracts compact symbol declarations with 1-indexed line numbers so agents\n\
             can do targeted line-range reads instead of dumping entire files."
        );
        return if args.is_empty() { 2 } else { 0 };
    }

    let mut max_symbols = DEFAULT_MAX_SYMBOLS;
    let mut as_json = false;
    let mut paths: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--json" => as_json = true,
            "--max-symbols" => {
                let Some(raw) = args.get(i + 1) else {
                    eprintln!("tkr outline: missing value for --max-symbols");
                    return 2;
                };
                match raw.parse::<usize>() {
                    Ok(v) if v >= 1 => max_symbols = v.clamp(1, 1000),
                    _ => {
                        eprintln!(
                            "tkr outline: invalid --max-symbols value '{raw}' (expected a positive integer)"
                        );
                        return 2;
                    }
                }
                i += 1;
            }
            _ if arg.starts_with("--max-symbols=") => {
                let raw = &arg["--max-symbols=".len()..];
                match raw.parse::<usize>() {
                    Ok(v) if v >= 1 => max_symbols = v.clamp(1, 1000),
                    _ => {
                        eprintln!(
                            "tkr outline: invalid --max-symbols value '{raw}' (expected a positive integer)"
                        );
                        return 2;
                    }
                }
            }
            s if s.starts_with('-') => {
                let flags = ["--max-symbols", "--json", "--help"];
                if let Some(sug) = crate::ui::did_you_mean(s, &flags) {
                    eprintln!("tkr outline: unknown option '{s}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr outline: unknown option '{s}'");
                }
                return 2;
            }
            p => paths.push(p.to_string()),
        }
        i += 1;
    }

    if paths.is_empty() {
        eprintln!("tkr outline: specify at least one file path");
        return 2;
    }

    let mut outlines = Vec::new();
    let mut had_err = false;
    for raw_path in &paths {
        match outline_file(Path::new(raw_path), max_symbols) {
            Ok(o) => outlines.push(o),
            Err(e) => {
                eprintln!("tkr outline: {raw_path}: {e}");
                had_err = true;
            }
        }
    }

    if as_json {
        let items: Vec<Value> = outlines.iter().map(outline_to_json).collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "files": items })).unwrap()
        );
    } else {
        for (idx, o) in outlines.iter().enumerate() {
            if idx > 0 {
                println!();
            }
            print!("{}", format_file_outline(o));
        }
    }

    if had_err && outlines.is_empty() { 1 } else { 0 }
}

/// Entrypoint for `tkr map [dir] [--depth N] [--max-files N] [--max-bytes N] [--json]`.
pub fn run_map(args: &[String]) -> i32 {
    if args.iter().any(|a| matches!(a.as_str(), "--help" | "-h")) {
        println!(
            "Usage: tkr map [dir] [--depth N] [--max-files N] [--max-bytes N] [--json]\n\n\
             Prints a bounded, noise-pruned repository map with file line counts and top\n\
             symbols so agents can orient in a single turn."
        );
        return 0;
    }

    let mut root = PathBuf::from(".");
    let mut max_depth = DEFAULT_MAP_DEPTH;
    let mut max_files = DEFAULT_MAP_FILES;
    let mut max_bytes = DEFAULT_MAP_BYTES;
    let mut as_json = false;

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--json" => as_json = true,
            "--depth" | "--max-files" | "--max-bytes" => {
                let Some(raw) = args.get(i + 1) else {
                    eprintln!("tkr map: missing value for {arg}");
                    return 2;
                };
                let Ok(v) = raw.parse::<usize>() else {
                    eprintln!("tkr map: invalid {arg} value '{raw}' (expected a positive integer)");
                    return 2;
                };
                if v == 0 {
                    eprintln!("tkr map: invalid {arg} value '{raw}' (expected a positive integer)");
                    return 2;
                }
                match arg {
                    "--depth" => max_depth = v.clamp(1, 12),
                    "--max-files" => max_files = v.clamp(1, 500),
                    "--max-bytes" => max_bytes = v.clamp(512, 65_536),
                    _ => unreachable!(),
                }
                i += 1;
            }
            _ if arg.starts_with("--depth=")
                || arg.starts_with("--max-files=")
                || arg.starts_with("--max-bytes=") =>
            {
                let (flag, raw) = arg.split_once('=').unwrap();
                let Ok(v) = raw.parse::<usize>() else {
                    eprintln!(
                        "tkr map: invalid {flag} value '{raw}' (expected a positive integer)"
                    );
                    return 2;
                };
                if v == 0 {
                    eprintln!(
                        "tkr map: invalid {flag} value '{raw}' (expected a positive integer)"
                    );
                    return 2;
                }
                match flag {
                    "--depth" => max_depth = v.clamp(1, 12),
                    "--max-files" => max_files = v.clamp(1, 500),
                    "--max-bytes" => max_bytes = v.clamp(512, 65_536),
                    _ => unreachable!(),
                }
            }
            s if s.starts_with('-') => {
                let flags = ["--depth", "--max-files", "--max-bytes", "--json", "--help"];
                if let Some(sug) = crate::ui::did_you_mean(s, &flags) {
                    eprintln!("tkr map: unknown option '{s}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr map: unknown option '{s}'");
                }
                return 2;
            }
            dir => root = PathBuf::from(dir),
        }
        i += 1;
    }

    match render_repo_map(&root, max_depth, max_files, max_bytes, as_json) {
        Ok(text) => {
            print!("{text}");
            0
        }
        Err(e) => {
            eprintln!("tkr map: {}: {e}", root.display());
            1
        }
    }
}

/// Extracts a structural outline from a file on disk.
pub fn outline_file(path: &Path, max_symbols: usize) -> io::Result<FileOutline> {
    let meta = fs::metadata(path)?;
    if meta.len() > MAX_FILE_READ_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "file exceeds {} MB outline limit",
                MAX_FILE_READ_BYTES / (1024 * 1024)
            ),
        ));
    }
    let content = fs::read_to_string(path)?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let total_lines = content.lines().count();
    let mut all = extract_symbols(&ext, &content);
    compute_end_lines(&ext, &content, &mut all);
    let truncated = all.len().saturating_sub(max_symbols);
    all.truncate(max_symbols);
    Ok(FileOutline {
        path: path.to_string_lossy().replace('\\', "/"),
        total_lines,
        symbols: all,
        truncated,
    })
}

/// Formats a [`FileOutline`] into a compact, token-efficient text view.
pub fn format_file_outline(o: &FileOutline) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "{} ({} lines · {} symbols)\n",
        o.path,
        o.total_lines,
        o.symbols.len() + o.truncated
    ));
    if o.symbols.is_empty() {
        out.push_str("  (no top-level symbols detected)\n");
        return out;
    }
    let width = o
        .symbols
        .iter()
        .map(|s| {
            if s.end_line > s.line {
                format!("L{}-{}", s.line, s.end_line).len()
            } else {
                format!("L{}", s.line).len()
            }
        })
        .max()
        .unwrap_or(2)
        .max(3);
    for sym in &o.symbols {
        let pad = "  ".repeat(sym.indent.min(3));
        let label = if sym.end_line > sym.line {
            format!("L{}-{}", sym.line, sym.end_line)
        } else {
            format!("L{}", sym.line)
        };
        out.push_str(&format!(
            "  {label:<width$} {pad}{}\n",
            sym.signature,
            width = width
        ));
    }
    if o.truncated > 0 {
        out.push_str(&format!(
            "  ... (+{} more symbols omitted; pass --max-symbols to raise cap)\n",
            o.truncated
        ));
    }
    out
}

fn outline_to_json(o: &FileOutline) -> Value {
    json!({
        "path": o.path,
        "total_lines": o.total_lines,
        "truncated": o.truncated,
        "symbols": o.symbols.iter().map(|s| json!({
            "line": s.line,
            "end_line": s.end_line,
            "indent": s.indent,
            "name": s.name,
            "signature": s.signature,
            "exported": s.exported,
        })).collect::<Vec<_>>()
    })
}

/// Builds a compact, bounded repository map under `root`.
pub fn render_repo_map(
    root: &Path,
    max_depth: usize,
    max_files: usize,
    max_bytes: usize,
    as_json: bool,
) -> io::Result<String> {
    if !root.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "not a readable directory",
        ));
    }

    let mut files = Vec::new();
    collect_source_files(root, root, 0, max_depth, max_files * 2, &mut files);
    files.sort();

    let total_found = files.len();
    let mut entries = Vec::new();
    let mut out = String::new();
    let mut omitted = 0usize;

    for (idx, rel) in files.iter().enumerate() {
        if entries.len() >= max_files {
            omitted = total_found - idx;
            break;
        }
        let full = root.join(rel);
        let Ok(o) = outline_file(&full, 40) else {
            continue;
        };
        // Prefer exported symbols first, then fill with top-level declarations.
        let mut names: Vec<String> = Vec::new();
        for sym in o
            .symbols
            .iter()
            .filter(|s| s.exported && !s.name.is_empty())
        {
            if !names.contains(&sym.name) {
                names.push(sym.name.clone());
            }
        }
        for sym in o
            .symbols
            .iter()
            .filter(|s| !s.exported && !s.name.is_empty())
        {
            if !names.contains(&sym.name) {
                names.push(sym.name.clone());
            }
        }
        let total_syms = names.len();
        let shown: Vec<String> = names.into_iter().take(6).collect();
        let extra = total_syms.saturating_sub(shown.len());

        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let line = if shown.is_empty() {
            format!("{rel_str} ({}L)\n", o.total_lines)
        } else if extra > 0 {
            format!(
                "{rel_str} ({}L): {} (+{extra})\n",
                o.total_lines,
                shown.join(", ")
            )
        } else {
            format!("{rel_str} ({}L): {}\n", o.total_lines, shown.join(", "))
        };

        if !as_json && out.len() + line.len() + 64 > max_bytes && !entries.is_empty() {
            omitted = total_found - idx;
            break;
        }
        out.push_str(&line);
        entries.push(json!({
            "path": rel_str,
            "lines": o.total_lines,
            "symbols": shown,
            "extra_symbols": extra,
        }));
    }

    if as_json {
        return Ok(serde_json::to_string_pretty(&json!({
            "root": root.to_string_lossy(),
            "files": entries,
            "omitted_files": omitted,
        }))
        .unwrap()
            + "\n");
    }

    if out.is_empty() {
        out.push_str("(no recognized source files found)\n");
    } else if omitted > 0 {
        out.push_str(&format!(
            "[+{omitted} more files omitted; narrow with `tkr map <subdir>`]\n"
        ));
    }
    Ok(out)
}

fn collect_source_files(
    root: &Path,
    dir: &Path,
    depth: usize,
    max_depth: usize,
    limit: usize,
    out: &mut Vec<PathBuf>,
) {
    if depth > max_depth || out.len() >= limit {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    children.sort();

    for path in children {
        if out.len() >= limit {
            break;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if path.is_dir() {
            if name.starts_with('.') || NOISE_DIRS.contains(&name) {
                continue;
            }
            collect_source_files(root, &path, depth + 1, max_depth, limit, out);
        } else if path.is_file() {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if is_supported_code_ext(&ext)
                && let Ok(rel) = path.strip_prefix(root)
            {
                out.push(rel.to_path_buf());
            }
        }
    }
}

fn is_supported_code_ext(ext: &str) -> bool {
    matches!(
        ext,
        "rs" | "py"
            | "pyi"
            | "ts"
            | "tsx"
            | "mts"
            | "cts"
            | "js"
            | "jsx"
            | "mjs"
            | "cjs"
            | "go"
            | "java"
            | "kt"
            | "cs"
            | "c"
            | "h"
            | "cc"
            | "cpp"
            | "hpp"
            | "sh"
            | "bash"
            | "zsh"
    )
}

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
                    let (delta, opened) =
                        scan_delimiters_ignoring_literals(scan, open_ch, close_ch);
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
fn scan_delimiters_ignoring_literals(line: &str, open_ch: u8, close_ch: u8) -> (i32, bool) {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    let mut delta = 0i32;
    let mut saw_open = false;
    let mut in_str: Option<u8> = None;
    let mut in_block_comment = false;

    while i < bytes.len() {
        let b = bytes[i];
        if in_block_comment {
            if b == b'*' && bytes.get(i + 1) == Some(&b'/') {
                in_block_comment = false;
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
            in_block_comment = true;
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
