//! Symbol-aware, budgeted, secret-redacted context packer (`tkr pack`) and
//! standalone Unix secret scrubber (`tkr redact`).
//!
//! Both commands are 100% offline, deterministic, and zero-LLM. They reuse
//! [`crate::outline`], [`crate::transformer::diff`], [`crate::transformer::redact`],
//! and [`crate::sessions`] helpers.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::json;

use crate::init;
use crate::outline;
use crate::sessions;
use crate::transformer::diff::{is_generated_noise_path, is_lockfile_path};
use crate::transformer::redact;
use crate::ui;

const DEFAULT_PACK_BUDGET_BYTES: usize = 32_000; // ~8k tokens
const MAX_READ_BYTES: u64 = 32 * 1024 * 1024;
const MAX_SINGLE_SOURCE_BYTES: u64 = 512 * 1024;
const SKIP_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "dist",
    "build",
    "out",
    ".next",
    ".nuxt",
    "__pycache__",
    ".venv",
    "venv",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    ".cargo",
    "coverage",
    "vendor",
];

// ============================================================================
// `tkr redact`
// ============================================================================

/// Result of running secret redaction over text, including per-tag hit counts.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RedactSummary {
    pub text: String,
    pub total_redactions: usize,
    pub by_kind: BTreeMap<String, usize>,
}

/// Redacts secrets unconditionally and counts newly inserted `[REDACTED:<KIND>]` tags.
pub fn redact_with_summary(input: &str) -> RedactSummary {
    let before = count_redaction_tags(input);
    let cleaned = redact::redact_secrets_always(input).into_owned();
    let after = count_redaction_tags(&cleaned);

    let mut by_kind = BTreeMap::new();
    let mut total = 0usize;
    for (kind, count) in after {
        let prev = before.get(&kind).copied().unwrap_or(0);
        let delta = count.saturating_sub(prev);
        if delta > 0 {
            total += delta;
            by_kind.insert(kind, delta);
        }
    }
    RedactSummary {
        text: cleaned,
        total_redactions: total,
        by_kind,
    }
}

fn count_redaction_tags(s: &str) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    let mut rest = s;
    while let Some(pos) = rest.find("[REDACTED:") {
        let after = &rest[pos + 10..];
        let Some(end) = after.find(']') else {
            break;
        };
        let kind = &after[..end];
        if !kind.is_empty()
            && kind
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        {
            *counts.entry(kind.to_string()).or_insert(0) += 1;
        }
        rest = &after[end + 1..];
    }
    counts
}

/// CLI entrypoint for `tkr redact [file...] [--check] [--stats] [--json]`.
pub fn run_redact(args: &[String]) -> i32 {
    let mut check_only = false;
    let mut show_stats = false;
    let mut as_json = false;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut read_stdin_explicit = false;
    let mut stop_flags = false;

    for arg in args {
        if stop_flags {
            files.push(PathBuf::from(arg));
            continue;
        }
        match arg.as_str() {
            "--" => stop_flags = true,
            "-" => read_stdin_explicit = true,
            "--help" | "-h" => {
                println!(
                    "Usage: tkr redact [file...] [options]\n\n\
                     Strips high-confidence secrets (API keys, GitHub/GitLab/Slack tokens,\n\
                     AWS/Google keys, PEM private keys, Bearer tokens) from stdin or files.\n\n\
                     Options:\n  \
                       --check     Exit 1 if any secret is detected (suppresses text output)\n  \
                       --stats     Print redaction counts to stderr\n  \
                       --json      Emit JSON summary (includes `text` unless --check)\n  \
                       -h, --help  Print help"
                );
                return 0;
            }
            "--check" => check_only = true,
            "--stats" => show_stats = true,
            "--json" => as_json = true,
            other if other.starts_with('-') => {
                let flags = ["--check", "--stats", "--json", "--help"];
                if let Some(sug) = ui::did_you_mean(other, &flags) {
                    eprintln!("tkr redact: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr redact: unknown option '{other}'");
                }
                return 2;
            }
            path => files.push(PathBuf::from(path)),
        }
    }

    if !files.is_empty() && read_stdin_explicit {
        eprintln!("tkr redact: cannot combine file paths with '-' (stdin)");
        return 2;
    }
    let raw = if files.is_empty() || read_stdin_explicit {
        let mut buf = Vec::new();
        if let Err(e) = io::stdin().take(MAX_READ_BYTES + 1).read_to_end(&mut buf) {
            eprintln!("tkr redact: failed to read stdin: {e}");
            return 1;
        }
        if buf.len() as u64 > MAX_READ_BYTES {
            eprintln!("tkr redact: input exceeds 32 MB limit");
            return 1;
        }
        String::from_utf8_lossy(&buf).into_owned()
    } else {
        let mut combined = String::new();
        for p in &files {
            if let Ok(meta) = fs::metadata(p)
                && meta.len() > MAX_READ_BYTES
            {
                eprintln!("tkr redact: '{}' exceeds 32 MB limit", p.display());
                return 1;
            }
            match fs::read(p) {
                Ok(bytes) => {
                    if bytes.len() as u64 > MAX_READ_BYTES
                        || (combined.len() + bytes.len()) as u64 > MAX_READ_BYTES
                    {
                        eprintln!("tkr redact: input exceeds 32 MB limit");
                        return 1;
                    }
                    if !combined.is_empty() && !combined.ends_with('\n') {
                        combined.push('\n');
                    }
                    combined.push_str(&String::from_utf8_lossy(&bytes));
                }
                Err(e) => {
                    eprintln!("tkr redact: failed to read '{}': {e}", p.display());
                    return 1;
                }
            }
        }
        combined
    };

    let summary = redact_with_summary(&raw);
    if show_stats {
        if summary.total_redactions == 0 {
            eprintln!("tkr redact: clean (0 secrets detected)");
        } else {
            let detail = summary
                .by_kind
                .iter()
                .map(|(k, v)| format!("{k}:{v}"))
                .collect::<Vec<_>>()
                .join(", ");
            eprintln!(
                "tkr redact: redacted {} secret(s) ({detail})",
                summary.total_redactions
            );
        }
    }

    let mut out = io::stdout().lock();
    if as_json {
        let payload = if check_only {
            json!({
                "redacted_count": summary.total_redactions,
                "by_kind": summary.by_kind,
            })
        } else {
            json!({
                "redacted_count": summary.total_redactions,
                "by_kind": summary.by_kind,
                "text": summary.text,
            })
        };
        let _ = writeln!(out, "{}", serde_json::to_string_pretty(&payload).unwrap());
    } else if !check_only {
        let _ = out.write_all(summary.text.as_bytes());
    }

    if check_only && summary.total_redactions > 0 {
        1
    } else {
        0
    }
}

// ============================================================================
// `tkr pack`
// ============================================================================

/// Options controlling [`build_pack`].
#[derive(Debug, Clone)]
pub struct PackOptions {
    pub budget_bytes: usize,
    pub full_neighbors: bool,
    pub redact_secrets: bool,
    pub exts: Vec<String>,
    pub excludes: Vec<String>,
}

impl Default for PackOptions {
    fn default() -> Self {
        Self {
            budget_bytes: DEFAULT_PACK_BUDGET_BYTES,
            full_neighbors: false,
            redact_secrets: true,
            exts: Vec::new(),
            excludes: Vec::new(),
        }
    }
}

/// Complete packed output and accounting produced by [`build_pack`].
#[derive(Debug, Default, Clone)]
pub struct PackResult {
    pub output: String,
    pub bytes: usize,
    pub est_tokens: usize,
    pub full_files: Vec<String>,
    pub outlined_files: Vec<String>,
    pub omitted_files: usize,
    pub skipped_sensitive: usize,
    pub redacted_secrets: usize,
}

/// CLI entrypoint for `tkr pack [paths...] [options]`.
pub fn run_pack(args: &[String]) -> i32 {
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut opts = PackOptions::default();
    let mut do_copy = false;
    let mut write_path: Option<PathBuf> = None;
    let mut as_json = false;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                println!(
                    "Usage: tkr pack [paths...] [options]\n\n\
                     Packs code into a single secret-redacted Markdown bundle within a token budget.\n\
                     Target files are included in full; neighbor files degrade cleanly to symbol\n\
                     outlines so functions are never chopped in half.\n\n\
                     Options:\n  \
                       --budget, -b <size>   Max size (e.g. 8k for ~8k tokens, or bytes; default: 8k)\n  \
                       --full                Include neighbor files in full while budget allows\n  \
                       --ext <rs,ts,py>      Only include files with these extensions\n  \
                       --exclude <substr>    Skip paths containing substring (repeatable)\n  \
                       --no-redact           Disable automatic secret redaction\n  \
                       --copy, -c            Copy bundle to clipboard\n  \
                       --write, -o <path>    Write bundle to a file\n  \
                       --json                Emit metadata + packed markdown as JSON\n  \
                       -h, --help            Print help"
                );
                return 0;
            }
            "--budget" | "-b" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr pack: missing value for --budget");
                    return 2;
                };
                match sessions::parse_budget_bytes(v) {
                    Some(b) => opts.budget_bytes = b,
                    None => {
                        eprintln!("tkr pack: invalid --budget '{v}' (try 4k, 8k, 16k, or >=512)");
                        return 2;
                    }
                }
                i += 1;
            }
            s if s.starts_with("--budget=") => {
                let v = &s["--budget=".len()..];
                match sessions::parse_budget_bytes(v) {
                    Some(b) => opts.budget_bytes = b,
                    None => {
                        eprintln!("tkr pack: invalid --budget '{v}' (try 4k, 8k, 16k, or >=512)");
                        return 2;
                    }
                }
            }
            "--full" => opts.full_neighbors = true,
            "--no-redact" => opts.redact_secrets = false,
            "--ext" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr pack: missing value for --ext");
                    return 2;
                };
                for part in v.split(',') {
                    let clean = part.trim().trim_start_matches('.').to_ascii_lowercase();
                    if !clean.is_empty() {
                        opts.exts.push(clean);
                    }
                }
                i += 1;
            }
            s if s.starts_with("--ext=") => {
                for part in s["--ext=".len()..].split(',') {
                    let clean = part.trim().trim_start_matches('.').to_ascii_lowercase();
                    if !clean.is_empty() {
                        opts.exts.push(clean);
                    }
                }
            }
            "--exclude" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr pack: missing value for --exclude");
                    return 2;
                };
                if !v.is_empty() {
                    opts.excludes.push(v.clone());
                }
                i += 1;
            }
            s if s.starts_with("--exclude=") => {
                let v = &s["--exclude=".len()..];
                if !v.is_empty() {
                    opts.excludes.push(v.to_string());
                }
            }
            "--copy" | "-c" => do_copy = true,
            "--write" | "-o" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("tkr pack: missing value for --write");
                    return 2;
                };
                write_path = Some(PathBuf::from(v));
                i += 1;
            }
            s if s.starts_with("--write=") => {
                let v = &s["--write=".len()..];
                if v.is_empty() {
                    eprintln!("tkr pack: missing value for --write");
                    return 2;
                }
                write_path = Some(PathBuf::from(v));
            }
            "--json" => as_json = true,
            other if other.starts_with('-') => {
                let flags = [
                    "--budget",
                    "--full",
                    "--ext",
                    "--exclude",
                    "--no-redact",
                    "--copy",
                    "--write",
                    "--json",
                    "--help",
                ];
                if let Some(sug) = ui::did_you_mean(other, &flags) {
                    eprintln!("tkr pack: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr pack: unknown option '{other}'");
                }
                return 2;
            }
            p => paths.push(PathBuf::from(p)),
        }
        i += 1;
    }

    if !opts.redact_secrets {
        eprintln!("tkr pack: warning: secret redaction disabled (--no-redact)");
    }

    let targets = if paths.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        paths
    };
    let result = match build_pack(&targets, &opts) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("tkr pack: {e}");
            return 1;
        }
    };

    if result.skipped_sensitive > 0 {
        eprintln!(
            "tkr pack: skipped {} sensitive file(s) (.env/keys/credentials)",
            result.skipped_sensitive
        );
    }
    if result.redacted_secrets > 0 {
        eprintln!(
            "tkr pack: redacted {} secret(s) in packed output",
            result.redacted_secrets
        );
    }

    if let Some(ref p) = write_path {
        if let Err(e) = init::rules::write_file_atomic(p, result.output.as_bytes()) {
            eprintln!("tkr pack: failed to write '{}': {e}", p.display());
            return 1;
        }
        eprintln!(
            "tkr pack: wrote {} ({} B, ~{} tok, {} full, {} outlined, {} omitted)",
            p.display(),
            result.bytes,
            result.est_tokens,
            result.full_files.len(),
            result.outlined_files.len(),
            result.omitted_files
        );
    }

    let mut copied = false;
    if do_copy {
        match sessions::copy_to_clipboard(&result.output) {
            Ok(tool) => {
                copied = true;
                eprintln!(
                    "tkr pack: copied {} B (~{} tok, {} full, {} outlined, {} omitted) via {tool}",
                    result.bytes,
                    result.est_tokens,
                    result.full_files.len(),
                    result.outlined_files.len(),
                    result.omitted_files
                );
            }
            Err(e) => eprintln!("tkr pack: warning: {e}"),
        }
    }

    if as_json {
        let payload = json!({
            "bytes": result.bytes,
            "est_tokens": result.est_tokens,
            "budget_bytes": opts.budget_bytes,
            "full_files": result.full_files,
            "outlined_files": result.outlined_files,
            "omitted_files": result.omitted_files,
            "skipped_sensitive": result.skipped_sensitive,
            "redacted_secrets": result.redacted_secrets,
            "copied": copied,
            "output": result.output,
        });
        let _ = writeln!(
            io::stdout().lock(),
            "{}",
            serde_json::to_string_pretty(&payload).unwrap()
        );
        return 0;
    }

    if !copied && write_path.is_none() {
        let _ = io::stdout().lock().write_all(result.output.as_bytes());
    }
    0
}

/// Builds a symbol-aware, budgeted, redacted Markdown bundle from `targets`.
pub fn build_pack(targets: &[PathBuf], opts: &PackOptions) -> Result<PackResult, String> {
    let mut explicit_files: Vec<(String, PathBuf)> = Vec::new();
    let mut neighbor_files: Vec<(String, PathBuf)> = Vec::new();
    let mut seen: std::collections::BTreeSet<PathBuf> = std::collections::BTreeSet::new();
    let mut skipped_sensitive = 0usize;

    for target in targets {
        if !target.exists() {
            return Err(format!("path not found: '{}'", target.display()));
        }
        if target.is_file() {
            let disp = clean_display_path(target);
            if redact::is_sensitive_filename(&disp) {
                skipped_sensitive += 1;
                continue;
            }
            if matches_filters(&disp, opts) && seen.insert(canonical_or_self(target)) {
                explicit_files.push((disp, target.clone()));
            }
            continue;
        }
        let discovered = list_dir_files(target);
        for path in discovered {
            let disp = clean_display_path(&path);
            if redact::is_sensitive_filename(&disp) {
                skipped_sensitive += 1;
                continue;
            }
            if !matches_filters(&disp, opts) || is_noise_pack_file(&disp) {
                continue;
            }
            if seen.insert(canonical_or_self(&path)) {
                neighbor_files.push((disp, path));
            }
        }
    }

    // Prioritize source code -> manifests/README -> tests when packing directories.
    neighbor_files.sort_by(|(a, _), (b, _)| file_priority(a).cmp(&file_priority(b)).then(a.cmp(b)));

    let mut out = String::from("# Packed Context\n\n");
    let mut res = PackResult {
        skipped_sensitive,
        ..PackResult::default()
    };
    let footer_reserve = 140usize;
    let body_budget = opts.budget_bytes.saturating_sub(footer_reserve);

    // Pass 1: Explicit target files (full body first, outline fallback if too large — never chop mid-function).
    for (disp, path) in &explicit_files {
        if !append_file_block(
            &mut out,
            disp,
            path,
            body_budget,
            true,
            opts.redact_secrets,
            &mut res,
        ) {
            res.omitted_files += 1;
        }
    }

    // Pass 2: Neighbor files (outline skeletons by default, or full bodies with `--full`).
    for (disp, path) in &neighbor_files {
        if out.len() + 64 >= body_budget {
            res.omitted_files += 1;
            continue;
        }
        if !append_file_block(
            &mut out,
            disp,
            path,
            body_budget,
            opts.full_neighbors,
            opts.redact_secrets,
            &mut res,
        ) {
            res.omitted_files += 1;
        }
    }

    let footer = if res.omitted_files > 0 {
        format!(
            "---\n_Packed by `tkr pack`: {} full, {} outlined, {} omitted (budget ~{} tok)._\n",
            res.full_files.len(),
            res.outlined_files.len(),
            res.omitted_files,
            opts.budget_bytes / 4
        )
    } else {
        format!(
            "---\n_Packed by `tkr pack`: {} full, {} outlined._\n",
            res.full_files.len(),
            res.outlined_files.len()
        )
    };
    out.push_str(&footer);

    res.bytes = out.len();
    res.est_tokens = out.len() / 4;
    res.output = out;
    Ok(res)
}

fn append_file_block(
    out: &mut String,
    disp: &str,
    path: &Path,
    body_budget: usize,
    prefer_full: bool,
    do_redact: bool,
    res: &mut PackResult,
) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() > MAX_SINGLE_SOURCE_BYTES {
        return false;
    }

    if prefer_full && let Ok(raw) = fs::read(path) {
        // Skip binary payloads (null bytes in first 4 KB).
        let probe = raw.len().min(4096);
        if raw[..probe].contains(&0) {
            return false;
        }
        if let Ok(text) = std::str::from_utf8(&raw) {
            let (body, count) = maybe_redact(text, do_redact);
            let block = format_markdown_file_block(disp, lang_for_path(disp), &body, false);
            if out.len() + block.len() <= body_budget {
                res.redacted_secrets += count;
                res.full_files.push(disp.to_string());
                out.push_str(&block);
                return true;
            }
        }
    }

    // Fallback to structural outline (never slices a function body in half).
    if let Ok(fo) = outline::outline_file(path, 120)
        && !fo.symbols.is_empty()
    {
        let mut rendered = outline::format_file_outline(&fo);
        if do_redact {
            let s = redact_with_summary(&rendered);
            rendered = s.text;
            res.redacted_secrets += s.total_redactions;
        }
        let block = format_markdown_file_block(disp, "text", &rendered, true);
        if out.len() + block.len() <= body_budget {
            res.outlined_files.push(disp.to_string());
            out.push_str(&block);
            return true;
        }
        return false;
    }

    // Include small non-code config/manifest/template neighbors (e.g. Cargo.toml, .env.example)
    // when they have no outlineable symbols and fit comfortably.
    if !prefer_full
        && meta.len() <= 2_048
        && let Ok(raw) = fs::read(path)
        && !raw.contains(&0)
        && let Ok(text) = std::str::from_utf8(&raw)
    {
        let (body, count) = maybe_redact(text, do_redact);
        let block = format_markdown_file_block(disp, lang_for_path(disp), &body, false);
        if out.len() + block.len() <= body_budget {
            res.redacted_secrets += count;
            res.full_files.push(disp.to_string());
            out.push_str(&block);
            return true;
        }
    }
    false
}

fn maybe_redact(text: &str, enabled: bool) -> (String, usize) {
    if !enabled {
        return (text.to_string(), 0);
    }
    let s = redact_with_summary(text);
    (s.text, s.total_redactions)
}

fn format_markdown_file_block(disp: &str, lang: &str, body: &str, outlined: bool) -> String {
    let mut max_run = 0usize;
    let mut run = 0usize;
    for b in body.bytes() {
        if b == b'`' {
            run += 1;
            max_run = max_run.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat(max_run.max(2) + 1);
    let label = if outlined { " (outline)" } else { "" };
    let mut block = format!("## `{disp}`{label}\n\n{fence}{lang}\n");
    block.push_str(body);
    if !body.ends_with('\n') {
        block.push('\n');
    }
    block.push_str(&format!("{fence}\n\n"));
    block
}

fn list_dir_files(dir: &Path) -> Vec<PathBuf> {
    // Use `-z` (NUL-delimited) so non-ASCII and space-containing paths are never C-quoted.
    if let Ok(out) = Command::new("git")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(dir)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        && out.status.success()
    {
        let mut files = Vec::new();
        for entry in out.stdout.split(|&b| b == 0) {
            if entry.is_empty() {
                continue;
            }
            let rel = String::from_utf8_lossy(entry);
            let p = dir.join(rel.as_ref());
            if p.is_file() {
                files.push(p);
            }
        }
        return files;
    }

    let mut files = Vec::new();
    walk_dir_recursive(dir, 0, &mut files);
    files
}

fn walk_dir_recursive(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 8 || out.len() >= 1_000 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if ft.is_dir() {
            if SKIP_DIRS.contains(&name_str.as_ref()) {
                continue;
            }
            walk_dir_recursive(&path, depth + 1, out);
        } else if ft.is_file() {
            out.push(path);
        }
    }
}

fn matches_filters(disp: &str, opts: &PackOptions) -> bool {
    if opts.excludes.iter().any(|ex| disp.contains(ex.as_str())) {
        return false;
    }
    if opts.exts.is_empty() {
        return true;
    }
    let ext = Path::new(disp)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    opts.exts.contains(&ext)
}

fn is_noise_pack_file(path: &str) -> bool {
    is_lockfile_path(path) || is_generated_noise_path(path) || is_binary_ext(path)
}

fn is_binary_ext(path: &str) -> bool {
    let low = path.to_ascii_lowercase();
    [
        ".png", ".jpg", ".jpeg", ".gif", ".webp", ".ico", ".pdf", ".zip", ".tar", ".gz", ".xz",
        ".woff", ".woff2", ".ttf", ".otf", ".mp4", ".mov", ".mp3", ".wasm", ".bin", ".exe", ".dll",
        ".so", ".dylib", ".db", ".sqlite", ".sqlite3",
    ]
    .iter()
    .any(|ext| low.ends_with(ext))
}

fn file_priority(path: &str) -> u8 {
    let low = path.replace('\\', "/").to_ascii_lowercase();
    if low.starts_with("tests/") || low.contains("/tests/") || low.contains(".test.") {
        return 3;
    }
    let name = low.rsplit('/').next().unwrap_or(&low);
    if matches!(
        name,
        "cargo.toml" | "package.json" | "pyproject.toml" | "go.mod" | "readme.md"
    ) {
        return 1;
    }
    if low.starts_with("src/") || low.starts_with("lib/") || low.starts_with("app/") {
        return 0;
    }
    if low.ends_with(".md") || low.ends_with(".txt") || low.ends_with(".rst") {
        return 2;
    }
    1
}

fn lang_for_path(path: &str) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "rs" => "rust",
        "py" => "python",
        "ts" | "mts" | "cts" => "ts",
        "tsx" => "tsx",
        "js" | "mjs" | "cjs" => "js",
        "jsx" => "jsx",
        "go" => "go",
        "json" => "json",
        "toml" => "toml",
        "yaml" | "yml" => "yaml",
        "md" => "markdown",
        "sh" => "bash",
        "sql" => "sql",
        "java" => "java",
        "kt" => "kotlin",
        "c" | "h" => "c",
        "cpp" | "cc" | "hpp" => "cpp",
        "cs" => "csharp",
        "rb" => "ruby",
        _ => "text",
    }
}

fn clean_display_path(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    s.strip_prefix("./").unwrap_or(&s).to_string()
}

fn canonical_or_self(p: &Path) -> PathBuf {
    fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}
