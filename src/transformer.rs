//! Format-specific output cleaners used by `tkr` after routing.
//!
//! Each submodule implements [`Transformer`] for one output kind:
//! - [`markdown`] cleans GitHub PR, issue, and comment Markdown.
//! - [`logs`] cleans GitHub Actions / CI logs.
//! - [`json`] prunes empty fields and GitHub API boilerplate from JSON.
//! - [`html`] converts web pages into clean Markdown.
//! - [`diff`] replaces lockfile hunks in `gh pr diff` with one-line summaries.
//! - [`list`] turns tab-padded `gh pr/issue/run list` tables into ` | `-separated rows.

pub mod base64;
pub mod build;
pub mod cargo;
pub mod describe;
pub mod diff;
pub mod fs;
pub mod git;
pub mod go;
pub mod html;
pub mod infra;
pub mod jsdiag;
pub mod json;
pub mod jspkg;
pub mod jstest;
pub mod list;
pub mod logs;
pub mod markdown;
pub mod pytest;
pub mod pytool;
pub mod redact;
pub mod search;

/// Contextual metadata passed to every transformer.
#[derive(Debug, Clone, Copy)]
pub struct TransformContext<'a> {
    /// Name of the wrapped tool (`"gh"`, `"curl"`, `"wget"`, or `"pipe"`).
    pub tool: &'a str,
    /// Arguments passed to the wrapped tool after the tool name.
    pub args: &'a [String],
}

/// Output produced by a transformer pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransformResult {
    /// Cleaned bytes ready to send to `stdout` or pass to `spill`.
    pub output: Vec<u8>,
    /// True when the transformer actively rewrote or compacted the input.
    pub compacted: bool,
}

/// Rule-based output compactor that runs locally using fixed format rules.
pub trait Transformer {
    /// Transforms `input` bytes using `ctx` metadata and returns the cleaned output.
    fn transform(&self, input: &[u8], ctx: &TransformContext<'_>) -> TransformResult;
}

/// Output produced by running a routed [`crate::router::Pipeline`] and [`crate::spill::maybe_spill`].
pub struct PipelineOutput {
    /// Final compacted bytes (or raw bytes when unchanged/passthrough).
    pub bytes: Vec<u8>,
    /// True if a `.raw` spill file was written.
    pub spilled: bool,
    /// One-line recovery pointer (`[tkr: compacted ... | raw: ...]`), populated when
    /// `pointer_on_stdout` was `false` (e.g. JSON pipelines) so callers can emit it separately.
    pub stderr_pointer: Option<String>,
}

/// Runs the selected transformer on `raw` without writing a `.raw` file.
///
/// Used by `tkr audit` to measure real compaction without leaving backup files
/// or updating `stats.tsv`. Returns the raw bytes unchanged if the transformer
/// would make the output larger.
pub fn transform_only(
    pipeline: crate::router::Pipeline,
    tool: &str,
    args: &[String],
    raw: &[u8],
) -> (Vec<u8>, Option<String>) {
    use crate::router::Pipeline;
    if pipeline == Pipeline::Passthrough {
        return (raw.to_vec(), None);
    }

    let ctx = TransformContext { tool, args };
    let mut json_note: Option<String> = None;
    let transformed = match pipeline {
        Pipeline::Markdown => markdown::MarkdownTransformer.transform(raw, &ctx),
        Pipeline::Logs => logs::LogsTransformer.transform(raw, &ctx),
        Pipeline::Describe => describe::DescribeTransformer.transform(raw, &ctx),
        Pipeline::Diff => diff::DiffTransformer.transform(raw, &ctx),
        Pipeline::Git => git::GitTransformer.transform(raw, &ctx),
        Pipeline::Pytest => pytest::PytestTransformer.transform(raw, &ctx),
        Pipeline::PyTool => pytool::PyToolTransformer.transform(raw, &ctx),
        Pipeline::Cargo => cargo::CargoTransformer.transform(raw, &ctx),
        Pipeline::Go => go::GoTransformer.transform(raw, &ctx),
        Pipeline::Infra => infra::InfraTransformer.transform(raw, &ctx),
        Pipeline::Build => build::BuildTransformer.transform(raw, &ctx),
        Pipeline::JsTest => jstest::JsTestTransformer.transform(raw, &ctx),
        Pipeline::JsDiag => jsdiag::JsDiagTransformer.transform(raw, &ctx),
        Pipeline::JsPkg => jspkg::JsPkgTransformer.transform(raw, &ctx),
        Pipeline::List => list::ListTransformer.transform(raw, &ctx),
        Pipeline::Search => search::SearchTransformer.transform(raw, &ctx),
        Pipeline::Fs => fs::FsTransformer.transform(raw, &ctx),
        Pipeline::Json(profile) => {
            let (res, note) = json::JsonTransformer { profile }.transform_with_report(raw, &ctx);
            json_note = note;
            res
        }
        Pipeline::Html => html::HtmlTransformer.transform(raw, &ctx),
        Pipeline::Passthrough => unreachable!(),
    };

    if transformed.output.len() >= raw.len() {
        return (raw.to_vec(), json_note);
    }
    (transformed.output, json_note)
}

/// Runs the selected transformer on `raw` and applies [`crate::spill::maybe_spill`].
///
/// For `Pipeline::Json(_)`, `cfg.pointer_on_stdout` and `cfg.cap_utf8_on_overflow` are
/// set to `false` so JSON output stays syntactically valid and any spill pointer is
/// returned in [`PipelineOutput::stderr_pointer`].
pub fn apply_pipeline_with_pointer(
    pipeline: crate::router::Pipeline,
    tool: &str,
    args: &[String],
    raw: Vec<u8>,
) -> PipelineOutput {
    use crate::router::Pipeline;
    use crate::spill::{self, SpillConfig};

    if pipeline == Pipeline::Passthrough {
        return PipelineOutput {
            bytes: raw,
            spilled: false,
            stderr_pointer: None,
        };
    }

    let ctx = TransformContext { tool, args };
    let mut json_note: Option<String> = None;
    let transformed = match pipeline {
        Pipeline::Markdown => markdown::MarkdownTransformer.transform(&raw, &ctx),
        Pipeline::Logs => logs::LogsTransformer.transform(&raw, &ctx),
        Pipeline::Describe => describe::DescribeTransformer.transform(&raw, &ctx),
        Pipeline::Diff => diff::DiffTransformer.transform(&raw, &ctx),
        Pipeline::Git => git::GitTransformer.transform(&raw, &ctx),
        Pipeline::Pytest => pytest::PytestTransformer.transform(&raw, &ctx),
        Pipeline::PyTool => pytool::PyToolTransformer.transform(&raw, &ctx),
        Pipeline::Cargo => cargo::CargoTransformer.transform(&raw, &ctx),
        Pipeline::Go => go::GoTransformer.transform(&raw, &ctx),
        Pipeline::Infra => infra::InfraTransformer.transform(&raw, &ctx),
        Pipeline::Build => build::BuildTransformer.transform(&raw, &ctx),
        Pipeline::JsTest => jstest::JsTestTransformer.transform(&raw, &ctx),
        Pipeline::JsDiag => jsdiag::JsDiagTransformer.transform(&raw, &ctx),
        Pipeline::JsPkg => jspkg::JsPkgTransformer.transform(&raw, &ctx),
        Pipeline::List => list::ListTransformer.transform(&raw, &ctx),
        Pipeline::Search => search::SearchTransformer.transform(&raw, &ctx),
        Pipeline::Fs => fs::FsTransformer.transform(&raw, &ctx),
        Pipeline::Json(profile) => {
            let (res, note) = json::JsonTransformer { profile }.transform_with_report(&raw, &ctx);
            json_note = note;
            res
        }
        Pipeline::Html => html::HtmlTransformer.transform(&raw, &ctx),
        Pipeline::Passthrough => unreachable!(),
    };

    let mut cfg = SpillConfig::default();
    if matches!(pipeline, Pipeline::Json(_)) {
        cfg.pointer_on_stdout = false;
        cfg.cap_utf8_on_overflow = false;
    }

    // Never inflate output beyond raw when raw already fits inside the inline budget,
    // and enforce a "First, Do No Harm" minimum-ROI floor so small everyday commands
    // pass through 100% verbatim instead of risking extra agent turns for trivial cuts.
    // Users can override the raw floor via `TOKRIM_MIN_BYTES` (e.g. `4096` or `0`).
    if raw.len() <= cfg.max_output_bytes {
        let min_bytes_override = std::env::var("TOKRIM_MIN_BYTES")
            .ok()
            .and_then(|v| v.parse::<usize>().ok());
        if let Some(floor) = min_bytes_override
            && raw.len() < floor
        {
            return PipelineOutput {
                bytes: redact_low_roi_bytes(pipeline, raw),
                spilled: false,
                stderr_pointer: None,
            };
        }
        let saved = raw.len().saturating_sub(transformed.output.len());
        let pct = (saved * 100).checked_div(raw.len()).unwrap_or(0);
        let is_test_runner = matches!(
            pipeline,
            Pipeline::Cargo | Pipeline::Go | Pipeline::Pytest | Pipeline::JsTest
        );
        let is_compact_header_pipeline = matches!(pipeline, Pipeline::Markdown | Pipeline::Diff);
        let from_hook = crate::runner::is_hook_mode();
        let hook_low_roi = from_hook
            && min_bytes_override != Some(0)
            && raw.len() < 1_536
            && saved < 512
            && pct < 60
            && !(is_compact_header_pipeline && saved >= 120);
        let low_roi = transformed.output.len() >= raw.len()
            || hook_low_roi
            || (is_test_runner
                && raw.len() < 1_024
                && (raw.len() < 160 || (saved < 128 && pct < 75)))
            || (!is_test_runner
                && raw.len() < 1_024
                && pct < 35
                && !(is_compact_header_pipeline && saved >= 120))
            || (!is_test_runner && saved < 64 && raw.len() < 4_096);
        if low_roi {
            return PipelineOutput {
                bytes: redact_low_roi_bytes(pipeline, raw),
                spilled: false,
                stderr_pointer: None,
            };
        }
    }

    let clean_pass_hint = matches!(
        pipeline,
        Pipeline::Cargo
            | Pipeline::Go
            | Pipeline::Pytest
            | Pipeline::JsTest
            | Pipeline::Build
            | Pipeline::PyTool
            | Pipeline::JsDiag
    ) && is_clean_pass_summary(&transformed.output);

    // Ensure every compacted text pipeline redacts secrets consistently (`Pipeline::Json(_)`
    // redacts leaf strings inside `json::compact_value` to preserve valid JSON).
    let compacted_bytes = if matches!(pipeline, Pipeline::Json(_)) {
        transformed.output
    } else {
        redact_low_roi_bytes(pipeline, transformed.output)
    };

    match spill::maybe_spill_with_hint(&raw, &compacted_bytes, tool, &cfg, clean_pass_hint) {
        Ok(outcome) => {
            let spilled = outcome.pointer.is_some();
            let stderr_pointer = if !cfg.pointer_on_stdout {
                outcome.pointer.map(|ptr| {
                    if let Some(note) = json_note {
                        if let Some(prefix) = ptr.strip_suffix(']') {
                            format!("{prefix} | {note}]")
                        } else {
                            format!("{ptr} ({note})")
                        }
                    } else {
                        ptr
                    }
                })
            } else {
                None
            };
            PipelineOutput {
                bytes: outcome.output,
                spilled,
                stderr_pointer,
            }
        }
        Err(e) => {
            eprintln!("tkr: warning: failed to save raw spill: {}", e);
            let bytes = if cfg.cap_utf8_on_overflow && compacted_bytes.len() > cfg.max_output_bytes
            {
                spill::error_focused_cap_utf8(&compacted_bytes, cfg.max_output_bytes)
            } else {
                compacted_bytes
            };
            PipelineOutput {
                bytes,
                spilled: false,
                stderr_pointer: None,
            }
        }
    }
}

/// Returns `true` when compacted output reports a clean pass/build with zero errors.
fn is_clean_pass_summary(out: &[u8]) -> bool {
    let text = String::from_utf8_lossy(out);
    if text.contains("FAILED")
        || text.contains("error[")
        || text.contains("panicked at")
        || text.contains("FAIL\t")
        || text.contains("--- FAIL:")
    {
        return false;
    }
    let first = text.lines().next().unwrap_or("").trim();
    (first.starts_with("ok: ") && first.contains("0 failed"))
        || first.starts_with("ok (")
        || first == "ok"
}

/// Redacts credentials even when a transformation is discarded by the low-ROI raw fallback.
/// Preserves the valid-JSON `stdout` invariant by redacting JSON leaf strings structurally
/// when direct text redaction would break JSON (e.g., unterminated PEM or paginated arrays).
fn redact_low_roi_bytes(pipeline: crate::router::Pipeline, raw: Vec<u8>) -> Vec<u8> {
    if !redact::is_enabled() {
        return raw;
    }
    match std::str::from_utf8(&raw) {
        Ok(text) => match redact::redact_secrets(text) {
            std::borrow::Cow::Borrowed(_) => raw,
            std::borrow::Cow::Owned(redacted) => {
                if !matches!(pipeline, crate::router::Pipeline::Json(_)) {
                    return redacted.into_bytes();
                }
                let bytes = redacted.into_bytes();
                if serde_json::from_slice::<serde_json::Value>(&bytes).is_ok() {
                    return bytes;
                }
                if let Ok(mut val) = serde_json::from_slice::<serde_json::Value>(&raw) {
                    redact_json_strings(&mut val);
                    if let Ok(out) = serde_json::to_vec(&val) {
                        return out;
                    }
                }
                // Fallback for concatenated paginated JSON arrays (`[{...}][{...}]`).
                let mut stream =
                    serde_json::Deserializer::from_str(text).into_iter::<serde_json::Value>();
                let mut docs = Vec::new();
                while let Some(Ok(mut v)) = stream.next() {
                    redact_json_strings(&mut v);
                    if let Ok(s) = serde_json::to_string(&v) {
                        docs.push(s);
                    }
                }
                if !docs.is_empty() {
                    return docs.join("\n").into_bytes();
                }
                bytes
            }
        },
        Err(_) => raw,
    }
}

fn redact_json_strings(val: &mut serde_json::Value) {
    match val {
        serde_json::Value::String(s) => {
            if let std::borrow::Cow::Owned(r) = redact::redact_secrets(s) {
                *s = r;
            }
        }
        serde_json::Value::Array(arr) => {
            for v in arr {
                redact_json_strings(v);
            }
        }
        serde_json::Value::Object(map) => {
            for v in map.values_mut() {
                redact_json_strings(v);
            }
        }
        _ => {}
    }
}

/// Collapses runs of multiple blank lines into at most one blank line and trims trailing spaces,
/// while leaving fenced code block bodies byte-for-byte intact (CommonMark fence-length rules).
pub(crate) fn collapse_blank_lines_preserving_fences(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut blank_run = 0usize;
    let mut fence: Option<(char, usize)> = None;

    for raw_line in input.split_inclusive('\n') {
        let line = raw_line.strip_suffix('\n').unwrap_or(raw_line);
        let line = line.strip_suffix('\r').unwrap_or(line);
        let trimmed_start = line.trim_start();
        if let Some((fence_ch, fence_len)) = fence {
            out.push_str(line);
            out.push('\n');
            if is_closing_fence(trimmed_start, fence_ch, fence_len) {
                fence = None;
            }
            blank_run = 0;
            continue;
        }
        if let Some(opened) = opening_fence(trimmed_start) {
            out.push_str(line);
            out.push('\n');
            fence = Some(opened);
            blank_run = 0;
            continue;
        }
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            blank_run += 1;
            if blank_run <= 1 && !out.is_empty() {
                out.push('\n');
            }
        } else {
            blank_run = 0;
            out.push_str(trimmed);
            out.push('\n');
        }
    }
    if out.is_empty() {
        return String::new();
    }
    if fence.is_some() {
        return out;
    }
    while out.ends_with('\n') {
        out.pop();
    }
    out.push('\n');
    out
}

/// Returns `(fence_char, fence_len)` when `trimmed` opens a CommonMark fenced code block.
/// Rejects backtick fences whose info string contains another backtick (e.g. inline `` ```foo``` ``).
pub(crate) fn opening_fence(trimmed: &str) -> Option<(char, usize)> {
    let ch = trimmed.chars().next()?;
    if ch != '`' && ch != '~' {
        return None;
    }
    let len = trimmed.chars().take_while(|&c| c == ch).count();
    if len < 3 {
        return None;
    }
    let info = trimmed[len..].trim_end_matches(['\r', '\n']);
    if ch == '`' && info.contains('`') {
        return None;
    }
    Some((ch, len))
}

/// Returns `true` when `trimmed` closes an active CommonMark fenced code block.
pub(crate) fn is_closing_fence(trimmed: &str, fence_ch: char, fence_len: usize) -> bool {
    let close_len = trimmed.chars().take_while(|&c| c == fence_ch).count();
    close_len >= fence_len && trimmed[close_len..].trim().is_empty()
}

/// Collapses runs of multiple blank lines into at most one blank line and trims trailing spaces.
pub(crate) fn collapse_blank_lines(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut blank_run = 0usize;
    for line in input.lines() {
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            blank_run += 1;
            if blank_run <= 1 && !out.is_empty() {
                out.push('\n');
            }
        } else {
            blank_run = 0;
            out.push_str(trimmed);
            out.push('\n');
        }
    }
    if out.is_empty() {
        String::new()
    } else {
        out.trim_end().to_string() + "\n"
    }
}

/// Normalizes volatile parts of a diagnostic line (hex addresses like `0x7fff1234`,
/// durations like `123ms` / `1.45s`, and PID numbers) so repeated diagnostics hash equally.
pub fn normalize_diag_signature(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < bytes.len() {
        // Hex pointer / address: 0x[0-9a-fA-F]{6,}
        if bytes[i] == b'0' && i + 1 < bytes.len() && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X')
        {
            let mut j = i + 2;
            while j < bytes.len() && bytes[j].is_ascii_hexdigit() {
                j += 1;
            }
            if j - (i + 2) >= 6 {
                out.push_str("0xADDR");
                i = j;
                continue;
            }
        }
        // Durations like `12ms`, `1.45s`, `300us`
        if bytes[i].is_ascii_digit() {
            let mut j = i;
            let mut saw_dot = false;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || (bytes[j] == b'.' && !saw_dot)) {
                if bytes[j] == b'.' {
                    saw_dot = true;
                }
                j += 1;
            }
            let suffix = &bytes[j..];
            let dur_len = if suffix.starts_with(b"ms") || suffix.starts_with(b"us") {
                2
            } else if suffix.starts_with(b"s")
                && suffix
                    .get(1)
                    .is_none_or(|c| !c.is_ascii_alphanumeric() && *c != b'_')
            {
                1
            } else {
                0
            };
            if dur_len > 0 && j > i {
                out.push_str("<dur>");
                i = j + dur_len;
                continue;
            }
        }
        // Advance safely by UTF-8 character boundary.
        let ch = line[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Splits a line on tabs or runs of 2+ ASCII spaces, keeping single spaces inside cell values.
pub(crate) fn split_multi_space(line: &str) -> Vec<&str> {
    let bytes = line.as_bytes();
    let mut cols = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\t' {
            let cell = line[start..i].trim();
            if !cell.is_empty() {
                cols.push(cell);
            }
            i += 1;
            start = i;
            continue;
        }
        if bytes[i] == b' ' && i + 1 < bytes.len() && bytes[i + 1] == b' ' {
            let cell = line[start..i].trim();
            if !cell.is_empty() {
                cols.push(cell);
            }
            while i < bytes.len() && bytes[i] == b' ' {
                i += 1;
            }
            start = i;
            continue;
        }
        i += 1;
    }
    let tail = line[start..].trim();
    if !tail.is_empty() {
        cols.push(tail);
    }
    cols
}
