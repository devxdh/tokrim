//! 100% MIT `PostToolUse` output compactor (`tkr hook post` / `tkr hook claude-post`).
//!
//! Compacts oversized outputs that `PreToolUse` Bash rewriting cannot safely touch:
//! - **Uncovered large `Bash` outputs (`>= 4 KB`)**: `python3`, custom scripts, pipes,
//!   heredocs, and loops — compacted only when savings are high (`>= 30%` and `>= 1 KB`)
//!   or when the exact same command repeats unchanged in the same session (`dedup`).
//!   Never double-compacts commands already wrapped by `tkr`.
//! - **MCP tool outputs (`mcp__*`)**: elides base64 blobs, drops null/empty JSON fields,
//!   and caps oversized arrays while keeping valid JSON structure.
//! - **`WebFetch` / `web_fetch` outputs**: converts HTML to clean Markdown (with `base64-elide`)
//!   or compacts JSON responses.
//!
//! Protocol invariants:
//! - **Never mutates `Read`, `Edit`, `Write`, `MultiEdit`, or `NotebookEdit`** (exact-string edits must stay verbatim).
//! - **Fail-open everywhere:** any parse error or unsupported tool emits nothing and exits `0`.
//! - **Never inflates:** if compacted output is not materially smaller than raw, emits nothing.
//! - **Full `.raw` recovery:** heavy trims spill the original text to a content-addressed `.raw` file.

use serde_json::{Value, json};

use crate::dedup::{self, DedupConfig, DedupInput, DedupOutcome};
use crate::router::{self, JsonProfile, Pipeline};
use crate::stats;
use crate::transformer;

/// Minimum payload size (bytes) before `PostToolUse` compacts MCP/WebFetch outputs.
const MIN_POST_BYTES: usize = 1024;

/// Higher floor for uncovered `Bash` outputs so small everyday shell results stay untouched.
const MIN_POST_BASH_BYTES: usize = 4096;

/// Minimum savings required before replacing an uncovered `Bash` output.
const MIN_POST_BASH_SAVED_BYTES: usize = 1024;
const MIN_POST_BASH_SAVED_PCT: usize = 30;

/// Handles a `PostToolUse` JSON payload from `stdin` without touching `stats.tsv`.
/// Used by unit tests; CLI hook entrypoint calls [`handle_claude_post_with_stats`].
pub fn handle_claude_post(val: &Value) -> Option<String> {
    handle_claude_post_inner(val, false)
}

/// Same as [`handle_claude_post`], and records local savings to `stats.tsv`.
pub fn handle_claude_post_with_stats(val: &Value) -> Option<String> {
    handle_claude_post_inner(val, true)
}

fn handle_claude_post_inner(val: &Value, record_stats: bool) -> Option<String> {
    let tool_name = val.get("tool_name").and_then(Value::as_str)?;
    let raw_text = extract_response_text(val.get("tool_response")?)?;
    let is_bash = matches!(tool_name, "Bash" | "bash" | "PowerShell" | "powershell");

    if is_bash {
        return handle_post_bash(val, &raw_text, record_stats);
    }

    let pipeline = select_post_pipeline(tool_name, val)?;
    if raw_text.len() < MIN_POST_BYTES {
        return None;
    }

    let safe_tool = if tool_name.starts_with("mcp__") {
        "post_mcp"
    } else {
        "post_webfetch"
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

    if record_stats {
        let _ = stats::record_run_to_path(
            &stats::default_stats_path(),
            safe_tool,
            raw_text.len(),
            final_text.len(),
            out.spilled,
        );
    }
    Some(build_post_response(final_text))
}

/// Compacts large (`>= 4 KB`) outputs from uncovered Bash commands (`python3`, scripts,
/// pipes, loops) that `PreToolUse` intentionally left untouched.
fn handle_post_bash(val: &Value, raw_text: &str, record_stats: bool) -> Option<String> {
    if raw_text.len() < MIN_POST_BASH_BYTES {
        return None;
    }
    // Never double-compact commands already wrapped by `tkr` or containing a `tkr` pointer.
    let cmd = val
        .get("tool_input")
        .and_then(|ti| ti.get("command"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if already_tkr_wrapped(cmd, raw_text) {
        return None;
    }

    // Session-scoped repeat-run dedup for repeated uncovered scripts (e.g. `python3 test.py`).
    if let Some(sid) = val
        .get("session_id")
        .or_else(|| val.get("sessionId"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        && !cmd.is_empty()
        && let Some(cfg) = DedupConfig::for_session(format!("post-{sid}"))
    {
        let cwd = val.get("cwd").and_then(Value::as_str).unwrap_or(".");
        let cmd_args = [cmd.to_string()];
        let outcome = dedup::apply_dedup(
            &cfg,
            &DedupInput {
                cwd,
                tool: "post_bash",
                args: &cmd_args,
                exit_code: 0,
                raw_bytes: raw_text.len(),
                compacted_stdout: raw_text.as_bytes(),
                compacted_stderr: &[],
            },
        );
        match outcome {
            DedupOutcome::Unchanged { message } | DedupOutcome::Delta { message }
                if message.len() < raw_text.len() =>
            {
                if record_stats {
                    let _ = stats::record_run_to_path(
                        &stats::default_stats_path(),
                        "post_bash",
                        raw_text.len(),
                        message.len(),
                        false,
                    );
                }
                return Some(build_post_response(message));
            }
            _ => {}
        }
    }

    let pipeline = sniff_post_bash_pipeline(raw_text)?;
    let out = transformer::apply_pipeline_with_pointer(
        pipeline,
        "post_bash",
        &[],
        raw_text.as_bytes().to_vec(),
    );
    let mut final_text = String::from_utf8(out.bytes).ok()?;
    if let Some(ptr) = out.stderr_pointer {
        if !final_text.ends_with('\n') {
            final_text.push('\n');
        }
        final_text.push_str(&ptr);
    }

    let saved = raw_text.len().saturating_sub(final_text.len());
    let pct = (saved * 100).checked_div(raw_text.len()).unwrap_or(0);
    // Strict minimum-ROI gate: never perturb Bash output unless compaction materially pays off.
    if saved < MIN_POST_BASH_SAVED_BYTES || pct < MIN_POST_BASH_SAVED_PCT {
        return None;
    }

    if record_stats {
        let _ = stats::record_run_to_path(
            &stats::default_stats_path(),
            "post_bash",
            raw_text.len(),
            final_text.len(),
            out.spilled,
        );
    }
    Some(build_post_response(final_text))
}

fn build_post_response(updated: String) -> String {
    json!({
        "hookSpecificOutput": {
            "hookEventName": "PostToolUse",
            "updatedToolOutput": updated,
        }
    })
    .to_string()
}

fn already_tkr_wrapped(cmd: &str, raw_text: &str) -> bool {
    if raw_text.contains("[tkr: ") {
        return true;
    }
    cmd.split_whitespace().any(|tok| {
        let base = tok.rsplit(['/', '\\']).next().unwrap_or(tok);
        base == "tkr" || base == "tkr.exe"
    })
}

fn sniff_post_bash_pipeline(raw_text: &str) -> Option<Pipeline> {
    let bytes = raw_text.as_bytes();
    let p = router::sniff_pipe_pipeline(&[], bytes);
    match p {
        Pipeline::Json(_) | Pipeline::Html | Pipeline::Diff | Pipeline::Logs => Some(p),
        _ => {
            // Fall back to Logs cleaner only when multi-line output looks like repetitive/noisy logs.
            let line_count = raw_text.lines().count();
            if line_count >= 25 {
                Some(Pipeline::Logs)
            } else {
                None
            }
        }
    }
}

/// Picks a safe compaction pipeline for non-Bash `tool_name`.
///
/// Explicitly returns `None` for `Read`, `Edit`, `Write`, `MultiEdit`, `NotebookEdit`,
/// and `Bash` (handled separately by `handle_post_bash` with stricter thresholds).
pub fn select_post_pipeline(tool_name: &str, val: &Value) -> Option<Pipeline> {
    // Never touch Read/Edit/Write so subsequent exact-string edits always match disk.
    if matches!(
        tool_name,
        "Read"
            | "read"
            | "Edit"
            | "edit"
            | "Write"
            | "write"
            | "Bash"
            | "bash"
            | "MultiEdit"
            | "NotebookEdit"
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
