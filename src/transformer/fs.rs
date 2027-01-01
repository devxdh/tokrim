//! Compactor for filesystem listing tools (`find`, `ls`, and `tree`).
//!
//! - `find`: omits common build/vendor noise directories (`node_modules`, `.git`,
//!   `target`, `dist`, etc.) unless explicitly targeted in args, groups paths by
//!   parent directory, and caps oversized directory buckets.
//! - `ls`: compacts `-l` / `-la` / `-lh` rows by dropping link counts, owner/group,
//!   and timestamp columns while preserving permissions, sizes, names, and symlinks.
//!   Always respects `-a`/`-A` and keeps top-level directory names visible.
//! - `tree`: prunes noise subtrees (`node_modules/`, `.git/`, `target/`, `dist/`, etc.)
//!   with an explicit `(pruned)` marker and footer count.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Write as _;

use crate::transformer::logs::strip_ansi;
use crate::transformer::{TransformContext, TransformResult, Transformer};

/// Directories pruned by default in `find` and `tree` when not explicitly targeted.
const NOISE_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    ".hg",
    ".svn",
    "target",
    "dist",
    "build",
    "__pycache__",
    ".venv",
    "venv",
    ".tox",
    ".ruff_cache",
    ".gradle",
    ".idea",
    ".vscode",
    "vendor",
    "Pods",
    "DerivedData",
    ".next",
    ".nuxt",
    ".output",
    ".svelte-kit",
    ".parcel-cache",
    ".terraform",
    ".cache",
    ".mypy_cache",
    ".pytest_cache",
    "coverage",
    ".turbo",
    "bower_components",
    "storybook-static",
];

/// Adaptive per-directory cap applied by `find` only when total entries exceed this threshold.
const FIND_FLOOD_THRESHOLD: usize = 120;
const FIND_MAX_PER_DIR: usize = 20;

/// Compacts `find`, `ls`, and `tree` stdout.
pub struct FsTransformer;

impl Transformer for FsTransformer {
    fn transform(&self, input: &[u8], ctx: &TransformContext<'_>) -> TransformResult {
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

        let text = strip_ansi(raw_text);

        let out = match ctx.tool {
            "find" => compact_find(&text, ctx.args),
            "ls" => compact_ls(&text, ctx.args),
            "tree" => compact_tree(&text, ctx.args),
            _ => {
                return TransformResult {
                    output: input.to_vec(),
                    compacted: false,
                };
            }
        };

        // Never inflate output beyond raw.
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

/// Returns true when a path segment matches a default noise directory.
fn is_noise_dir(seg: &str) -> bool {
    NOISE_DIRS.contains(&seg)
}

/// Collects explicit search root arguments passed to `find` before the first flag.
fn explicit_find_roots(args: &[String]) -> Vec<&str> {
    let mut roots = Vec::new();
    for arg in args {
        if arg.starts_with('-') || arg == "!" || arg == "(" {
            break;
        }
        roots.push(arg.as_str());
    }
    roots
}

/// Collects explicit directory arguments passed to `tree`, skipping value-taking flags
/// like `-L 2`, `-P pattern`, `-I ignore`, or `-o file`.
fn explicit_tree_roots(args: &[String]) -> Vec<&str> {
    let mut roots = Vec::new();
    let mut skip_next = false;
    let mut after_double_dash = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if !after_double_dash {
            if arg == "--" {
                after_double_dash = true;
                continue;
            }
            if matches!(
                arg.as_str(),
                "-L" | "-P" | "-I" | "-o" | "--charset" | "--sort" | "--timefmt"
            ) {
                skip_next = true;
                continue;
            }
            if arg.starts_with('-') {
                continue;
            }
        }
        roots.push(arg.as_str());
    }
    roots
}

/// Returns true when any explicit search root or `-path`/`-name` expression names `noise_name`.
fn root_targets_noise(roots: &[&str], args: &[String], noise_name: &str) -> bool {
    roots
        .iter()
        .any(|root| root.split(['/', '\\']).any(|seg| seg == noise_name))
        || args.windows(2).any(|w| {
            matches!(w[0].as_str(), "-path" | "-ipath" | "-name" | "-iname")
                && w[1].contains(noise_name)
        })
}

struct DirBucket<'a> {
    dir: &'a str,
    names: Vec<&'a str>,
}

/// Groups `find` output paths by parent directory while filtering unrequested noise dirs.
fn compact_find(text: &str, args: &[String]) -> String {
    let roots = explicit_find_roots(args);
    let mut buckets: Vec<DirBucket<'_>> = Vec::new();
    let mut bucket_idx: HashMap<&str, usize> = HashMap::new();
    let mut hidden_counts: HashMap<&str, usize> = HashMap::new();
    let mut total_kept = 0usize;

    for raw_line in text.lines() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line).trim();
        if line.is_empty() || line == "." {
            continue;
        }

        let normalized = line.strip_prefix("./").unwrap_or(line);
        // Only match directory segments (exclude leaf filename unless it ends with `/`)
        // so scripts/binaries like `./scripts/build` aren't falsely hidden.
        let dir_part = match normalized.rfind(['/', '\\']) {
            Some(pos) => &normalized[..pos],
            None => "",
        };
        if let Some(noise) = dir_part
            .split(['/', '\\'])
            .filter(|seg| !seg.is_empty())
            .find(|seg| is_noise_dir(seg) && !root_targets_noise(&roots, args, seg))
        {
            *hidden_counts.entry(noise).or_insert(0) += 1;
            continue;
        }

        let (dir, name) = match normalized.rfind(['/', '\\']) {
            Some(pos) => (&normalized[..=pos], &normalized[pos + 1..]),
            None => (".", normalized),
        };
        if name.is_empty() {
            continue;
        }
        total_kept += 1;

        let idx = *bucket_idx.entry(dir).or_insert_with(|| {
            let next = buckets.len();
            buckets.push(DirBucket {
                dir,
                names: Vec::new(),
            });
            next
        });
        buckets[idx].names.push(name);
    }

    let apply_cap = total_kept > FIND_FLOOD_THRESHOLD;
    let mut out = String::with_capacity(text.len().min(64 * 1024));

    if !hidden_counts.is_empty() || total_kept > 0 {
        let _ = write!(out, "{} entries", total_kept);
        if !hidden_counts.is_empty() {
            let mut pairs: Vec<(&str, usize)> = hidden_counts.into_iter().collect();
            pairs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
            let summary: Vec<String> = pairs
                .into_iter()
                .map(|(k, v)| format!("{k}({v})"))
                .collect();
            let _ = write!(out, " | hidden: {}", summary.join(", "));
        }
        out.push_str(":\n");
    }

    let mut capped_total = 0usize;
    for bucket in &buckets {
        let limit = if apply_cap {
            FIND_MAX_PER_DIR
        } else {
            bucket.names.len()
        };
        let shown = bucket.names.len().min(limit);
        let dir_label = if bucket.dir == "." { "./" } else { bucket.dir };
        let _ = write!(out, "{dir_label} {}", bucket.names[..shown].join(" "));
        if bucket.names.len() > shown {
            let hidden = bucket.names.len() - shown;
            capped_total += hidden;
            let _ = write!(out, " (+{hidden} more)");
        }
        out.push('\n');
    }

    if capped_total > 0 {
        let _ = writeln!(out, "... ({capped_total} entries capped; inspect .raw)");
    }

    out
}

/// Returns true when `args` asks `ls` for long format (`-l`, `-la`, `-lh`, etc.).
fn ls_has_long_flag(args: &[String]) -> bool {
    for arg in args {
        if arg == "--" {
            break;
        }
        if arg == "--long" {
            return true;
        }
        if arg.starts_with('-') && !arg.starts_with("--") && arg[1..].contains('l') {
            return true;
        }
    }
    false
}

/// Returns true when `ls` was invoked with `-R` / `--recursive` (including `-laR`).
fn ls_has_recursive_flag(args: &[String]) -> bool {
    for arg in args {
        if arg == "--" {
            break;
        }
        if arg == "--recursive" || arg == "-R" {
            return true;
        }
        if arg.starts_with('-') && !arg.starts_with("--") && arg[1..].contains('R') {
            return true;
        }
    }
    false
}

/// Compacts `ls -l` rows and prunes build/VCS noise sections (`target/`, `.git/`,
/// `node_modules/`, etc.) from recursive `ls -R` listings unless explicitly requested.
fn compact_ls(text: &str, args: &[String]) -> String {
    let long = ls_has_long_flag(args);
    let recursive = ls_has_recursive_flag(args);
    if !long && !recursive {
        return text.to_string();
    }

    let explicit_noise: Vec<&str> = NOISE_DIRS
        .iter()
        .copied()
        .filter(|d| args.iter().any(|a| a.contains(d)))
        .collect();

    let mut out = String::with_capacity(text.len().min(32_768));
    let mut skip_noise: Option<&'static str> = None;
    let mut hidden_counts: HashMap<&'static str, usize> = HashMap::new();

    for raw_line in text.lines() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if recursive && line.ends_with(':') && !line.starts_with(' ') && line.len() > 1 {
            let dir = &line[..line.len() - 1];
            let matched = dir
                .trim_start_matches("./")
                .split(['/', '\\'])
                .find_map(|seg| NOISE_DIRS.iter().copied().find(|&n| n == seg))
                .filter(|n| !explicit_noise.contains(n));
            skip_noise = matched;
            if let Some(noise_root) = matched {
                *hidden_counts.entry(noise_root).or_insert(0) += 1;
                continue;
            }
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push('\n');
            }
            out.push_str(line);
            out.push('\n');
            continue;
        }

        if let Some(noise_root) = skip_noise {
            if !line.is_empty() && !line.starts_with("total ") {
                *hidden_counts.entry(noise_root).or_insert(0) += 1;
            }
            continue;
        }

        if line.is_empty() || line.starts_with("total ") {
            continue;
        }
        if long {
            if let Some(compact) = compact_ls_long_line(line) {
                if !compact.is_empty() {
                    out.push_str(&compact);
                    out.push('\n');
                }
            } else {
                out.push_str(line);
                out.push('\n');
            }
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }

    if !hidden_counts.is_empty() {
        let mut items: Vec<(&'static str, usize)> = hidden_counts.into_iter().collect();
        items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        let summary: Vec<String> = items
            .into_iter()
            .map(|(k, v)| format!("{k}({v})"))
            .collect();
        let _ = writeln!(out, "(hid {})", summary.join(", "));
    }
    out
}

/// Parses a single POSIX `ls -l` row:
/// `drwxr-xr-x 2 user group 4096 Dec 21 20:30 src` -> `drwxr-xr-x src/`
/// `-rw-r--r-- 1 user group 15300 Dec 21 20:30 README.md` -> `-rw-r--r-- 15300 README.md`
fn compact_ls_long_line(line: &str) -> Option<String> {
    let mut parts = line.split_whitespace();
    let mode = parts.next()?;
    let first_ch = mode.chars().next()?;
    if mode.len() < 10 || !matches!(first_ch, '-' | 'd' | 'l' | 'c' | 'b' | 'p' | 's') {
        return None;
    }

    let _links = parts.next()?;
    let _owner = parts.next()?;
    let _group = parts.next()?;
    let size = parts.next()?;
    // Device nodes (`c`/`b`) have two size tokens (`major, minor`), shifting date/name right by 1.
    let mut extra_cols = 0usize;
    if matches!(first_ch, 'c' | 'b') && size.ends_with(',') {
        let _minor = parts.next()?;
        extra_cols += 1;
    }
    let _date1 = parts.next()?;
    let _date2 = parts.next()?;
    // Handle ISO (`2026-12-21 20:30`), `--full-time` (`2026-12-21 20:30:12.0 +0000`), and POSIX (`Dec 21 20:30`).
    let name_token_idx = if _date1.len() == 10
        && _date1.as_bytes().get(4) == Some(&b'-')
        && _date1.as_bytes().get(7) == Some(&b'-')
    {
        if let Some(maybe_tz) = parts.next()
            && (maybe_tz.starts_with('+') || maybe_tz.starts_with('-'))
            && maybe_tz.len() == 5
            && maybe_tz[1..].bytes().all(|b| b.is_ascii_digit())
        {
            8 + extra_cols
        } else {
            7 + extra_cols
        }
    } else {
        let _date3 = parts.next()?;
        8 + extra_cols
    };

    // Extract remainder from `line` preserving spaces inside filenames and `-> target`.
    let name_start = find_nth_token_offset(line, name_token_idx)?;
    let name = line[name_start..].trim_end();
    if name.is_empty() {
        return None;
    }

    if first_ch == 'd' {
        if name == "." || name == ".." {
            return Some(String::new());
        }
        let slash = if name.ends_with('/') { "" } else { "/" };
        let short_mode = mode_to_octal(mode);
        if short_mode == "755" {
            Some(format!("{name}{slash}"))
        } else {
            Some(format!("{short_mode} {name}{slash}"))
        }
    } else {
        let short_mode = mode_to_octal(mode);
        let compact_sz = compact_ls_size(size);
        if first_ch == '-' && short_mode == "644" {
            Some(format!("{compact_sz} {name}"))
        } else {
            Some(format!("{short_mode} {compact_sz} {name}"))
        }
    }
}

/// Humanizes pure-digit byte sizes >= 1024 (`13426` -> `13K`), leaving `-lh` values untouched.
fn compact_ls_size(size: &str) -> Cow<'_, str> {
    if !size.bytes().all(|b| b.is_ascii_digit()) {
        return Cow::Borrowed(size);
    }
    let Ok(bytes) = size.parse::<u64>() else {
        return Cow::Borrowed(size);
    };
    if bytes < 1024 {
        return Cow::Borrowed(size);
    }
    if bytes < 1024 * 1024 {
        let kb = (bytes + 512) / 1024;
        return Cow::Owned(format!("{kb}K"));
    }
    if bytes < 1024 * 1024 * 1024 {
        let mb_tenths = (bytes * 10 + 512 * 1024) / (1024 * 1024);
        if mb_tenths % 10 == 0 {
            return Cow::Owned(format!("{}M", mb_tenths / 10));
        }
        return Cow::Owned(format!("{}.{}M", mb_tenths / 10, mb_tenths % 10));
    }
    let gb_tenths = (bytes * 10 + 512 * 1024 * 1024) / (1024 * 1024 * 1024);
    Cow::Owned(format!("{}.{}G", gb_tenths / 10, gb_tenths % 10))
}

/// Converts a POSIX permission string (e.g. `drwxr-xr-x.` or `-rw-r--r--`) to compact
/// 3-digit octal (`755`, `644`), falling back to the original string if malformed.
fn mode_to_octal(mode: &str) -> Cow<'_, str> {
    let bytes = mode.as_bytes();
    if bytes.len() < 10 {
        return Cow::Borrowed(mode);
    }
    let mut digits = [0u8; 3];
    for (i, digit) in digits.iter_mut().enumerate() {
        let base = 1 + i * 3;
        let mut val = 0u8;
        if bytes[base] == b'r' {
            val += 4;
        }
        if bytes[base + 1] == b'w' {
            val += 2;
        }
        if matches!(bytes[base + 2], b'x' | b's' | b't') {
            val += 1;
        }
        *digit = b'0' + val;
    }
    let mut special = 0u8;
    if matches!(bytes[3], b's' | b'S') {
        special += 4;
    }
    if matches!(bytes[6], b's' | b'S') {
        special += 2;
    }
    if matches!(bytes[9], b't' | b'T') {
        special += 1;
    }
    let base = String::from_utf8_lossy(&digits);
    if special > 0 {
        Cow::Owned(format!("{special}{base}"))
    } else {
        Cow::Owned(base.into_owned())
    }
}

/// Returns the byte offset where the 0-indexed `target_idx` whitespace-separated token starts.
fn find_nth_token_offset(line: &str, target_idx: usize) -> Option<usize> {
    let mut in_token = false;
    let mut count = 0usize;
    for (idx, ch) in line.char_indices() {
        if ch.is_whitespace() {
            in_token = false;
        } else if !in_token {
            if count == target_idx {
                return Some(idx);
            }
            count += 1;
            in_token = true;
        }
    }
    None
}

/// Prunes `NOISE_DIRS` subtrees from `tree` output unless explicitly requested in `args`,
/// compacts Unicode box-drawing / `\u{a0}` prefixes into 2-space ASCII indentation, and
/// groups sibling leaf entries at the same depth onto a single line to cut newline/indent tokens.
fn compact_tree(text: &str, args: &[String]) -> String {
    let roots = explicit_tree_roots(args);
    let raw_lines: Vec<&str> = text
        .lines()
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    let mut out = String::with_capacity(text.len());
    let mut pruned_depth: Option<usize> = None;
    let mut pruned_lines = 0usize;
    let mut leaf_depth: Option<usize> = None;
    let mut leaf_buf: Vec<&str> = Vec::new();

    let flush_leaves =
        |out: &mut String, leaf_depth: &mut Option<usize>, leaf_buf: &mut Vec<&str>| {
            if let Some(d) = leaf_depth.take()
                && !leaf_buf.is_empty()
            {
                for _ in 0..d {
                    out.push_str("  ");
                }
                out.push_str(&leaf_buf.join(" "));
                out.push('\n');
                leaf_buf.clear();
            }
        };

    for (idx, &line) in raw_lines.iter().enumerate() {
        if let Some((depth, _prefix, name)) = parse_tree_line(line) {
            if let Some(pd) = pruned_depth {
                if depth > pd {
                    pruned_lines += 1;
                    continue;
                }
                pruned_depth = None;
            }

            // Strip optional `[4.0K]  ` / `[drwxr-xr-x]  ` prefix from `tree -h/-s/-p`.
            let stripped_meta = if name.starts_with('[')
                && let Some(close) = name.find(']')
            {
                name[close + 1..].trim_start()
            } else {
                name
            };
            let base = stripped_meta
                .split(" -> ")
                .next()
                .unwrap_or(stripped_meta)
                .trim_end_matches('/');
            let next_is_child = raw_lines
                .get(idx + 1)
                .and_then(|nl| parse_tree_line(nl))
                .is_some_and(|(nd, _, _)| nd > depth);

            if (next_is_child || stripped_meta.ends_with('/'))
                && is_noise_dir(base)
                && !root_targets_noise(&roots, args, base)
            {
                flush_leaves(&mut out, &mut leaf_depth, &mut leaf_buf);
                pruned_depth = Some(depth);
                for _ in 0..depth {
                    out.push_str("  ");
                }
                let _ = writeln!(out, "{base}/ (pruned)");
                continue;
            }

            if next_is_child {
                flush_leaves(&mut out, &mut leaf_depth, &mut leaf_buf);
                for _ in 0..depth {
                    out.push_str("  ");
                }
                out.push_str(name);
                out.push('\n');
            } else {
                if leaf_depth != Some(depth) {
                    flush_leaves(&mut out, &mut leaf_depth, &mut leaf_buf);
                    leaf_depth = Some(depth);
                }
                leaf_buf.push(name);
            }
        } else {
            flush_leaves(&mut out, &mut leaf_depth, &mut leaf_buf);
            // Reset pruning on summary footer or blank line.
            pruned_depth = None;
            out.push_str(line);
            out.push('\n');
        }
    }
    flush_leaves(&mut out, &mut leaf_depth, &mut leaf_buf);

    if pruned_lines > 0 {
        let _ = writeln!(out, "... ({pruned_lines} lines pruned; inspect .raw)");
    }

    out
}

/// Parses a `tree` entry line into `(depth, connector_prefix, entry_name)`.
/// Supports both Unicode box-drawing (`├── `, `└── `, `│   `) and ASCII (`|-- `, `` `-- ``).
fn parse_tree_line(line: &str) -> Option<(usize, &str, &str)> {
    let mut pos = 0usize;
    let mut depth = 0usize;

    loop {
        let rest = &line[pos..];
        if let Some(after) = rest
            .strip_prefix("├── ")
            .or_else(|| rest.strip_prefix("└── "))
            .or_else(|| rest.strip_prefix("|-- "))
            .or_else(|| rest.strip_prefix("`-- "))
        {
            let prefix_len = line.len() - after.len();
            return Some((depth, &line[..prefix_len], after));
        }
        if let Some(after) = rest
            .strip_prefix("│   ")
            .or_else(|| rest.strip_prefix("│\u{a0}\u{a0} "))
            .or_else(|| rest.strip_prefix("│\u{a0}\u{a0}\u{a0}"))
            .or_else(|| rest.strip_prefix("|   "))
            .or_else(|| rest.strip_prefix("    "))
        {
            pos = line.len() - after.len();
            depth += 1;
            continue;
        }
        return None;
    }
}
