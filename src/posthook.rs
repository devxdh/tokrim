//! 100% MIT multi-harness `PostToolUse` output compactor:
//! - Claude Code: `tkr hook post` / `tkr hook claude-post` (`updatedToolOutput`)
//! - GitHub Copilot CLI: `tkr hook post-copilot` (`modifiedResult.textResultForLlm`)
//! - Cursor (MCP only): `tkr hook post-cursor` (`updated_mcp_tool_output`)
//! - OpenClaw (`tool_result_persist`): `tkr hook post-openclaw` (`{"result": ...}`)
//! - Pi (`tool_result`): `tkr hook post-pi` (`{"text": ...}`)
//!
//! Compacts oversized outputs that `PreToolUse` Bash rewriting cannot safely touch:
//! - **Uncovered large shell outputs (`>= 4 KB`)**: `python3`, custom scripts, pipes,
//!   heredocs, and loops — compacted only when savings are high (`>= 30%` and `>= 1 KB`)
//!   or when the exact same command repeats unchanged in the same session (`dedup`).
//!   Never double-compacts commands already wrapped by `tkr`.
//! - **MCP tool outputs (`mcp__*`)**: elides base64 blobs, drops null/empty JSON fields,
//!   and caps oversized arrays while keeping valid JSON structure.
//! - **`WebFetch` / `web_fetch` outputs**: converts HTML to clean Markdown (with `base64-elide`)
//!   or compacts JSON responses.
//! - **Deterministic credential redaction**: masks high-confidence secrets & PEM private keys
//!   before outputs enter LLM context (opt-out via `TOKRIM_REDACT=0`).
//!
//! Protocol invariants:
//! - **Never mutates `Read`, `Edit`, `Write`, `MultiEdit`, or `NotebookEdit`** (exact-string edits must stay verbatim).
//! - **Fail-open everywhere:** any parse error or unsupported tool emits nothing and exits `0`.
//! - **Never inflates:** if compacted output is not materially smaller than raw (unless redacting secrets), emits nothing.
//! - **Full `.raw` recovery:** heavy trims spill the original text to a content-addressed `.raw` file.

use serde_json::{Value, json};

use crate::dedup::{self, DedupConfig, DedupInput, DedupOutcome};
use crate::edit_rescue;
use crate::router::{self, JsonProfile, Pipeline};
use crate::spill;
use crate::stats;
use crate::transformer;
use crate::transformer::redact;

/// Minimum payload size (bytes) before `PostToolUse` compacts MCP/WebFetch outputs.
const MIN_POST_BYTES: usize = 1024;

/// Higher floor for uncovered shell outputs so small everyday shell results stay untouched.
const MIN_POST_BASH_BYTES: usize = 4096;

/// Minimum savings required before replacing an uncovered shell output.
const MIN_POST_BASH_SAVED_BYTES: usize = 1024;
const MIN_POST_BASH_SAVED_PCT: usize = 30;

/// Handles a Claude Code `PostToolUse` JSON payload without touching `stats.tsv`.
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
    if is_protected_file_tool(tool_name) {
        return None;
    }
    let tool_response = val.get("tool_response")?;
    let cmd = val
        .get("tool_input")
        .and_then(|ti| ti.get("command"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let sid = extract_session_id(val);
    let cwd = val.get("cwd").and_then(Value::as_str).unwrap_or(".");

    // For Bash/PowerShell object responses, also redact leaked secrets on `stderr`
    // without ever compacting or dropping error lines.
    let redacted_stderr = tool_response
        .as_object()
        .and_then(|obj| obj.get("stderr").and_then(Value::as_str))
        .and_then(|err_text| match redact::redact_secrets(err_text) {
            std::borrow::Cow::Owned(redacted) => Some(redacted),
            std::borrow::Cow::Borrowed(_) => None,
        });

    let max_bytes = spill::default_max_output_bytes();
    let extracted = extract_claude_response(tool_name, tool_response);
    let updated_primary = extracted.as_ref().and_then(|(raw_text, _)| {
        compact_post_payload(tool_name, cmd, raw_text, sid, cwd, max_bytes, record_stats)
    });

    if updated_primary.is_none() && redacted_stderr.is_none() {
        return None;
    }

    let mut out_val = match (extracted, updated_primary) {
        (Some((_, target)), Some(updated)) => {
            build_claude_output_value(tool_response, target, updated)
        }
        _ => tool_response.clone(),
    };
    if let Some(clean_err) = redacted_stderr
        && let Some(map) = out_val.as_object_mut()
    {
        map.insert("stderr".to_string(), Value::String(clean_err));
    }
    Some(
        json!({
            "hookSpecificOutput": {
                "hookEventName": "PostToolUse",
                "updatedToolOutput": out_val,
            }
        })
        .to_string(),
    )
}

/// Handles a Claude Code `PostToolUseFailure` payload strictly for `Edit`/`MultiEdit`
/// target-mismatch failures (0 bytes on passing edits, `Read`, `Write`, or unrelated errors).
pub fn handle_claude_post_failure(val: &Value) -> Option<String> {
    if edit_rescue::is_rescue_disabled() {
        return None;
    }
    let tool_name = val.get("tool_name").and_then(Value::as_str)?;
    if !matches!(tool_name, "Edit" | "MultiEdit" | "edit" | "edit_file") {
        return None;
    }
    let raw_output = val
        .get("error")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            val.get("error_message")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
        })
        .or_else(|| {
            val.get("tool_response")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or("");
    if !edit_rescue::looks_like_edit_error(val, raw_output) {
        return None;
    }
    let args = val.get("tool_input")?;
    let path = edit_rescue::extract_edit_path(args, val.get("cwd").and_then(Value::as_str))?;
    let targets = edit_rescue::extract_edit_targets(args);
    let rescue =
        edit_rescue::build_edit_rescue(&path, &targets, edit_rescue::DEFAULT_RESCUE_BUDGET)?;
    Some(
        json!({
            "hookSpecificOutput": {
                "hookEventName": "PostToolUseFailure",
                "additionalContext": rescue.trim_start(),
            }
        })
        .to_string(),
    )
}

/// Handles a GitHub Copilot CLI `postToolUse` payload (`modifiedResult.textResultForLlm`).
pub fn handle_copilot_post(val: &Value, record_stats: bool) -> Option<String> {
    let tool_name = val
        .get("toolName")
        .or_else(|| val.get("tool_name"))
        .and_then(Value::as_str)?;
    let raw_text = val
        .get("toolResult")
        .and_then(|r| {
            r.get("textResultForLlm")
                .and_then(Value::as_str)
                .map(String::from)
                .or_else(|| extract_response_text(r))
        })
        .or_else(|| val.get("tool_response").and_then(extract_response_text))?;
    let cmd = extract_copilot_command(val);
    let sid = extract_session_id(val);
    let cwd = val.get("cwd").and_then(Value::as_str).unwrap_or(".");

    let updated = compact_post_payload(
        tool_name,
        &cmd,
        &raw_text,
        sid,
        cwd,
        spill::default_max_output_bytes(),
        record_stats,
    )?;
    let result_type = val
        .get("toolResult")
        .and_then(|r| r.get("resultType"))
        .and_then(Value::as_str)
        .unwrap_or("success");
    Some(
        json!({
            "modifiedResult": {
                "resultType": result_type,
                "textResultForLlm": updated,
            }
        })
        .to_string(),
    )
}

/// Handles a Cursor `postToolUse` payload strictly for MCP tools (`updated_mcp_tool_output`).
/// Cursor ignores output mutations on built-in shell/read tools, so non-MCP tools pass through.
pub fn handle_cursor_post(val: &Value, record_stats: bool) -> Option<String> {
    let tool_name = val
        .get("tool_name")
        .or_else(|| val.get("toolName"))
        .and_then(Value::as_str)?;
    if !tool_name.starts_with("mcp__") {
        return None;
    }
    let raw_text = val
        .get("tool_output")
        .or_else(|| val.get("tool_response"))
        .or_else(|| val.get("result"))
        .and_then(extract_response_text)?;
    let sid = extract_session_id(val);
    let cwd = val.get("cwd").and_then(Value::as_str).unwrap_or(".");

    let updated = compact_post_payload(
        tool_name,
        "",
        &raw_text,
        sid,
        cwd,
        spill::default_max_output_bytes(),
        record_stats,
    )?;
    Some(
        json!({
            "updated_mcp_tool_output": updated,
        })
        .to_string(),
    )
}

/// Handles an OpenClaw synchronous `tool_result_persist` plugin payload (`{"result": ...}`).
pub fn handle_openclaw_post(val: &Value, record_stats: bool) -> Option<String> {
    let tool_name = val
        .get("toolName")
        .or_else(|| val.get("tool_name"))
        .and_then(Value::as_str)?;
    let raw_text = val
        .get("result")
        .or_else(|| val.get("tool_response"))
        .and_then(extract_response_text)?;
    let cmd = val
        .get("params")
        .and_then(|p| p.get("command"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let sid = extract_session_id(val);
    let cwd = val.get("cwd").and_then(Value::as_str).unwrap_or(".");

    let updated = compact_post_payload(
        tool_name,
        cmd,
        &raw_text,
        sid,
        cwd,
        spill::default_max_output_bytes(),
        record_stats,
    )?;
    Some(json!({ "result": updated }).to_string())
}

/// Handles a Pi (`pi-coding-agent`) `tool_result` extension payload (`{"text": ...}`).
pub fn handle_pi_post(val: &Value, record_stats: bool) -> Option<String> {
    let tool_name = val
        .get("toolName")
        .or_else(|| val.get("tool_name"))
        .and_then(Value::as_str)?;
    let raw_text = val
        .get("text")
        .or_else(|| val.get("tool_response"))
        .and_then(extract_response_text)?;
    let cmd = val
        .get("input")
        .and_then(|i| i.get("command"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let sid = extract_session_id(val);
    let cwd = val.get("cwd").and_then(Value::as_str).unwrap_or(".");

    let updated = compact_post_payload(
        tool_name,
        cmd,
        &raw_text,
        sid,
        cwd,
        spill::default_max_output_bytes(),
        record_stats,
    )?;
    Some(json!({ "text": updated }).to_string())
}

/// Handles an Antigravity `PostToolUse` payload (`{"overwriteResult": ...}`).
///
/// Runs silently (zero `PreToolUse` rewrite notice) on uncovered large `run_command`
/// outputs, redacting secrets, deduplicating repeat outputs, and compacting noisy dumps
/// while preserving Antigravity's exit-code preamble.
pub fn handle_antigravity_post(val: &Value, record_stats: bool) -> Option<String> {
    if val
        .get("error")
        .and_then(Value::as_str)
        .is_some_and(|e| !e.is_empty())
    {
        return None;
    }
    let tc = val.get("toolCall")?;
    let tool_name = tc.get("name").and_then(Value::as_str)?;
    if is_protected_file_tool(tool_name) {
        return None;
    }
    let raw_text = val.get("result").and_then(extract_response_text)?;
    let cmd = tc
        .get("args")
        .and_then(|a| a.get("CommandLine").or_else(|| a.get("command")))
        .and_then(Value::as_str)
        .unwrap_or("");
    let sid = extract_session_id(val);
    let cwd = val.get("cwd").and_then(Value::as_str).unwrap_or(".");

    // If Antigravity already truncated the output into a local `output.txt` file, load that
    // full output (bounded <= 4 MB) so `tkr` can rescue broken middle-chopped JSON/diffs/logs
    // into clean, valid compacted output instead of leaving a truncated preview.
    let rescued_full = load_antigravity_truncated_output(&raw_text);
    let effective_raw = rescued_full.as_deref().unwrap_or(&raw_text);

    // Antigravity wraps `run_command` stdout with `"Command exited with code N.\n\nCommand output:\n"`.
    // Split and re-attach the preamble so format sniffers see the real output start (JSON/HTML/Diff).
    let (raw_preamble, _) = split_antigravity_cmd_preamble(&raw_text);
    let (eff_preamble, body) = split_antigravity_cmd_preamble(effective_raw);
    let preamble = if eff_preamble.is_empty() {
        raw_preamble
    } else {
        eff_preamble
    };
    let agy_max_bytes = spill::with_max_output_bytes(spill::AGY_MAX_OUTPUT_BYTES, || {
        spill::default_max_output_bytes()
    });
    let updated_body =
        compact_post_payload(tool_name, cmd, body, sid, cwd, agy_max_bytes, record_stats)?;
    let final_text = if preamble.is_empty() {
        updated_body
    } else {
        format!("{preamble}{updated_body}")
    };
    Some(json!({ "overwriteResult": final_text }).to_string())
}

/// Invalidates cached session shell dedup snapshots when Antigravity runs `edit_file`
/// or `write_file`, ensuring post-edit checks always emit fresh output.
///
/// On `edit_file` target-not-found **failures**, also returns an `overwriteResult`
/// containing verbatim ±15 lines around the closest match on disk (`edit_rescue`).
/// Passing edits and `write_file` always return `None` (0 extra bytes).
pub fn handle_antigravity_invalidate(val: &Value) -> Option<String> {
    if let Some(sid) = extract_session_id(val) {
        let _ = dedup::invalidate_session(sid);
    }
    if edit_rescue::is_rescue_disabled() {
        return None;
    }
    let tc = val.get("toolCall")?;
    let tool_name = tc.get("name").and_then(Value::as_str)?;
    if !matches!(tool_name, "edit_file" | "Edit" | "MultiEdit") {
        return None;
    }
    let raw_output = val
        .get("result")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            val.get("error")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
        })?;
    if !edit_rescue::looks_like_edit_error(val, raw_output) {
        return None;
    }
    let args = tc.get("args")?;
    let path = edit_rescue::extract_edit_path(args, val.get("cwd").and_then(Value::as_str))?;
    let targets = edit_rescue::extract_edit_targets(args);
    let rescue =
        edit_rescue::build_edit_rescue(&path, &targets, edit_rescue::DEFAULT_RESCUE_BUDGET)?;
    Some(json!({ "overwriteResult": format!("{raw_output}{rescue}") }).to_string())
}

fn load_antigravity_truncated_output(raw: &str) -> Option<String> {
    const PREFIX: &str = "The tool's output was truncated due to being too long. You can find the full output in a file at file://";
    // Antigravity may prepend timestamps and `"A pre-tool hook changed the arguments..."` before
    // the truncation banner, so search only the preamble before `"Command output:\n"` (never
    // command stdout) within the first 512 bytes.
    let header = raw.split_once("Command output:\n").map_or_else(
        || &raw[..crate::spill::floor_char_boundary(raw, raw.len().min(512))],
        |(head, _)| head,
    );
    let pos = header.find(PREFIX)?;
    if pos > 512 {
        return None;
    }
    let rest = &header[pos + PREFIX.len()..];
    let raw_uri = rest
        .split(['\n', '\r'])
        .next()?
        .split(". ")
        .next()?
        .trim()
        .trim_end_matches('.');
    let decoded = percent_decode_uri_path(raw_uri);
    let mut path_str = decoded.as_str();
    // Handle Windows `file:///C:/...` URIs (strip the leading `/` before the drive letter).
    let bytes = path_str.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        path_str = &path_str[1..];
    }
    // Reject path traversal (`..`) and symlinks; only trust Antigravity's own generated step files.
    let normalized = path_str.replace('\\', "/");
    if normalized.contains("/../")
        || normalized.starts_with("../")
        || !normalized.contains("/.system_generated/steps/")
        || !normalized.ends_with("/output.txt")
    {
        return None;
    }
    let meta = std::fs::symlink_metadata(path_str).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > 4 * 1024 * 1024 {
        return None;
    }
    std::fs::read_to_string(path_str).ok()
}

fn percent_decode_uri_path(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn split_antigravity_cmd_preamble(raw: &str) -> (&str, &str) {
    const MARKER: &str = "Command output:\n";
    if let Some(pos) = raw.find(MARKER)
        && pos <= 512
    {
        let split = pos + MARKER.len();
        return (&raw[..split], &raw[split..]);
    }
    ("", raw)
}

fn extract_session_id(val: &Value) -> Option<&str> {
    val.get("session_id")
        .or_else(|| val.get("sessionId"))
        .or_else(|| val.get("conversationId"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

fn extract_copilot_command(val: &Value) -> String {
    match val.get("toolArgs") {
        Some(Value::String(s)) => serde_json::from_str::<Value>(s)
            .ok()
            .and_then(|v| v.get("command").and_then(Value::as_str).map(String::from))
            .unwrap_or_default(),
        Some(Value::Object(map)) => map
            .get("command")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        _ => val
            .get("tool_input")
            .and_then(|ti| ti.get("command"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
    }
}

/// Shared, harness-agnostic post-tool compaction & redaction engine.
fn compact_post_payload(
    tool_name: &str,
    cmd: &str,
    raw_text: &str,
    session_id: Option<&str>,
    cwd: &str,
    max_bytes: usize,
    record_stats: bool,
) -> Option<String> {
    // Hard safety invariant: never mutate file read/edit/write tools.
    if is_protected_file_tool(tool_name) {
        return None;
    }

    let is_shell = matches!(
        tool_name,
        "Bash"
            | "bash"
            | "PowerShell"
            | "powershell"
            | "exec"
            | "shell"
            | "run_shell_command"
            | "run_command"
    );
    if is_shell {
        return handle_post_bash(cmd, raw_text, session_id, cwd, max_bytes, record_stats);
    }

    let pipeline = select_post_pipeline_for_text(tool_name, raw_text)?;
    let (pre_text, did_redact) = redact_post_text(pipeline, raw_text);

    if raw_text.len() < MIN_POST_BYTES {
        return did_redact.then_some(pre_text);
    }

    let safe_tool = if tool_name.starts_with("mcp__") {
        "post_mcp"
    } else {
        "post_webfetch"
    };
    let out = spill::with_max_output_bytes(max_bytes, || {
        transformer::apply_pipeline_with_pointer(
            pipeline,
            safe_tool,
            &[],
            pre_text.as_bytes().to_vec(),
        )
    });
    let mut final_text = String::from_utf8(out.bytes).ok()?;
    if !matches!(pipeline, Pipeline::Json(_))
        && let Some(ptr) = out.stderr_pointer
    {
        if !final_text.ends_with('\n') {
            final_text.push('\n');
        }
        final_text.push_str(&ptr);
    }

    if final_text.len() >= raw_text.len() {
        return did_redact.then_some(pre_text);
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
    Some(final_text)
}

/// Compacts large (`>= 4 KB`) outputs from uncovered shell commands (`python3`, scripts,
/// pipes, loops) that `PreToolUse` intentionally left untouched, and redacts high-confidence
/// leaked secrets regardless of size.
fn redact_post_text(pipeline: Pipeline, raw_text: &str) -> (String, bool) {
    match redact::redact_secrets(raw_text) {
        std::borrow::Cow::Borrowed(_) => (raw_text.to_string(), false),
        std::borrow::Cow::Owned(redacted) => {
            if matches!(pipeline, Pipeline::Json(_))
                && serde_json::from_str::<Value>(&redacted).is_err()
            {
                return (raw_text.to_string(), false);
            }
            (redacted, true)
        }
    }
}

fn handle_post_bash(
    cmd: &str,
    raw_text: &str,
    session_id: Option<&str>,
    cwd: &str,
    max_bytes: usize,
    record_stats: bool,
) -> Option<String> {
    let redacted = redact::redact_secrets(raw_text);
    let did_redact = matches!(redacted, std::borrow::Cow::Owned(_));
    let working: &str = redacted.as_ref();

    if raw_text.len() < MIN_POST_BASH_BYTES {
        return did_redact.then(|| redacted.into_owned());
    }
    // Tier-B confidence guard: under the host budget (`9_216` on Antigravity, `16_384`
    // default), never disturb commands that carry explicit user/agent output filters
    // (`|`, `--jq`, `--format`, `--template`, `jsonpath`) or multi-line compound scripts
    // (`\n`), where heuristic compaction can drop one subcommand's snippet and force an extra turn.
    if raw_text.len() < max_bytes && is_filtered_or_compound_cmd(cmd) {
        return did_redact.then(|| redacted.into_owned());
    }
    // Never double-compact commands already wrapped by `tkr` or containing a `tkr` pointer.
    if already_tkr_wrapped(cmd, raw_text) {
        return did_redact.then(|| redacted.into_owned());
    }

    // Session-scoped repeat-run dedup for repeated uncovered non-JSON text scripts.
    let trimmed_working = working.trim_start();
    let looks_json = trimmed_working.starts_with('{') || trimmed_working.starts_with('[');
    if !looks_json
        && let Some(sid) = session_id
        && !cmd.is_empty()
        && let Some(cfg) = DedupConfig::for_session(format!("post-{sid}"))
    {
        let cmd_args = [cmd.to_string()];
        let outcome = dedup::apply_dedup(
            &cfg,
            &DedupInput {
                cwd,
                tool: "post_bash",
                args: &cmd_args,
                exit_code: 0,
                raw_bytes: working.len(),
                compacted_stdout: working.as_bytes(),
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
                return Some(message);
            }
            _ => {}
        }
    }

    let Some(pipeline) = sniff_post_bash_pipeline(working) else {
        return did_redact.then(|| redacted.into_owned());
    };
    let out = spill::with_max_output_bytes(max_bytes, || {
        transformer::apply_pipeline_with_pointer(
            pipeline,
            "post_bash",
            &[],
            working.as_bytes().to_vec(),
        )
    });
    let mut final_text = String::from_utf8(out.bytes).ok()?;
    if !matches!(pipeline, Pipeline::Json(_))
        && let Some(ptr) = out.stderr_pointer
    {
        if !final_text.ends_with('\n') {
            final_text.push('\n');
        }
        final_text.push_str(&ptr);
    }

    let saved = raw_text.len().saturating_sub(final_text.len());
    let pct = (saved * 100).checked_div(raw_text.len()).unwrap_or(0);
    // Confidence-tiered minimum-ROI gate: for heuristic Logs compaction under the host
    // budget, require strong noise reduction (>= 50% and >= 4 KB saved) so heterogeneous
    // outputs stay verbatim unless compaction genuinely pays off.
    let min_saved = if matches!(pipeline, Pipeline::Logs) && raw_text.len() < max_bytes {
        4_096
    } else {
        MIN_POST_BASH_SAVED_BYTES
    };
    let min_pct = if matches!(pipeline, Pipeline::Logs) && raw_text.len() < max_bytes {
        50
    } else {
        MIN_POST_BASH_SAVED_PCT
    };
    if saved < min_saved || pct < min_pct {
        return did_redact.then(|| redacted.into_owned());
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
    Some(final_text)
}

/// Tracks which field or slot was extracted from Claude Code's `tool_response` so
/// `updatedToolOutput` preserves the tool's original output shape.
enum ClaudeResponseTarget {
    PlainString,
    ObjectField(&'static str),
    ContentBlockText(usize),
    RawJson,
}

fn extract_claude_response(
    tool_name: &str,
    resp: &Value,
) -> Option<(String, ClaudeResponseTarget)> {
    if let Some(s) = resp.as_str() {
        return Some((s.to_string(), ClaudeResponseTarget::PlainString));
    }
    if let Some(obj) = resp.as_object() {
        let is_shell = matches!(
            tool_name,
            "Bash"
                | "bash"
                | "PowerShell"
                | "powershell"
                | "exec"
                | "shell"
                | "run_shell_command"
                | "run_command"
        );
        let fields: &[&'static str] = if is_shell {
            &["stdout"]
        } else {
            &["stdout", "content", "body", "result"]
        };
        for &field in fields {
            if let Some(s) = obj.get(field).and_then(Value::as_str) {
                return Some((s.to_string(), ClaudeResponseTarget::ObjectField(field)));
            }
        }
        // Do not stringify shell metadata objects when no string `stdout` is present.
        if is_shell {
            return None;
        }
        return serde_json::to_string(resp)
            .ok()
            .map(|s| (s, ClaudeResponseTarget::RawJson));
    }
    if let Some(arr) = resp.as_array() {
        if let Some((idx, text)) = arr.iter().enumerate().find_map(|(i, item)| {
            let is_text = item.get("type").and_then(Value::as_str) == Some("text");
            let text = item.get("text").and_then(Value::as_str)?;
            is_text.then_some((i, text))
        }) {
            return Some((
                text.to_string(),
                ClaudeResponseTarget::ContentBlockText(idx),
            ));
        }
        return serde_json::to_string(resp)
            .ok()
            .map(|s| (s, ClaudeResponseTarget::RawJson));
    }
    None
}

fn build_claude_output_value(
    original: &Value,
    target: ClaudeResponseTarget,
    updated: String,
) -> Value {
    match target {
        ClaudeResponseTarget::PlainString => Value::String(updated),
        ClaudeResponseTarget::ObjectField(field) => {
            let mut cloned = original.clone();
            if let Some(map) = cloned.as_object_mut() {
                map.insert(field.to_string(), Value::String(updated));
            }
            cloned
        }
        ClaudeResponseTarget::ContentBlockText(idx) => {
            let mut cloned = original.clone();
            if let Some(item) = cloned.as_array_mut().and_then(|arr| arr.get_mut(idx))
                && let Some(map) = item.as_object_mut()
            {
                map.insert("text".to_string(), Value::String(updated));
            }
            cloned
        }
        ClaudeResponseTarget::RawJson => {
            serde_json::from_str::<Value>(&updated).unwrap_or(Value::String(updated))
        }
    }
}

fn is_protected_file_tool(tool_name: &str) -> bool {
    matches!(
        tool_name,
        "Read"
            | "read"
            | "read_file"
            | "Edit"
            | "edit"
            | "edit_file"
            | "Write"
            | "write"
            | "write_file"
            | "MultiEdit"
            | "NotebookEdit"
            | "apply_patch"
    )
}

fn is_filtered_or_compound_cmd(cmd: &str) -> bool {
    has_single_pipe(cmd)
        || cmd.contains('\n')
        || cmd.contains("--jq")
        || cmd.contains("--format")
        || cmd.contains("--template")
        || cmd.contains("jsonpath")
}

/// Returns true for an actual shell pipe `|` while ignoring logical-OR `||` (`cmd || true`).
fn has_single_pipe(cmd: &str) -> bool {
    let bytes = cmd.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'|' {
            if bytes.get(i + 1) == Some(&b'|') {
                i += 2;
                continue;
            }
            return true;
        }
        i += 1;
    }
    false
}

fn already_tkr_wrapped(cmd: &str, raw_text: &str) -> bool {
    if raw_text.contains("[tkr: ") {
        return true;
    }
    let trimmed = cmd.trim();
    for seg in trimmed.split([';', '\n']) {
        for part in seg.split("&&") {
            for tok in part.split_whitespace() {
                if tok.contains('=') && !tok.starts_with('-') {
                    continue;
                }
                let base = tok.rsplit(['/', '\\']).next().unwrap_or(tok);
                if base == "tkr" || base == "tkr.exe" {
                    return true;
                }
                break;
            }
        }
    }
    false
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
    let text = extract_response_text(val.get("tool_response")?)?;
    select_post_pipeline_for_text(tool_name, &text)
}

fn select_post_pipeline_for_text(tool_name: &str, text: &str) -> Option<Pipeline> {
    if is_protected_file_tool(tool_name)
        || matches!(
            tool_name,
            "Bash"
                | "bash"
                | "PowerShell"
                | "powershell"
                | "exec"
                | "shell"
                | "run_shell_command"
                | "run_command"
        )
    {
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
