pub mod html;
pub mod json;
pub mod logs;
pub mod markdown;

/// Contextual metadata passed to every transformer.
#[derive(Debug, Clone, Copy)]
pub struct TransformContext<'a> {
    pub tool: &'a str,
    pub args: &'a [String],
}

/// Output produced by a transformer pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransformResult {
    pub output: Vec<u8>,
    /// True when the transformer actively rewrote or compacted the input.
    pub compacted: bool,
}

/// Rule-based output compactor (no LLM calls).
pub trait Transformer {
    fn transform(
        &self,
        input: &[u8],
        ctx: &TransformContext<'_>,
    ) -> TransformResult;
}
