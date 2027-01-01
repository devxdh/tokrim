//! Targeted recovery CLI (`tkr recall`) for inspecting spilled `.raw` files
//! without dumping megabytes back into an AI agent's context window.

use std::collections::HashSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::spill::{is_error_line, resolve_spill_dir};
use crate::transformer::redact;

const DEFAULT_MAX_BYTES: usize = 16_384;
const DEFAULT_CONTEXT: usize = 2;
const MAX_RECALL_FILE_BYTES: u64 = 32 * 1024 * 1024;

/// Metadata for a saved `.raw` file in the spill directory.
#[derive(Debug, Clone)]
pub struct SpillEntry {
    pub path: PathBuf,
    pub tool: String,
    pub bytes: u64,
    pub age_secs: u64,
}

/// Runs `tkr recall <list | latest | tool | path> [query] [options]`.
pub fn run_recall(args: &[String]) -> i32 {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return 0;
    }

    let dir = resolve_spill_dir();
    let target = args[0].as_str();
    if target == "list" || target == "--list" {
        if let Some(extra) = args.get(1) {
            eprintln!("tkr recall list: unexpected argument '{extra}'");
            return 2;
        }
        let entries = list_spills(&dir, 20);
        if entries.is_empty() {
            println!("No .raw spill files found in {}", dir.display());
            return 0;
        }
        for e in entries {
            println!(
                "{:<10} {:>8} {:>7}  {}",
                e.tool,
                fmt_bytes_u64(e.bytes),
                fmt_age(e.age_secs),
                e.path.display()
            );
        }
        return 0;
    }

    let Some(path) = resolve_target(&dir, target) else {
        eprintln!(
            "tkr recall: no .raw file matching '{target}' in {}",
            dir.display()
        );
        return 1;
    };

    let mut query: Option<&str> = None;
    let mut context = DEFAULT_CONTEXT;
    let mut context_explicit = false;
    let mut errors_only = false;
    let mut line_range: Option<(usize, usize)> = None;
    let mut tail_lines: Option<usize> = None;
    let mut around_line: Option<usize> = None;
    let mut json_path: Option<&str> = None;
    let mut max_bytes = DEFAULT_MAX_BYTES;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--errors" | "-e" => errors_only = true,
            "--context" | "-C" => {
                let Some(val) = args.get(i + 1).and_then(|v| v.parse::<usize>().ok()) else {
                    eprintln!("tkr recall: --context expects a non-negative integer");
                    return 2;
                };
                context = val;
                context_explicit = true;
                i += 1;
            }
            s if s.starts_with("--context=") => {
                let Some(val) = s["--context=".len()..].parse::<usize>().ok() else {
                    eprintln!("tkr recall: --context expects a non-negative integer");
                    return 2;
                };
                context = val;
                context_explicit = true;
            }
            "--lines" | "-L" => {
                let Some(spec) = args.get(i + 1) else {
                    eprintln!("tkr recall: --lines expects START-END (e.g. 10-40)");
                    return 2;
                };
                let Some(range) = parse_line_range(spec) else {
                    eprintln!("tkr recall: invalid --lines range '{spec}' (expected START-END)");
                    return 2;
                };
                line_range = Some(range);
                i += 1;
            }
            s if s.starts_with("--lines=") => {
                let spec = &s["--lines=".len()..];
                let Some(range) = parse_line_range(spec) else {
                    eprintln!("tkr recall: invalid --lines range '{spec}' (expected START-END)");
                    return 2;
                };
                line_range = Some(range);
            }
            "--tail" | "-n" => {
                let Some(val) = args.get(i + 1).and_then(|v| v.parse::<usize>().ok()) else {
                    eprintln!("tkr recall: --tail expects a non-negative integer");
                    return 2;
                };
                tail_lines = Some(val);
                i += 1;
            }
            s if s.starts_with("--tail=") => {
                let Some(val) = s["--tail=".len()..].parse::<usize>().ok() else {
                    eprintln!("tkr recall: --tail expects a non-negative integer");
                    return 2;
                };
                tail_lines = Some(val);
            }
            "--around" => {
                let Some(val) = args.get(i + 1).and_then(|v| v.parse::<usize>().ok()) else {
                    eprintln!("tkr recall: --around expects a 1-indexed line number");
                    return 2;
                };
                around_line = Some(val);
                i += 1;
            }
            s if s.starts_with("--around=") => {
                let Some(val) = s["--around=".len()..].parse::<usize>().ok() else {
                    eprintln!("tkr recall: --around expects a 1-indexed line number");
                    return 2;
                };
                around_line = Some(val);
            }
            "--json-path" => {
                let Some(jp) = args.get(i + 1) else {
                    eprintln!(
                        "tkr recall: --json-path expects a dot/index path (e.g. items[0].name)"
                    );
                    return 2;
                };
                json_path = Some(jp.as_str());
                i += 1;
            }
            s if s.starts_with("--json-path=") => {
                json_path = Some(&s["--json-path=".len()..]);
            }
            "--max-bytes" => {
                let Some(val) = args.get(i + 1).and_then(|v| v.parse::<usize>().ok()) else {
                    eprintln!("tkr recall: --max-bytes expects a positive integer");
                    return 2;
                };
                max_bytes = val.max(128);
                i += 1;
            }
            s if s.starts_with("--max-bytes=") => {
                let Some(val) = s["--max-bytes=".len()..].parse::<usize>().ok() else {
                    eprintln!("tkr recall: --max-bytes expects a positive integer");
                    return 2;
                };
                max_bytes = val.max(128);
            }
            other if !other.starts_with('-') && query.is_none() => {
                query = Some(other);
            }
            other => {
                let flags = [
                    "--errors",
                    "--context",
                    "--lines",
                    "--tail",
                    "--around",
                    "--json-path",
                    "--max-bytes",
                    "--help",
                ];
                if let Some(sug) = crate::ui::did_you_mean(other, &flags) {
                    eprintln!("tkr recall: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr recall: unknown option '{other}'");
                }
                return 2;
            }
        }
        i += 1;
    }

    if let Ok(meta) = fs::metadata(&path)
        && meta.len() > MAX_RECALL_FILE_BYTES
    {
        eprintln!(
            "tkr recall: '{}' exceeds 32 MB safety limit",
            path.display()
        );
        return 1;
    }

    let raw = match fs::read(&path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("tkr recall: failed to read '{}': {e}", path.display());
            return 1;
        }
    };
    let tool_label = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(parse_spill_tool)
        .unwrap_or("unknown");
    let _ = crate::stats::record_recall_to_path(&crate::stats::default_stats_path(), tool_label);

    let text = String::from_utf8_lossy(&raw);
    let out = if let Some(jp) = json_path {
        let extracted = extract_json_path(&text, jp, max_bytes);
        redact::redact_secrets(&extracted).into_owned()
    } else if let Some(n) = tail_lines {
        let total = text.lines().count();
        let start = total.saturating_sub(n).saturating_add(1);
        let extracted = extract_recall(&text, None, 0, false, Some((start, total)), max_bytes);
        redact::redact_secrets(&extracted).into_owned()
    } else if let Some(center) = around_line {
        let radius = if context_explicit { context } else { 15 };
        let start = center.saturating_sub(radius).max(1);
        let end = center.saturating_add(radius);
        let extracted = extract_recall(&text, None, 0, false, Some((start, end)), max_bytes);
        redact::redact_secrets(&extracted).into_owned()
    } else {
        let extracted = extract_recall(&text, query, context, errors_only, line_range, max_bytes);
        redact::redact_secrets(&extracted).into_owned()
    };
    if let Err(e) = io::stdout().write_all(out.as_bytes())
        && e.kind() != io::ErrorKind::BrokenPipe
    {
        eprintln!("tkr recall: failed to write stdout: {e}");
        return 1;
    }
    0
}

/// Lists `.raw` files in `dir`, newest first, up to `limit`.
pub fn list_spills(dir: &Path, limit: usize) -> Vec<SpillEntry> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let now = SystemTime::now();
    let mut items: Vec<(SystemTime, SpillEntry)> = Vec::new();
    for entry in rd.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("raw") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let age_secs = now.duration_since(modified).unwrap_or_default().as_secs();
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let tool = parse_spill_tool(stem).to_string();
        items.push((
            modified,
            SpillEntry {
                path,
                tool,
                bytes: meta.len(),
                age_secs,
            },
        ));
    }
    items.sort_by_key(|a| std::cmp::Reverse(a.0));
    items.into_iter().take(limit).map(|(_, e)| e).collect()
}

/// Searches or slices a raw text buffer, keeping output bounded by `max_bytes`.
pub fn extract_recall(
    text: &str,
    query: Option<&str>,
    context: usize,
    errors_only: bool,
    line_range: Option<(usize, usize)>,
    max_bytes: usize,
) -> String {
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        return String::new();
    }

    if let Some((start, end)) = line_range {
        let s_idx = start.saturating_sub(1).min(lines.len());
        let e_idx = end.min(lines.len());
        let mut out = String::new();
        let mut last_shown_1idx = 0usize;
        for (i, line) in lines.iter().enumerate().take(e_idx).skip(s_idx) {
            let formatted = format!("{:>5}: {line}\n", i + 1);
            if out.len() + formatted.len() > max_bytes {
                // Always emit a truncated slice of an oversized first line rather than 0 content.
                if out.is_empty() {
                    let budget = max_bytes.saturating_sub(48).max(32);
                    let mut end_b = budget.min(formatted.len());
                    while end_b > 0 && !formatted.is_char_boundary(end_b) {
                        end_b -= 1;
                    }
                    out.push_str(&formatted[..end_b]);
                    if !out.ends_with('\n') {
                        out.push('\n');
                    }
                    last_shown_1idx = i + 1;
                }
                let shown = if last_shown_1idx > 0 {
                    format!("L{last_shown_1idx}")
                } else {
                    "0 lines".to_string()
                };
                out.push_str(&format!(
                    "... [tkr recall: capped at {max_bytes}B, showing up to {shown}]\n"
                ));
                break;
            }
            out.push_str(&formatted);
            last_shown_1idx = i + 1;
        }
        return out;
    }

    let q_lower = query.map(|q| q.to_ascii_lowercase());
    let mut matches: Vec<usize> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let err_ok = !errors_only || is_error_line(line);
        let q_ok = match q_lower.as_deref() {
            Some(ql) => line.to_ascii_lowercase().contains(ql),
            None => true,
        };
        if err_ok && q_ok {
            matches.push(i);
        }
    }

    if matches.is_empty() {
        return "[tkr recall: 0 matches]\n".to_string();
    }

    let match_set: HashSet<usize> = matches.iter().copied().collect();
    let highlight = errors_only || q_lower.is_some();

    let mut out = String::new();
    let mut last_end = 0usize;
    let mut emitted_matches = 0usize;
    let mut capped = false;

    for (m_pos, &idx) in matches.iter().enumerate() {
        let w_start = idx.saturating_sub(context).max(last_end);
        let w_end = (idx + context + 1).min(lines.len());
        if w_start >= w_end {
            continue;
        }
        if m_pos > 0 && w_start > last_end {
            out.push_str("---\n");
        }
        for (i, line) in lines.iter().enumerate().take(w_end).skip(w_start) {
            let marker = if highlight && match_set.contains(&i) {
                '>'
            } else {
                ' '
            };
            let formatted = format!("{marker}{:>5}: {line}\n", i + 1);
            if out.len() + formatted.len() > max_bytes {
                if out.is_empty() {
                    let budget = max_bytes.saturating_sub(48).max(32);
                    let mut end_b = budget.min(formatted.len());
                    while end_b > 0 && !formatted.is_char_boundary(end_b) {
                        end_b -= 1;
                    }
                    out.push_str(&formatted[..end_b]);
                    if !out.ends_with('\n') {
                        out.push('\n');
                    }
                    if match_set.contains(&i) {
                        emitted_matches += 1;
                    }
                }
                capped = true;
                break;
            }
            out.push_str(&formatted);
            if match_set.contains(&i) {
                emitted_matches += 1;
            }
        }
        if capped {
            break;
        }
        last_end = w_end;
    }

    if capped {
        let omitted_matches = matches.len().saturating_sub(emitted_matches);
        out.push_str(&format!(
            "... [tkr recall: capped at {max_bytes}B, {omitted_matches} more match(es)]\n"
        ));
    }
    out
}

/// Strips the trailing `-<hash>` (current content-addressed spills) or legacy `-<epoch>-<hex>`
/// suffix from a `.raw` file stem so hyphenated tool names like `golangci-lint` stay intact.
pub fn parse_spill_tool(stem: &str) -> &str {
    if let Some((rest, hex)) = stem.rsplit_once('-')
        && !rest.is_empty()
        && !hex.is_empty()
        && hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        if let Some((tool, epoch)) = rest.rsplit_once('-')
            && !tool.is_empty()
            && !epoch.is_empty()
            && epoch.bytes().all(|b| b.is_ascii_digit())
        {
            return tool;
        }
        if hex.len() >= 8 {
            return rest;
        }
    }
    stem
}

fn resolve_target(dir: &Path, target: &str) -> Option<PathBuf> {
    let looks_like_path = target.contains('/') || target.contains('\\') || target.ends_with(".raw");
    if looks_like_path {
        let direct = Path::new(target);
        // Confine path reads to `.raw` files inside the spill directory (reject symlinks/traversal).
        if direct.extension().and_then(|e| e.to_str()) == Some("raw")
            && let Ok(canon_dir) = fs::canonicalize(dir)
            && let Ok(canon_target) = fs::canonicalize(direct)
            && canon_target.starts_with(&canon_dir)
            && canon_target.is_file()
        {
            return Some(canon_target);
        }
    }
    let entries = list_spills(dir, 200);
    if target == "latest" {
        return entries.into_iter().next().map(|e| e.path);
    }
    entries
        .into_iter()
        .find(|e| e.tool == target || e.path.file_name().is_some_and(|n| n == target))
        .map(|e| e.path)
}

fn parse_line_range(spec: &str) -> Option<(usize, usize)> {
    let (a, b) = spec.split_once('-')?;
    let start: usize = a.trim().parse().ok()?;
    let end: usize = b.trim().parse().ok()?;
    if start == 0 || end < start {
        return None;
    }
    Some((start, end))
}

fn fmt_bytes_u64(n: u64) -> String {
    if n >= 1024 * 1024 {
        format!("{:.1}MB", n as f64 / (1024.0 * 1024.0))
    } else if n >= 1024 {
        format!("{:.1}KB", n as f64 / 1024.0)
    } else {
        format!("{n}B")
    }
}

fn fmt_age(secs: u64) -> String {
    if secs < 60 {
        format!("{secs}s ago")
    } else if secs < 3600 {
        format!("{}m ago", secs / 60)
    } else {
        format!("{}h ago", secs / 3600)
    }
}

/// Traverses a JSON `.raw` payload using a lightweight dot/index path
/// (e.g. `items[0].name`, `data.users[2]`, or `.meta.total`).
pub fn extract_json_path(text: &str, path: &str, max_bytes: usize) -> String {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(text) else {
        return "[tkr recall: payload is not valid JSON]\n".to_string();
    };
    let mut cur = &val;
    let trimmed = path.trim().trim_start_matches('.');
    if !trimmed.is_empty() {
        for segment in trimmed.split('.') {
            if segment.is_empty() {
                continue;
            }
            let mut rem = segment;
            if let Some(bracket) = rem.find('[') {
                let key = &rem[..bracket];
                if !key.is_empty() {
                    let Some(next) = cur.get(key) else {
                        return format!("[tkr recall: path '{path}' not found]\n");
                    };
                    cur = next;
                }
                rem = &rem[bracket..];
                while let Some(rest) = rem.strip_prefix('[') {
                    let Some(end) = rest.find(']') else {
                        return format!("[tkr recall: invalid index in '{path}']\n");
                    };
                    let Ok(idx) = rest[..end].parse::<usize>() else {
                        return format!("[tkr recall: non-numeric index in '{path}']\n");
                    };
                    let Some(next) = cur.get(idx) else {
                        return format!("[tkr recall: index [{idx}] out of bounds in '{path}']\n");
                    };
                    cur = next;
                    rem = &rest[end + 1..];
                }
                if !rem.is_empty() {
                    return format!("[tkr recall: invalid path syntax in '{path}']\n");
                }
            } else {
                let Some(next) = cur.get(rem) else {
                    return format!("[tkr recall: path '{path}' not found]\n");
                };
                cur = next;
            }
        }
    }

    let mut rendered = serde_json::to_string_pretty(cur).unwrap_or_else(|_| cur.to_string());
    if rendered.len() > max_bytes {
        let mut end = max_bytes;
        while end > 0 && !rendered.is_char_boundary(end) {
            end -= 1;
        }
        rendered.truncate(end);
        rendered.push_str("\n... [tkr recall: capped]\n");
    } else {
        rendered.push('\n');
    }
    rendered
}

fn print_help() {
    println!(
        "Usage: tkr recall <list | latest | tool | path> [query] [options]\n\n\
         Inspect spilled .raw files without dumping megabytes into context.\n\n\
         Options:\n  \
           -e, --errors          Show error-like lines with context\n  \
           -C, --context <N>     Context lines around each match (default: 2)\n  \
           -L, --lines <A-B>     Print 1-indexed inclusive line range\n  \
           -n, --tail <N>        Print last N lines\n  \
               --around <LINE>   Print context around a 1-indexed line number (default radius: 15)\n  \
               --json-path <P>   Extract a JSON field/element (e.g. items[0].name)\n  \
               --max-bytes <N>   Cap output bytes (default: 16384)\n  \
           -h, --help            Print help"
    );
}
