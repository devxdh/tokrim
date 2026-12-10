use crate::transformer::{TransformContext, TransformResult, Transformer};

/// Compacts tabular `gh pr list`, `gh issue list`, and `gh run list` output
/// by collapsing tab/whitespace padding into clean ` | `-separated rows.
pub struct ListTransformer;

impl Transformer for ListTransformer {
    fn transform(&self, input: &[u8], _ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        if text.trim().is_empty() {
            return TransformResult {
                output: Vec::new(),
                compacted: !input.is_empty(),
            };
        }

        let mut out = String::with_capacity(text.len());
        for line in text.lines() {
            let cols: Vec<&str> = line
                .split('\t')
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .collect();
            if !cols.is_empty() {
                out.push_str(&cols.join(" | "));
                out.push('\n');
            }
        }

        let compacted = out.len() != input.len() || out.as_bytes() != input;
        TransformResult {
            output: out.into_bytes(),
            compacted,
        }
    }
}
