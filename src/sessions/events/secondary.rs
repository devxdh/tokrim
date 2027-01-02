//! Secondary harness event timeline loaders: Cursor CLI, Cline CLI, and transcript fallback.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

use super::super::providers::{SessionMeta, extract_content_value_text, load_session_transcript};
use super::super::sqlite::query_sqlite_json;
use super::{
    EventKind, SessionTimeline, TimelineEvent, ToolCategory, ToolEvent, apply_tool_output_text,
    classify_tool, extract_tool_command_and_target, first_meaningful_line, is_raw_recall_call,
};

// ============================================================================
// Cursor CLI (`store.db`)
// ============================================================================

pub(super) fn load_cursor_timeline(db_path: &Path, tl: &mut SessionTimeline) {
    let Some(rows) = query_sqlite_json(
        db_path,
        "SELECT rowid, CASE WHEN typeof(data)='text' THEN data WHEN typeof(data)='blob' AND substr(data,1,1)=X'7B' THEN CAST(data AS TEXT) ELSE NULL END AS data FROM blobs ORDER BY rowid ASC",
    ) else {
        return;
    };
    let mut call_map: HashMap<String, usize> = HashMap::new();
    let mut step = 0usize;
    for row in rows {
        let Some(text) = row.get("data").and_then(Value::as_str) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<Value>(text.trim()) else {
            continue;
        };
        let role = val.get("role").and_then(Value::as_str).unwrap_or("");
        match role {
            "user" | "assistant" => {
                if let Some(content) = val.get("content") {
                    if let Some(t) = extract_content_value_text(Some(content)) {
                        let kind = if role == "user" {
                            EventKind::UserPrompt(t)
                        } else {
                            EventKind::AssistantText(t)
                        };
                        tl.events.push(TimelineEvent {
                            step,
                            timestamp_s: 0,
                            model: None,
                            input_tokens: 0,
                            cache_read_tokens: 0,
                            output_tokens: 0,
                            kind,
                        });
                        step += 1;
                    }
                    if let Some(arr) = content.as_array() {
                        for item in arr {
                            if item.get("type").and_then(Value::as_str) == Some("tool-call") {
                                let name = item
                                    .get("toolName")
                                    .and_then(Value::as_str)
                                    .unwrap_or("tool");
                                let (cmd, target) =
                                    extract_tool_command_and_target(name, item.get("args"));
                                let is_recall =
                                    is_raw_recall_call(cmd.as_deref(), target.as_deref());
                                let ev_idx = tl.events.len();
                                tl.events.push(TimelineEvent {
                                    step,
                                    timestamp_s: 0,
                                    model: None,
                                    input_tokens: 0,
                                    cache_read_tokens: 0,
                                    output_tokens: 0,
                                    kind: EventKind::Tool(ToolEvent {
                                        tool: name.to_string(),
                                        category: classify_tool(name, cmd.as_deref()),
                                        command: cmd,
                                        target,
                                        is_raw_recall: is_recall,
                                        ..ToolEvent::default()
                                    }),
                                });
                                if let Some(cid) = item.get("toolCallId").and_then(Value::as_str) {
                                    call_map.insert(cid.to_string(), ev_idx);
                                }
                                step += 1;
                            }
                        }
                    }
                }
            }
            "tool" => {
                if let Some(arr) = val.get("content").and_then(Value::as_array) {
                    for item in arr {
                        let cid = item.get("toolCallId").and_then(Value::as_str).unwrap_or("");
                        let is_err = item.get("isError").and_then(Value::as_bool) == Some(true);
                        let out =
                            extract_content_value_text(item.get("result")).unwrap_or_default();
                        if let Some(&idx) = call_map.get(cid)
                            && let EventKind::Tool(t) = &mut tl.events[idx].kind
                        {
                            apply_tool_output_text(t, &out, is_err, None);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

// ============================================================================
// Cline CLI
// ============================================================================

pub(super) fn load_cline_timeline(source_path: &Path, tl: &mut SessionTimeline) {
    if matches!(
        source_path.extension().and_then(|e| e.to_str()),
        Some("db" | "sqlite" | "sqlite3")
    ) {
        return;
    }
    if source_path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
        load_fallback_timeline(&tl.meta.clone(), tl);
        return;
    }
    let Ok(raw) = std::fs::read_to_string(source_path) else {
        return;
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return;
    };
    let Some(msgs) = val.get("messages").and_then(Value::as_array) else {
        return;
    };
    let mut call_map: HashMap<String, usize> = HashMap::new();
    let mut step = 0usize;
    for m in msgs {
        let role = m.get("role").and_then(Value::as_str).unwrap_or("");
        let Some(blocks) = m.get("content").and_then(Value::as_array) else {
            continue;
        };
        for b in blocks {
            match b.get("type").and_then(Value::as_str) {
                Some("text") => {
                    if let Some(t) = b.get("text").and_then(Value::as_str)
                        && !t.trim().is_empty()
                    {
                        let kind = if role == "user" {
                            EventKind::UserPrompt(t.trim().to_string())
                        } else {
                            EventKind::AssistantText(t.trim().to_string())
                        };
                        tl.events.push(TimelineEvent {
                            step,
                            timestamp_s: 0,
                            model: None,
                            input_tokens: 0,
                            cache_read_tokens: 0,
                            output_tokens: 0,
                            kind,
                        });
                        step += 1;
                    }
                }
                Some("tool_use") => {
                    let name = b.get("name").and_then(Value::as_str).unwrap_or("tool");
                    let inp = b.get("input");
                    let cmd = if name == "run_commands" {
                        inp.and_then(|i| i.get("commands"))
                            .and_then(Value::as_array)
                            .and_then(|arr| arr.first())
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    } else {
                        None
                    };
                    let target = if name == "read_files" {
                        inp.and_then(|i| i.get("files"))
                            .and_then(Value::as_array)
                            .and_then(|arr| arr.first())
                            .and_then(|f| f.get("path"))
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    } else {
                        inp.and_then(|i| i.get("path").or_else(|| i.get("file_path")))
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    };
                    let is_recall = is_raw_recall_call(cmd.as_deref(), target.as_deref());
                    let ev_idx = tl.events.len();
                    tl.events.push(TimelineEvent {
                        step,
                        timestamp_s: 0,
                        model: None,
                        input_tokens: 0,
                        cache_read_tokens: 0,
                        output_tokens: 0,
                        kind: EventKind::Tool(ToolEvent {
                            tool: name.to_string(),
                            category: classify_tool(name, cmd.as_deref()),
                            command: cmd,
                            target,
                            is_raw_recall: is_recall,
                            ..ToolEvent::default()
                        }),
                    });
                    if let Some(id) = b.get("id").and_then(Value::as_str) {
                        call_map.insert(id.to_string(), ev_idx);
                    }
                    step += 1;
                }
                Some("tool_result") => {
                    let id = b.get("tool_use_id").and_then(Value::as_str).unwrap_or("");
                    let mut is_err = b.get("is_error").and_then(Value::as_bool) == Some(true);
                    let mut out = extract_content_value_text(b.get("content")).unwrap_or_default();
                    let mut err_field: Option<String> = None;
                    if let Some(arr) = b.get("content").and_then(Value::as_array) {
                        for item in arr {
                            if item.get("success").and_then(Value::as_bool) == Some(false) {
                                is_err = true;
                                if let Some(e) = extract_content_value_text(item.get("result")) {
                                    err_field = Some(e);
                                }
                            }
                            if out.is_empty()
                                && let Some(r) = extract_content_value_text(item.get("result"))
                            {
                                out = r;
                            }
                        }
                    }
                    if let Some(&idx) = call_map.get(id)
                        && let EventKind::Tool(t) = &mut tl.events[idx].kind
                    {
                        apply_tool_output_text(t, &out, is_err, err_field.as_deref());
                    }
                }
                _ => {}
            }
        }
    }
}

// ============================================================================
// Fallback for `copilot`, `gemini`, `pi`, `openclaw`
// ============================================================================

pub(super) fn load_fallback_timeline(meta: &SessionMeta, tl: &mut SessionTimeline) {
    let tr = load_session_transcript(meta);
    tl.git_branch = tr.git_branch;
    let mut step = 0usize;
    for turn in tr.turns {
        let kind = if turn.role == "user" {
            EventKind::UserPrompt(turn.text)
        } else {
            EventKind::AssistantText(turn.text)
        };
        tl.events.push(TimelineEvent {
            step,
            timestamp_s: 0,
            model: None,
            input_tokens: 0,
            cache_read_tokens: 0,
            output_tokens: 0,
            kind,
        });
        step += 1;
    }
    for cmd in tr.recent_commands {
        let is_recall = is_raw_recall_call(Some(&cmd), None);
        tl.events.push(TimelineEvent {
            step,
            timestamp_s: 0,
            model: None,
            input_tokens: 0,
            cache_read_tokens: 0,
            output_tokens: 0,
            kind: EventKind::Tool(ToolEvent {
                tool: "shell".to_string(),
                category: ToolCategory::Shell,
                command: Some(cmd),
                is_raw_recall: is_recall,
                ..ToolEvent::default()
            }),
        });
        step += 1;
    }
    for fp in tr.files_read {
        let is_recall = is_raw_recall_call(None, Some(&fp));
        tl.events.push(TimelineEvent {
            step,
            timestamp_s: 0,
            model: None,
            input_tokens: 0,
            cache_read_tokens: 0,
            output_tokens: 0,
            kind: EventKind::Tool(ToolEvent {
                tool: "read".to_string(),
                category: ToolCategory::FileRead,
                target: Some(fp),
                is_raw_recall: is_recall,
                ..ToolEvent::default()
            }),
        });
        step += 1;
    }
    for fp in tr.files_modified {
        tl.events.push(TimelineEvent {
            step,
            timestamp_s: 0,
            model: None,
            input_tokens: 0,
            cache_read_tokens: 0,
            output_tokens: 0,
            kind: EventKind::Tool(ToolEvent {
                tool: "edit".to_string(),
                category: ToolCategory::FileEdit,
                target: Some(fp),
                ..ToolEvent::default()
            }),
        });
        step += 1;
    }
    for err in tr.recent_errors {
        tl.events.push(TimelineEvent {
            step,
            timestamp_s: 0,
            model: None,
            input_tokens: 0,
            cache_read_tokens: 0,
            output_tokens: 0,
            kind: EventKind::Tool(ToolEvent {
                tool: "error".to_string(),
                category: ToolCategory::Other,
                is_error: true,
                error_excerpt: Some(first_meaningful_line(&err)),
                output_bytes: err.len(),
                ..ToolEvent::default()
            }),
        });
        step += 1;
    }
}
