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
        let mut file_stats: Vec<(String, usize, usize)> = Vec::new();

        for line in text.split_inclusive('\n') {
            if let Some(rest) = line.strip_prefix("diff --git ") {
                if current_file.is_none() {
                    out.push_str(&compact_commit_preamble(&current_chunk));
                } else {
                    if let Some(ref f) = current_file {
                        let (adds, dels) = count_chunk_delta(&current_chunk);
                        file_stats.push((f.clone(), adds, dels));
                    }
                    if flush_chunk(&mut out, &current_chunk, current_file.as_deref()) {
                        kept_non_noise_chunks += 1;
                    }
                }
                current_chunk.clear();
                current_file = extract_diff_path(rest);
            }
            current_chunk.push_str(line);
        }
        if current_file.is_none() {
            out.push_str(&compact_commit_preamble(&current_chunk));
        } else {
            if let Some(ref f) = current_file {
                let (adds, dels) = count_chunk_delta(&current_chunk);
                file_stats.push((f.clone(), adds, dels));
            }
            if flush_chunk(&mut out, &current_chunk, current_file.as_deref()) {
                kept_non_noise_chunks += 1;
            }
        }

        // Why: For tiny lockfile-only PRs (e.g. a 17-line Dependabot bump), omitting the
        // sole diff chunk leaves zero code context and forces extra follow-up tool calls.
        if kept_non_noise_chunks == 0 && input.len() <= 2048 && text.lines().count() <= 40 {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        }

        let was_large = out.len() > 9_216;
        // On large diffs (>9 KB), tighten outer unchanged context lines from 3 -> 1 around
        // changed (+/-) lines while preserving 100% of headers, @@ lines, and +/- changes.
        if was_large {
            out = tighten_large_diff_context(&out);
        }

        // For large multi-file diffs (originally >9 KB, >=3 files), build the compact file
        // index first so its byte length is accounted for inside the 9 KB hard budget.
        let idx_prefix = if was_large && file_stats.len() >= 3 {
            let mut idx_line = format!("[tkr: diff index ({} files): ", file_stats.len());
            for (i, (path, adds, dels)) in file_stats.iter().take(20).enumerate() {
                if i > 0 {
                    idx_line.push_str(", ");
                }
                idx_line.push_str(&format!("{path} (+{adds}/-{dels})"));
            }
            if file_stats.len() > 20 {
                idx_line.push_str(&format!(", +{} more", file_stats.len() - 20));
            }
            idx_line.push_str("]\n");
            idx_line
        } else {
            String::new()
        };

        // If still over 9 KB (leaving headroom for exit-code preamble, chained `git log && git
        // diff && git status`, and footer under ~10 KB agent harness truncation cliffs), apply
        // priority-based per-file hunk budgeting (docs/changelogs/fixtures first, then large
        // pure-addition chunks, then hard convergence) while preserving every filename.
        let body_budget = 9_216usize.saturating_sub(idx_prefix.len()).max(6_144);
        if out.len() > body_budget {
            out = budget_large_diff_chunks(&out, body_budget);
        }

        let final_out = if !idx_prefix.is_empty() {
            let mut combined = String::with_capacity(idx_prefix.len() + out.len());
            combined.push_str(&idx_prefix);
            combined.push_str(&out);
            combined
        } else {
            out
        };

        let compacted = final_out.len() != input.len() || final_out.as_bytes() != input;
        TransformResult {
            output: final_out.into_bytes(),
            compacted,
        }
    }
}

fn count_chunk_delta(chunk: &str) -> (usize, usize) {
    let mut adds = 0usize;
    let mut dels = 0usize;
    for line in chunk.lines() {
        if line.starts_with('+') && !line.starts_with("+++ ") {
            adds += 1;
        } else if line.starts_with('-') && !line.starts_with("--- ") {
            dels += 1;
        }
    }
    (adds, dels)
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
            if trimmed.starts_with("Co-authored-by:") || trimmed.starts_with("Signed-off-by:") {
                continue;
            }
            header.push_str(line.strip_prefix("    ").unwrap_or(line));
        }
    }
    header
}

/// Emits either a one-line summary (for lockfiles/generated artifacts) or the full `diff --git` chunk.
/// Returns `true` when a non-omitted chunk was kept.
fn flush_chunk(out: &mut String, chunk: &str, path: Option<&str>) -> bool {
    if chunk.is_empty() {
        return false;
    }
    if let Some(p) = path {
        if is_lockfile_path(p) {
            let line_count = chunk.lines().count();
            if let Some(summary) = summarize_cargo_lock_changes(p, chunk) {
                out.push_str(&format!(
                    "[tkr: omitted lockfile diff {} ({} lines; changed: {})]\n",
                    p, line_count, summary
                ));
            } else {
                out.push_str(&format!(
                    "[tkr: omitted lockfile diff {} ({} lines)]\n",
                    p, line_count
                ));
            }
            return false;
        }
        if is_generated_noise_path(p) {
            let line_count = chunk.lines().count();
            out.push_str(&format!(
                "[tkr: omitted generated diff {} ({} lines)]\n",
                p, line_count
            ));
            return false;
        }
    }
    // Trim pure diff metadata noise (`index <sha>..<sha>`, redundant `---`/`+++` headers,
    // and `GIT binary patch` literal/delta blobs) while keeping all source hunks intact.
    let mut in_binary_patch = false;
    let mut binary_lines = 0usize;
    let mut binary_blank_seen = false;
    let mut saw_same_minus = false;
    let p_a = path.map(|p| format!("a/{p}"));
    let p_b = path.map(|p| format!("b/{p}"));

    for line in chunk.split_inclusive('\n') {
        let no_eol = line.trim_end_matches(['\r', '\n']);
        if in_binary_patch {
            if no_eol.is_empty() {
                if !binary_blank_seen {
                    // `GIT binary patch` has two blank-separated sections (forward + reverse).
                    binary_blank_seen = true;
                    binary_lines += 1;
                    continue;
                }
                out.push_str(&format!(
                    "[tkr: omitted binary patch ({binary_lines} lines)]\n"
                ));
                in_binary_patch = false;
                binary_blank_seen = false;
                binary_lines = 0;
                continue;
            }
            if binary_blank_seen && !no_eol.starts_with("literal ") && !no_eol.starts_with("delta ")
            {
                // Reverse section was absent; emit summary and process this normal line.
                out.push_str(&format!(
                    "[tkr: omitted binary patch ({binary_lines} lines)]\n"
                ));
                in_binary_patch = false;
                binary_blank_seen = false;
                binary_lines = 0;
            } else {
                binary_lines += 1;
                continue;
            }
        }
        if no_eol == "GIT binary patch" {
            in_binary_patch = true;
            binary_blank_seen = false;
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
    true
}

/// Parses the destination file path from the remainder of a `diff --git` header line.
fn extract_diff_path(rest: &str) -> Option<String> {
    let rest = rest.trim_end_matches(['\r', '\n']);
    // Handle C-quoted Unicode/space paths: `"a/..." "b/..."` or mixed `a/old "b/new name"`
    if let Some((_, after)) = rest.split_once(" \"b/") {
        let b_part = after.strip_suffix('"').unwrap_or(after);
        return Some(b_part.to_string());
    }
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
/// Tightens unchanged context lines (`' '` prefix) inside unified diff hunks on large
/// diffs (>12 KB), keeping 1 unchanged line immediately before and after every `+`/`-`
/// changed line while keeping 100% of headers, `@@` lines, and changed lines intact.
fn tighten_large_diff_context(input: &str) -> String {
    let lines: Vec<&str> = input.split_inclusive('\n').collect();
    let mut keep = vec![true; lines.len()];
    let mut in_hunk = false;

    let mut is_ctx = vec![false; lines.len()];
    let mut is_change = vec![false; lines.len()];
    for (i, line) in lines.iter().enumerate() {
        if line.starts_with("diff --git ") || line.starts_with("[tkr: ") {
            in_hunk = false;
        } else if line.starts_with("@@ ") {
            in_hunk = true;
        } else if in_hunk {
            if line.starts_with('+') || line.starts_with('-') {
                is_change[i] = true;
            } else if line.starts_with(' ') {
                is_ctx[i] = true;
            }
        }
    }

    for i in 0..lines.len() {
        if is_ctx[i] {
            let near_prev = i > 0 && is_change[i - 1];
            let near_next = i + 1 < lines.len() && is_change[i + 1];
            if !near_prev && !near_next {
                keep[i] = false;
            }
        }
    }

    let mut out = String::with_capacity(input.len());
    let mut skipped_run = false;
    for (i, line) in lines.iter().enumerate() {
        if keep[i] {
            if skipped_run {
                out.push_str(" ...\n");
                skipped_run = false;
            }
            out.push_str(line);
        } else {
            skipped_run = true;
        }
    }
    out
}

/// Priority-based per-file hunk budget for large diffs that remain over `target_bytes`
/// after context tightening.
///
/// Tier 1 caps docs/changelogs/fixtures (keeping first 8 + last 4 body lines per chunk).
/// Tier 2 caps large pure-addition chunks (still over `target_bytes`).
/// Tier 3 caps any remaining oversized chunk (> 40 lines) so every file header stays visible.
fn budget_large_diff_chunks(input: &str, target_bytes: usize) -> String {
    let mut preamble = String::new();
    let mut chunks: Vec<(Option<String>, String)> = Vec::new();
    let mut cur_path: Option<String> = None;
    let mut cur_buf = String::new();
    let mut saw_diff = false;

    for line in input.split_inclusive('\n') {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            if saw_diff {
                chunks.push((cur_path.take(), std::mem::take(&mut cur_buf)));
            } else {
                preamble.push_str(&std::mem::take(&mut cur_buf));
                saw_diff = true;
            }
            cur_path = extract_diff_path(rest);
        }
        cur_buf.push_str(line);
    }
    if saw_diff {
        chunks.push((cur_path, cur_buf));
    } else {
        return input.to_string();
    }

    let mut total_len = preamble.len() + chunks.iter().map(|(_, s)| s.len()).sum::<usize>();

    // Pass 1: docs, changelogs, and fixtures.
    for (path, body) in &mut chunks {
        if total_len <= target_bytes {
            break;
        }
        let is_low_prio = path.as_deref().is_some_and(is_low_priority_diff_path);
        if is_low_prio && body.lines().count() > 20 {
            let label = path.as_deref().unwrap_or("file").to_string();
            let old_len = body.len();
            *body = cap_diff_chunk(body, &label, 8, 4);
            total_len = total_len - old_len + body.len();
        }
    }

    // Pass 2: large pure-addition chunks.
    if total_len > target_bytes {
        for (path, body) in &mut chunks {
            if total_len <= target_bytes {
                break;
            }
            let (adds, dels) = count_chunk_delta(body);
            if adds > 0 && dels == 0 && body.lines().count() > 30 {
                let label = path.as_deref().unwrap_or("file").to_string();
                let old_len = body.len();
                *body = cap_diff_chunk(body, &label, 12, 4);
                total_len = total_len - old_len + body.len();
            }
        }
    }

    // Pass 3: any remaining oversized chunk (> 32 lines or > 1.5 KB), largest first.
    if total_len > target_bytes {
        let mut order: Vec<usize> = (0..chunks.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(chunks[i].1.len()));
        for idx in order {
            if total_len <= target_bytes {
                break;
            }
            let (ref path, ref mut body) = chunks[idx];
            if body.lines().count() > 22 || body.len() > 1_536 {
                let old_len = body.len();
                *body = cap_diff_chunk(body, path.as_deref().unwrap_or("file"), 12, 4);
                total_len = total_len - old_len + body.len();
            }
        }
    }

    // Pass 4a: tight convergence on largest remaining chunks (down to 6 head + 2 tail lines).
    if total_len > target_bytes {
        let mut order: Vec<usize> = (0..chunks.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(chunks[i].1.len()));
        for idx in order {
            if total_len <= target_bytes {
                break;
            }
            let (ref path, ref mut body) = chunks[idx];
            if body.lines().count() > 10 || body.len() > 768 {
                let old_len = body.len();
                *body = cap_diff_chunk(body, path.as_deref().unwrap_or("file"), 6, 2);
                total_len = total_len - old_len + body.len();
            }
        }
    }

    // Pass 4b: hard byte ceiling for massive 30+ file commits — collapse lowest-priority
    // then largest chunks to one-line summaries so the diff never overflows the host cap.
    if total_len > target_bytes {
        let mut order: Vec<usize> = (0..chunks.len()).collect();
        order.sort_by_key(|&i| {
            let low = chunks[i]
                .0
                .as_deref()
                .is_some_and(is_low_priority_diff_path);
            (!low, std::cmp::Reverse(chunks[i].1.len()))
        });
        for idx in order {
            if total_len <= target_bytes {
                break;
            }
            let (ref path, ref mut body) = chunks[idx];
            if body.len() > 160 {
                let label = path.as_deref().unwrap_or("file");
                let (adds, dels) = count_chunk_delta(body);
                let line_count = body.lines().count();
                let old_len = body.len();
                *body = format!(
                    "[tkr: omitted large diff {label} (+{adds}/-{dels}, {line_count} lines) | grep/read raw]\n"
                );
                total_len = total_len - old_len + body.len();
            }
        }
    }

    let mut out = preamble;
    for (_, body) in chunks {
        out.push_str(&body);
    }
    out
}

fn is_low_priority_diff_path(path: &str) -> bool {
    let lower = path.replace('\\', "/").to_ascii_lowercase();
    let filename = lower.rsplit('/').next().unwrap_or(&lower);
    lower.ends_with(".md")
        || lower.ends_with(".txt")
        || lower.ends_with(".rst")
        || filename.starts_with("changelog")
        || lower.starts_with("tests/fixtures/")
        || lower.contains("/fixtures/")
}

fn cap_diff_chunk(chunk: &str, path: &str, head_lines: usize, tail_lines: usize) -> String {
    const MAX_LINE_BYTES: usize = 360;
    let lines: Vec<&str> = chunk.split_inclusive('\n').collect();
    let has_long_line = lines.iter().any(|l| l.len() > MAX_LINE_BYTES);
    if lines.len() <= head_lines + tail_lines + 2 && !has_long_line {
        return chunk.to_string();
    }
    let push_capped = |dst: &mut String, line: &str| {
        if line.len() <= MAX_LINE_BYTES {
            dst.push_str(line);
        } else {
            let mut end = MAX_LINE_BYTES;
            while end > 0 && !line.is_char_boundary(end) {
                end -= 1;
            }
            dst.push_str(&line[..end]);
            dst.push_str("... [truncated]\n");
        }
    };
    let mut out = String::with_capacity(chunk.len().min(4096));
    if lines.len() <= head_lines + tail_lines + 2 {
        for l in &lines {
            push_capped(&mut out, l);
        }
        return out;
    }
    for l in &lines[..head_lines] {
        push_capped(&mut out, l);
    }
    let omitted = lines.len() - head_lines - tail_lines;
    out.push_str(&format!(
        "[tkr: +{omitted} diff lines omitted in {path} | grep/read raw]\n"
    ));
    for l in &lines[lines.len() - tail_lines..] {
        push_capped(&mut out, l);
    }
    out
}

/// Extracts up to 5 changed package version transitions from a `Cargo.lock` diff hunk
/// (e.g. `htmd 0.5.6 -> 0.7.0`) so omitted lockfiles still answer dependency-bump questions.
fn summarize_cargo_lock_changes(path: &str, chunk: &str) -> Option<String> {
    let filename = path.rsplit(['/', '\\']).next().unwrap_or(path);
    if filename != "Cargo.lock" {
        return None;
    }
    let mut current_pkg: Option<String> = None;
    let mut old_ver: Option<String> = None;
    let mut new_ver: Option<String> = None;
    let mut transitions: Vec<String> = Vec::new();

    let flush_pkg = |pkg: &mut Option<String>,
                     old_v: &mut Option<String>,
                     new_v: &mut Option<String>,
                     out: &mut Vec<String>| {
        if let Some(name) = pkg.take() {
            match (old_v.take(), new_v.take()) {
                (Some(o), Some(n)) if o != n => out.push(format!("{name} {o} -> {n}")),
                (None, Some(n)) => out.push(format!("+{name} {n}")),
                (Some(o), None) => out.push(format!("-{name} {o}")),
                _ => {}
            }
        } else {
            *old_v = None;
            *new_v = None;
        }
    };

    for line in chunk.lines() {
        let trimmed = line.trim_end_matches('\r');
        if let Some(rest) = trimmed
            .strip_prefix(" name = \"")
            .or_else(|| trimmed.strip_prefix("+name = \""))
            .or_else(|| trimmed.strip_prefix("-name = \""))
            .or_else(|| trimmed.strip_prefix("name = \""))
        {
            flush_pkg(
                &mut current_pkg,
                &mut old_ver,
                &mut new_ver,
                &mut transitions,
            );
            if let Some(name) = rest.strip_suffix('"') {
                current_pkg = Some(name.to_string());
            }
        } else if let Some(rest) = trimmed.strip_prefix("-version = \"") {
            if let Some(v) = rest.strip_suffix('"') {
                old_ver = Some(v.to_string());
            }
        } else if let Some(rest) = trimmed.strip_prefix("+version = \"") {
            if let Some(v) = rest.strip_suffix('"') {
                new_ver = Some(v.to_string());
            }
        } else if trimmed.starts_with("@@") {
            flush_pkg(
                &mut current_pkg,
                &mut old_ver,
                &mut new_ver,
                &mut transitions,
            );
        }
    }
    flush_pkg(
        &mut current_pkg,
        &mut old_ver,
        &mut new_ver,
        &mut transitions,
    );

    if transitions.is_empty() {
        return None;
    }
    let total = transitions.len();
    transitions.truncate(5);
    let mut summary = transitions.join(", ");
    if total > 5 {
        summary.push_str(&format!(", +{} more", total - 5));
    }
    Some(summary)
}

pub(crate) fn is_lockfile_path(path: &str) -> bool {
    let filename = path.rsplit(['/', '\\']).next().unwrap_or(path);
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
pub(crate) fn is_generated_noise_path(path: &str) -> bool {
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
        || path.ends_with(".generated.js")
        || path.ends_with(".generated.go")
        || path.ends_with(".designer.cs")
}
