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

mod extract;

pub use extract::{compute_end_lines, extract_symbols};

const DEFAULT_MAX_SYMBOLS: usize = 120;
const DEFAULT_MAP_DEPTH: usize = 4;
const DEFAULT_MAP_FILES: usize = 60;
const DEFAULT_MAP_BYTES: usize = 4096;
pub(super) const MAX_SIG_CHARS: usize = 100;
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
