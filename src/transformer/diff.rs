use crate::transformer::{TransformContext, TransformResult, Transformer};

/// Compacts `gh pr diff` output by omitting lockfile and generated-bundle hunks
/// while keeping all real source-code diffs untouched.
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

        for line in text.split_inclusive('\n') {
            if let Some(rest) = line.strip_prefix("diff --git ") {
                flush_chunk(&mut out, &current_chunk, current_file.as_deref());
                current_chunk.clear();
                current_file = extract_diff_path(rest);
            }
            current_chunk.push_str(line);
        }
        flush_chunk(&mut out, &current_chunk, current_file.as_deref());

        let compacted = out.len() != input.len() || out.as_bytes() != input;
        TransformResult {
            output: out.into_bytes(),
            compacted,
        }
    }
}

fn flush_chunk(out: &mut String, chunk: &str, path: Option<&str>) {
    if chunk.is_empty() {
        return;
    }
    if let Some(p) = path
        && is_lockfile_or_noise_path(p)
    {
        let line_count = chunk.lines().count();
        out.push_str(&format!(
            "[tkr: omitted lockfile diff {} ({} lines)]\n",
            p, line_count
        ));
        return;
    }
    out.push_str(chunk);
}

fn extract_diff_path(rest: &str) -> Option<String> {
    // Format: `a/path/to/file b/path/to/file`
    let b_part = rest.split_whitespace().nth(1)?;
    Some(b_part.strip_prefix("b/").unwrap_or(b_part).to_string())
}

fn is_lockfile_or_noise_path(path: &str) -> bool {
    let filename = path.rsplit('/').next().unwrap_or(path);
    matches!(
        filename,
        "Cargo.lock"
            | "package-lock.json"
            | "yarn.lock"
            | "pnpm-lock.yaml"
            | "poetry.lock"
            | "composer.lock"
            | "Gemfile.lock"
            | "go.sum"
            | "bun.lockb"
    )
}
