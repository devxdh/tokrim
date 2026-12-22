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

        for line in text.split_inclusive('\n') {
            if let Some(rest) = line.strip_prefix("diff --git ") {
                if flush_chunk(&mut out, &current_chunk, current_file.as_deref()) {
                    kept_non_noise_chunks += 1;
                }
                current_chunk.clear();
                current_file = extract_diff_path(rest);
            }
            current_chunk.push_str(line);
        }
        if flush_chunk(&mut out, &current_chunk, current_file.as_deref()) {
            kept_non_noise_chunks += 1;
        }

        // Why: For tiny lockfile-only PRs (e.g. a 17-line Dependabot bump), omitting the
        // sole diff chunk leaves zero code context and forces extra follow-up tool calls.
        if kept_non_noise_chunks == 0 && input.len() <= 2048 && text.lines().count() <= 40 {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        }

        let compacted = out.len() != input.len() || out.as_bytes() != input;
        TransformResult {
            output: out.into_bytes(),
            compacted,
        }
    }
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
            out.push_str(&format!(
                "[tkr: omitted lockfile diff {} ({} lines)]\n",
                p, line_count
            ));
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
    out.push_str(chunk);
    true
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
            | "yarn.lock"
            | "pnpm-lock.yaml"
            | "poetry.lock"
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
    )
}

/// Returns true when the path is a minified bundle, source map, snapshot, or generated protobuf.
fn is_generated_noise_path(path: &str) -> bool {
    path.ends_with(".min.js")
        || path.ends_with(".min.css")
        || path.ends_with(".js.map")
        || path.ends_with(".css.map")
        || path.ends_with(".snap")
        || path.ends_with(".pb.go")
}
