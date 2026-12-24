//! 100% MIT `PostToolUse` output compactor (`tkr hook post` / `tkr hook claude-post`).
//!
//! Compacts oversized outputs from **non-Bash** tools that `PreToolUse` cannot rewrite:
//! - MCP tool outputs (`mcp__*`): elides base64 blobs, drops null/empty JSON fields,
//!   and caps oversized arrays while keeping valid JSON structure.
//! - `WebFetch` / `web_fetch` outputs: converts HTML to clean Markdown (with `base64-elide`)
//!   or compacts JSON responses.
//!
//! Protocol invariants:
//! - **Never mutates `Read`** (source/config files must stay verbatim for subsequent `Edit` calls).
//! - **Fail-open everywhere:** any parse error or unsupported tool emits nothing and exits `0`.
//! - **Never inflates:** if compacted output is not smaller than raw, emits nothing.
//! - **Full `.raw` recovery:** heavy trims spill the original text to a content-addressed `.raw` file.

use serde_json::{Value, json};

use crate::router::{JsonProfile, Pipeline};
use crate::transformer;

/// Minimum payload size (bytes) before `PostToolUse` attempts compaction.
const MIN_POST_BYTES: usize = 1024;

/// Handles a `PostToolUse` JSON payload from `stdin` and returns the optional
/// `hookSpecificOutput` JSON string to print to `stdout`.
pub fn handle_claude_post(val: &Value) -> Option<String> {
    let tool_name = val.get("tool_name").and_then(Value::as_str)?;
    let pipeline = select_post_pipeline(tool_name, val)?;

    let raw_text = extract_response_text(val.get("tool_response")?)?;
    if raw_text.len() < MIN_POST_BYTES {
        return None;
    }

    let safe_tool = if tool_name.starts_with("mcp__") {
        "mcp"
    } else {
        "webfetch"
    };
    let out = transformer::apply_pipeline_with_pointer(
        pipeline,
        safe_tool,
        &[],
        raw_text.as_bytes().to_vec(),
    );
    if out.bytes.len() >= raw_text.len() {
        return None;
    }

    let mut final_text = String::from_utf8(out.bytes).ok()?;
    if let Some(ptr) = out.stderr_pointer {
        if !final_text.ends_with('\n') {
            final_text.push('\n');
        }
        final_text.push_str(&ptr);
    }

    if final_text.len() >= raw_text.len() {
        return None;
    }

    let response = json!({
        "hookSpecificOutput": {
            "hookEventName": "PostToolUse",
            "updatedToolOutput": final_text,
        }
    });
    Some(response.to_string())
}

/// Picks a safe compaction pipeline for `tool_name`.
///
/// Explicitly returns `None` for `Read`, `Edit`, `Write`, `Bash`, and other tools
/// whose outputs must remain verbatim or are already handled by `PreToolUse`.
pub fn select_post_pipeline(tool_name: &str, val: &Value) -> Option<Pipeline> {
    // Never touch Read/Edit/Write so subsequent exact-string edits always match disk.
    if matches!(
        tool_name,
        "Read" | "read" | "Edit" | "edit" | "Write" | "write" | "Bash" | "bash" | "MultiEdit"
    ) {
        return None;
    }

    let is_mcp = tool_name.starts_with("mcp__");
    let is_web = matches!(
        tool_name.to_ascii_lowercase().as_str(),
        "webfetch" | "web_fetch" | "fetch_url" | "fetch"
    );
    if !is_mcp && !is_web {
        return None;
    }

    let text = extract_response_text(val.get("tool_response")?)?;
    let trimmed = text.trim_start();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return Some(Pipeline::Json(JsonProfile::Generic));
    }
    if is_web || looks_like_html(trimmed) {
        return Some(Pipeline::Html);
    }
    None
}

fn extract_response_text(resp: &Value) -> Option<String> {
    if let Some(s) = resp.as_str() {
        return Some(s.to_string());
    }
    if resp.is_object() || resp.is_array() {
        if let Some(s) = resp.get("content").and_then(Value::as_str) {
            return Some(s.to_string());
        }
        if let Some(s) = resp.get("body").and_then(Value::as_str) {
            return Some(s.to_string());
        }
        if let Some(s) = resp.get("result").and_then(Value::as_str) {
            return Some(s.to_string());
        }
        return serde_json::to_string(resp).ok();
    }
    None
}

fn looks_like_html(trimmed: &str) -> bool {
    let lower_head: String = trimmed
        .chars()
        .take(128)
        .collect::<String>()
        .to_ascii_lowercase();
    lower_head.starts_with("<!doctype html")
        || lower_head.starts_with("<html")
        || lower_head.contains("<body")
        || lower_head.contains("<main")
        || lower_head.contains("<article")
}
