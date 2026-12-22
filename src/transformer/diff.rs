//! Compacts `gh pr diff` output by replacing lockfile hunks with one-line summaries.
//!
//! Source code diffs pass through unchanged. Each `diff --git` section is buffered
//! until the next `diff --git` header so we can count its lines and decide whether to
//! keep the hunk or replace it.

use crate::transformer::{TransformContext, TransformResult, Transformer};

/// Compacts `gh pr diff` output by omitting lockfile hunks while keeping
/// all source-code diffs intact.
pub struct DiffTransformer;

impl Transformer for DiffTransformer {
    fn transform(&self, input: &[u8], _ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        let mut out = String::with_capacity(text.len());
        let mut current_chunk = String::new();
        let mut current_file: Option<String> = None;
        let mut kept_non_noise_chunks = 0usize;
        let mut stats: Vec<DiffFileStat> = Vec::new();

        for line in text.split_inclusive('\n') {
            if let Some(rest) = line.strip_prefix("diff --git ") {
                if current_file.is_none() {
                    out.push_str(&compact_commit_preamble(&current_chunk));
                } else {
                    if let Some(stat) =
                        flush_chunk_with_stat(&mut out, &current_chunk, current_file.as_deref())
                    {
                        if stat.omitted.is_none() {
                            kept_non_noise_chunks += 1;
                        }
                        stats.push(stat);
                    }
                }
                current_chunk.clear();
                current_file = extract_diff_path(rest);
            }
            current_chunk.push_str(line);
        }
        if current_file.is_none() {
            out.push_str(&compact_commit_preamble(&current_chunk));
        } else if let Some(stat) =
            flush_chunk_with_stat(&mut out, &current_chunk, current_file.as_deref())
        {
            if stat.omitted.is_none() {
                kept_non_noise_chunks += 1;
            }
            stats.push(stat);
        }

        // Why: For tiny lockfile-only PRs (e.g. a 17-line Dependabot bump), omitting the
        // sole diff chunk leaves zero code context and forces extra follow-up tool calls.
        if kept_non_noise_chunks == 0 && input.len() <= 2048 && text.lines().count() <= 40 {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        }

        // Why: When a large diff exceeds the inline budget and will be Tier-2 capped,
        // prepend a compact file-stat header so the agent always sees every changed file.
        if stats.len() >= 2 && out.len() > crate::spill::default_max_output_bytes() {
            let mut with_header = format_diff_summary(&stats);
            with_header.push_str(&out);
            out = with_header;
        }

        let compacted = out.len() != input.len() || out.as_bytes() != input;
        TransformResult {
            output: out.into_bytes(),
            compacted,
        }
    }
}

/// Condenses the `git show` commit preamble (`commit <40-hex>\nAuthor: ...\nDate: ...`)
/// into `<sha10> | <YYYY-MM-DD> | <author>` while preserving the commit message and trailers.
fn compact_commit_preamble(chunk: &str) -> String {
    if !chunk.starts_with("commit ") {
        return chunk.to_string();
    }
    let mut sha = "";
    let mut author = "";
    let mut date = String::new();
    let mut body_start: Option<usize> = None;
    let mut offset = 0usize;

    for line in chunk.split_inclusive('\n') {
        let no_eol = line.trim_end_matches(['\r', '\n']);
        if let Some(rest) = no_eol.strip_prefix("commit ")
            && sha.is_empty()
        {
            sha = rest.split_whitespace().next().unwrap_or("");
        } else if let Some(rest) = no_eol.strip_prefix("Author:") {
            let a = rest.trim();
            author = match a.find('<') {
                Some(idx) => a[..idx].trim(),
                None => a,
            };
        } else if let Some(rest) = no_eol.strip_prefix("Date:") {
            date = crate::transformer::git::normalize_git_date(rest.trim());
        } else if no_eol.starts_with("Merge:") {
            // Skip redundant merge line.
        } else if no_eol.trim().is_empty() {
            body_start = Some(offset + line.len());
            break;
        } else {
            return chunk.to_string();
        }
        offset += line.len();
    }

    if sha.len() < 7 {
        return chunk.to_string();
    }
    let short_sha = sha.get(..10).unwrap_or(sha);
    let mut header = short_sha.to_string();
    if !date.is_empty() {
        header.push_str(" | ");
        header.push_str(&date);
    }
    if !author.is_empty() {
        header.push_str(" | ");
        header.push_str(author);
    }
    header.push('\n');

    if let Some(start) = body_start {
        for line in chunk[start..].split_inclusive('\n') {
            let trimmed = line.trim();
            if trimmed.starts_with("Co-authored-by:") {
                continue;
            }
            header.push_str(line.strip_prefix("    ").unwrap_or(line));
        }
    }
    header
}

struct DiffFileStat {
    path: String,
    added: usize,
    removed: usize,
    omitted: Option<&'static str>,
}

fn format_diff_summary(stats: &[DiffFileStat]) -> String {
    let total_added: usize = stats.iter().map(|s| s.added).sum();
    let total_removed: usize = stats.iter().map(|s| s.removed).sum();
    let mut header = format!(
        "[tkr: diff summary ({} files, +{total_added} -{total_removed})]\n",
        stats.len()
    );
    const MAX_SUMMARY_FILES: usize = 30;
    for s in stats.iter().take(MAX_SUMMARY_FILES) {
        if let Some(reason) = s.omitted {
            header.push_str(&format!("  {} ({reason})\n", s.path));
        } else {
            header.push_str(&format!("  {} (+{} -{})\n", s.path, s.added, s.removed));
        }
    }
    let extra = stats.len().saturating_sub(MAX_SUMMARY_FILES);
    if extra > 0 {
        header.push_str(&format!("  ... +{extra} more files\n"));
    }
    header.push('\n');
    header
}

/// Emits either a one-line summary (for lockfiles/generated artifacts) or the full `diff --git` chunk.
/// Returns per-file stats for oversized diff overviews.
fn flush_chunk_with_stat(
    out: &mut String,
    chunk: &str,
    path: Option<&str>,
) -> Option<DiffFileStat> {
    if chunk.is_empty() {
        return None;
    }
    if let Some(p) = path {
        if is_lockfile_path(p) {
            let line_count = chunk.lines().count();
            out.push_str(&format!(
                "[tkr: omitted lockfile diff {} ({} lines)]\n",
                p, line_count
            ));
            return Some(DiffFileStat {
                path: p.to_string(),
                added: 0,
                removed: 0,
                omitted: Some("lockfile"),
            });
        }
        if is_generated_noise_path(p) {
            let line_count = chunk.lines().count();
            out.push_str(&format!(
                "[tkr: omitted generated diff {} ({} lines)]\n",
                p, line_count
            ));
            return Some(DiffFileStat {
                path: p.to_string(),
                added: 0,
                removed: 0,
                omitted: Some("generated"),
            });
        }
    }
    // Trim pure diff metadata noise (`index <sha>..<sha>`, redundant `---`/`+++` headers,
    // and `GIT binary patch` literal/delta blobs) while keeping all source hunks intact.
    let mut in_binary_patch = false;
    let mut binary_lines = 0usize;
    let mut saw_same_minus = false;
    let mut added = 0usize;
    let mut removed = 0usize;
    let p_a = path.map(|p| format!("a/{p}"));
    let p_b = path.map(|p| format!("b/{p}"));

    for line in chunk.split_inclusive('\n') {
        let no_eol = line.trim_end_matches(['\r', '\n']);
        if in_binary_patch {
            if no_eol.is_empty() {
                out.push_str(&format!(
                    "[tkr: omitted binary patch ({binary_lines} lines)]\n"
                ));
                in_binary_patch = false;
                binary_lines = 0;
            } else {
                binary_lines += 1;
            }
            continue;
        }
        if no_eol == "GIT binary patch" {
            in_binary_patch = true;
            binary_lines = 1;
            continue;
        }
        if no_eol.starts_with("index ") && no_eol.contains("..") {
            continue;
        }
        if let (Some(a), Some(b)) = (p_a.as_deref(), p_b.as_deref()) {
            if let Some(m) = no_eol.strip_prefix("--- ")
                && m == a
            {
                saw_same_minus = true;
                continue;
            }
            if saw_same_minus {
                saw_same_minus = false;
                if let Some(p_line) = no_eol.strip_prefix("+++ ")
                    && p_line == b
                {
                    continue;
                }
                // Restore the buffered `--- a/<path>` if `+++` didn't match (e.g. rename).
                out.push_str(&format!("--- {a}\n"));
            }
        }
        if no_eol.starts_with('+') && !no_eol.starts_with("+++ ") {
            added += 1;
        } else if no_eol.starts_with('-') && !no_eol.starts_with("--- ") {
            removed += 1;
        }
        out.push_str(line);
    }
    if in_binary_patch && binary_lines > 0 {
        out.push_str(&format!(
            "[tkr: omitted binary patch ({binary_lines} lines)]\n"
        ));
    }
    if saw_same_minus && let Some(a) = p_a.as_deref() {
        out.push_str(&format!("--- {a}\n"));
    }
    Some(DiffFileStat {
        path: path.unwrap_or("<unknown>").to_string(),
        added,
        removed,
        omitted: None,
    })
}

/// Parses the destination file path from the remainder of a `diff --git` header line.
fn extract_diff_path(rest: &str) -> Option<String> {
    let rest = rest.trim_end_matches(['\r', '\n']);
    // Handle C-quoted Unicode/space paths: `"a/..." "b/..."`
    if let Some((_, after)) = rest.split_once("\" \"") {
        let b_part = after.strip_suffix('"').unwrap_or(after);
        return Some(b_part.strip_prefix("b/").unwrap_or(b_part).to_string());
    }
    // Handle unquoted paths with spaces: `a/path with spaces b/path with spaces`
    if let Some((_, b_part)) = rest.split_once(" b/") {
        return Some(b_part.to_string());
    }
    let b_part = rest.split_whitespace().nth(1)?;
    Some(b_part.strip_prefix("b/").unwrap_or(b_part).to_string())
}

/// Returns true when the filename matches a known dependency lockfile.
fn is_lockfile_path(path: &str) -> bool {
    let filename = path.rsplit('/').next().unwrap_or(path);
    matches!(
        filename,
        "Cargo.lock"
            | "package-lock.json"
            | "npm-shrinkwrap.json"
            | "yarn.lock"
            | "pnpm-lock.yaml"
            | "poetry.lock"
            | "Pipfile.lock"
            | "pdm.lock"
            | "uv.lock"
            | "composer.lock"
            | "Gemfile.lock"
            | "go.sum"
            | "bun.lockb"
            | "bun.lock"
            | "flake.lock"
            | "Podfile.lock"
            | "mix.lock"
            | "pubspec.lock"
            | "gradle.lockfile"
            | "packages.lock.json"
    )
}

/// Returns true when the path is a minified bundle, source map, snapshot, or generated artifact.
fn is_generated_noise_path(path: &str) -> bool {
    path.ends_with(".min.js")
        || path.ends_with(".min.mjs")
        || path.ends_with(".min.cjs")
        || path.ends_with(".min.css")
        || path.ends_with(".js.map")
        || path.ends_with(".css.map")
        || path.ends_with(".d.ts.map")
        || path.ends_with(".snap")
        || path.ends_with(".snap.new")
        || path.ends_with(".pb.go")
        || path.ends_with("_pb2.py")
        || path.ends_with(".pb.rs")
        || path.ends_with(".g.dart")
        || path.ends_with(".freezed.dart")
        || path.ends_with(".generated.ts")
        || path.ends_with(".generated.go")
        || path.ends_with(".designer.cs")
}
