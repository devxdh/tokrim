//! Primary harness event timeline loaders: Antigravity (`agy`), Claude Code, Codex CLI, and OpenCode.

use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use serde_json::Value;

use super::super::providers::{
    extract_content_value_text, extract_user_request_tag, parse_timestamp_to_unix,
};
use super::super::sqlite::{query_sqlite_json, sql_quote};
use super::secondary::load_fallback_timeline;
use super::{
    EventKind, SessionTimeline, TimelineEvent, ToolEvent, apply_tool_output_text, classify_tool,
    extract_tool_command_and_target, is_raw_recall_call,
};

// ============================================================================
// Antigravity (`agy`)
// ============================================================================

pub(super) fn load_agy_timeline(path: &Path, tl: &mut SessionTimeline) {
    let Ok(file) = File::open(path) else {
        return;
    };
    let mut pending: VecDeque<usize> = VecDeque::new();
    let mut next_step = 0usize;

    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let Ok(val) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let step = val
            .get("step_index")
            .and_then(Value::as_u64)
            .map(|n| n as usize)
            .unwrap_or(next_step);
        next_step = step + 1;
        let ts = val
            .get("created_at")
            .and_then(Value::as_str)
            .and_then(parse_timestamp_to_unix)
            .unwrap_or(0);
        let model = val
            .get("model")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        match val.get("type").and_then(Value::as_str) {
            Some("USER_INPUT") => {
                pending.clear();
                if let Some(c) = val.get("content").and_then(Value::as_str) {
                    let clean = extract_user_request_tag(c).trim();
                    if !clean.is_empty() {
                        tl.events.push(TimelineEvent {
                            step,
                            timestamp_s: ts,
                            model: None,
                            input_tokens: 0,
                            cache_read_tokens: 0,
                            output_tokens: 0,
                            kind: EventKind::UserPrompt(clean.to_string()),
                        });
                    }
                }
            }
            Some("PLANNER_RESPONSE") => {
                let in_tok = val.get("input_tokens").and_then(Value::as_u64).unwrap_or(0);
                let cache_tok = val
                    .get("cache_read_tokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let out_tok = val
                    .get("output_tokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);

                if let Some(c) = val.get("content").and_then(Value::as_str) {
                    let clean = c.trim();
                    if !clean.is_empty() {
                        tl.events.push(TimelineEvent {
                            step,
                            timestamp_s: ts,
                            model: model.clone(),
                            input_tokens: in_tok,
                            cache_read_tokens: cache_tok,
                            output_tokens: out_tok,
                            kind: EventKind::AssistantText(clean.to_string()),
                        });
                    }
                }

                let mut attached_tokens = val
                    .get("content")
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.trim().is_empty());

                if let Some(calls) = val.get("tool_calls").and_then(Value::as_array) {
                    for tc in calls {
                        let name = tc.get("name").and_then(Value::as_str).unwrap_or("tool");
                        let args = tc.get("args");
                        let (cmd, target) = extract_tool_command_and_target(name, args);
                        let is_recall = is_raw_recall_call(cmd.as_deref(), target.as_deref());
                        let ev_idx = tl.events.len();
                        tl.events.push(TimelineEvent {
                            step,
                            timestamp_s: ts,
                            model: model.clone(),
                            input_tokens: if attached_tokens { 0 } else { in_tok },
                            cache_read_tokens: if attached_tokens { 0 } else { cache_tok },
                            output_tokens: if attached_tokens { 0 } else { out_tok },
                            kind: EventKind::Tool(ToolEvent {
                                tool: name.to_string(),
                                category: classify_tool(name, cmd.as_deref()),
                                command: cmd,
                                target,
                                is_raw_recall: is_recall,
                                ..ToolEvent::default()
                            }),
                        });
                        attached_tokens = true;
                        pending.push_back(ev_idx);
                    }
                } else if !attached_tokens && (in_tok > 0 || out_tok > 0 || cache_tok > 0) {
                    tl.events.push(TimelineEvent {
                        step,
                        timestamp_s: ts,
                        model,
                        input_tokens: in_tok,
                        cache_read_tokens: cache_tok,
                        output_tokens: out_tok,
                        kind: EventKind::AssistantText(String::new()),
                    });
                }
            }
            Some("GENERIC") => {
                let status_err = val.get("status").and_then(Value::as_str) == Some("ERROR");
                let err_field = val
                    .get("error")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty());
                let content = val.get("content").and_then(Value::as_str).unwrap_or("");
                let Some(idx) = pending.pop_front() else {
                    continue;
                };
                if let EventKind::Tool(t) = &mut tl.events[idx].kind {
                    apply_tool_output_text(t, content, status_err, err_field);
                    if t.duration_ms.is_none() {
                        t.duration_ms = parse_agy_duration_ms(content);
                    }
                }
            }
            _ => {}
        }
    }
}

fn parse_agy_duration_ms(content: &str) -> Option<u64> {
    let mut created: Option<i64> = None;
    let mut completed: Option<i64> = None;
    for line in content.lines().take(4) {
        if let Some(rest) = line.strip_prefix("Created At:") {
            created = parse_timestamp_to_unix(rest.trim());
        } else if let Some(rest) = line.strip_prefix("Completed At:") {
            completed = parse_timestamp_to_unix(rest.trim());
        }
    }
    let (s, e) = (created?, completed?);
    (e >= s).then_some(((e - s) as u64).saturating_mul(1_000))
}

// ============================================================================
// Claude Code
// ============================================================================

pub(super) fn load_claude_timeline(path: &Path, tl: &mut SessionTimeline) {
    let Ok(file) = File::open(path) else {
        return;
    };
    let mut call_map: HashMap<String, usize> = HashMap::new();
    let mut step = 0usize;

    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let Ok(val) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if tl.git_branch.is_none()
            && let Some(b) = val.get("gitBranch").and_then(Value::as_str)
            && !b.is_empty()
        {
            tl.git_branch = Some(b.to_string());
        }
        let ts = val
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(parse_timestamp_to_unix)
            .unwrap_or(0);
        let msg = val.get("message");
        match val.get("type").and_then(Value::as_str) {
            Some("user") => {
                if let Some(content) = msg.and_then(|m| m.get("content")) {
                    if let Some(s) = content.as_str() {
                        let t = s.trim();
                        if !t.is_empty() {
                            tl.events.push(TimelineEvent {
                                step,
                                timestamp_s: ts,
                                model: None,
                                input_tokens: 0,
                                cache_read_tokens: 0,
                                output_tokens: 0,
                                kind: EventKind::UserPrompt(t.to_string()),
                            });
                            step += 1;
                        }
                    } else if let Some(arr) = content.as_array() {
                        let mut text_parts = Vec::new();
                        for b in arr {
                            match b.get("type").and_then(Value::as_str) {
                                Some("tool_result") => {
                                    let id =
                                        b.get("tool_use_id").and_then(Value::as_str).unwrap_or("");
                                    let is_err =
                                        b.get("is_error").and_then(Value::as_bool) == Some(true);
                                    let out = extract_content_value_text(b.get("content"))
                                        .unwrap_or_default();
                                    if let Some(&idx) = call_map.get(id)
                                        && let EventKind::Tool(t) = &mut tl.events[idx].kind
                                    {
                                        apply_tool_output_text(t, &out, is_err, None);
                                    }
                                }
                                Some("text") => {
                                    if let Some(t) = b.get("text").and_then(Value::as_str)
                                        && !t.trim().is_empty()
                                    {
                                        text_parts.push(t.trim().to_string());
                                    }
                                }
                                _ => {}
                            }
                        }
                        if !text_parts.is_empty() {
                            tl.events.push(TimelineEvent {
                                step,
                                timestamp_s: ts,
                                model: None,
                                input_tokens: 0,
                                cache_read_tokens: 0,
                                output_tokens: 0,
                                kind: EventKind::UserPrompt(text_parts.join("\n")),
                            });
                            step += 1;
                        }
                    }
                }
            }
            Some("assistant") => {
                let model = msg
                    .and_then(|m| m.get("model"))
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let usage = msg.and_then(|m| m.get("usage"));
                let in_tok = usage
                    .and_then(|u| u.get("input_tokens"))
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let cache_tok = usage
                    .and_then(|u| u.get("cache_read_input_tokens"))
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let out_tok = usage
                    .and_then(|u| u.get("output_tokens"))
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let mut attached = false;
                if let Some(arr) = msg.and_then(|m| m.get("content")).and_then(Value::as_array) {
                    for b in arr {
                        match b.get("type").and_then(Value::as_str) {
                            Some("text") => {
                                if let Some(t) = b.get("text").and_then(Value::as_str)
                                    && !t.trim().is_empty()
                                {
                                    tl.events.push(TimelineEvent {
                                        step,
                                        timestamp_s: ts,
                                        model: model.clone(),
                                        input_tokens: if attached { 0 } else { in_tok },
                                        cache_read_tokens: if attached { 0 } else { cache_tok },
                                        output_tokens: if attached { 0 } else { out_tok },
                                        kind: EventKind::AssistantText(t.trim().to_string()),
                                    });
                                    attached = true;
                                    step += 1;
                                }
                            }
                            Some("tool_use") => {
                                let name = b.get("name").and_then(Value::as_str).unwrap_or("tool");
                                let args = b.get("input");
                                let (cmd, target) = extract_tool_command_and_target(name, args);
                                let is_recall =
                                    is_raw_recall_call(cmd.as_deref(), target.as_deref());
                                let ev_idx = tl.events.len();
                                tl.events.push(TimelineEvent {
                                    step,
                                    timestamp_s: ts,
                                    model: model.clone(),
                                    input_tokens: if attached { 0 } else { in_tok },
                                    cache_read_tokens: if attached { 0 } else { cache_tok },
                                    output_tokens: if attached { 0 } else { out_tok },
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
                                attached = true;
                                step += 1;
                            }
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

// ============================================================================
// OpenAI Codex CLI
// ============================================================================

pub(super) fn load_codex_timeline(path: &Path, tl: &mut SessionTimeline) {
    let Ok(file) = File::open(path) else {
        return;
    };
    let mut call_map: HashMap<String, usize> = HashMap::new();
    let mut step = 0usize;

    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let Ok(val) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let ts = val
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(parse_timestamp_to_unix)
            .unwrap_or(0);
        let payload = val.get("payload").unwrap_or(&val);
        let ptype = payload.get("type").and_then(Value::as_str).unwrap_or("");
        match ptype {
            "function_call" => {
                let name = payload
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("shell");
                let parsed_args = payload
                    .get("arguments")
                    .and_then(Value::as_str)
                    .and_then(|s| serde_json::from_str::<Value>(s).ok());
                let (cmd, target) = extract_tool_command_and_target(name, parsed_args.as_ref());
                let is_recall = is_raw_recall_call(cmd.as_deref(), target.as_deref());
                let ev_idx = tl.events.len();
                tl.events.push(TimelineEvent {
                    step,
                    timestamp_s: ts,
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
                if let Some(cid) = payload.get("call_id").and_then(Value::as_str) {
                    call_map.insert(cid.to_string(), ev_idx);
                }
                step += 1;
            }
            "function_call_output" => {
                let cid = payload.get("call_id").and_then(Value::as_str).unwrap_or("");
                let out = extract_content_value_text(payload.get("output"))
                    .or_else(|| {
                        payload
                            .get("output")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    })
                    .unwrap_or_default();
                if let Some(&idx) = call_map.get(cid)
                    && let EventKind::Tool(t) = &mut tl.events[idx].kind
                {
                    apply_tool_output_text(t, &out, false, None);
                }
            }
            _ => {
                if let Some(role) = val
                    .get("role")
                    .or_else(|| payload.get("role"))
                    .and_then(Value::as_str)
                    && let Some(text) = extract_content_value_text(
                        val.get("content").or_else(|| payload.get("content")),
                    )
                {
                    let kind = match role {
                        "user" => EventKind::UserPrompt(text),
                        "assistant" => EventKind::AssistantText(text),
                        _ => continue,
                    };
                    tl.events.push(TimelineEvent {
                        step,
                        timestamp_s: ts,
                        model: None,
                        input_tokens: 0,
                        cache_read_tokens: 0,
                        output_tokens: 0,
                        kind,
                    });
                    step += 1;
                }
            }
        }
    }
}

// ============================================================================
// OpenCode (`opencode.db`)
// ============================================================================

pub(super) fn load_opencode_timeline(db_path: &Path, session_id: &str, tl: &mut SessionTimeline) {
    let qid = sql_quote(session_id);
    let sql = format!(
        "SELECT type, time_created, data FROM session_part WHERE session_id = {qid} AND type IN ('text', 'tool') ORDER BY time_created ASC"
    );
    let Some(rows) = query_sqlite_json(db_path, &sql) else {
        load_fallback_timeline(&tl.meta.clone(), tl);
        return;
    };
    let packed: Vec<(i64, String, String)> = rows
        .into_iter()
        .filter_map(|row| {
            let ptype = row.get("type")?.as_str()?.to_string();
            let raw_ts = row.get("time_created").and_then(Value::as_i64).unwrap_or(0);
            let data_str = row.get("data")?.as_str()?.to_string();
            Some((raw_ts, ptype, data_str))
        })
        .collect();
    populate_opencode_rows(&packed, tl);
}

pub(super) fn populate_opencode_rows(rows: &[(i64, String, String)], tl: &mut SessionTimeline) {
    let mut step = 0usize;
    for (raw_ts, ptype, data_str) in rows {
        let ts = if *raw_ts > 10_000_000_000 {
            *raw_ts / 1000
        } else {
            *raw_ts
        };
        let Ok(data) = serde_json::from_str::<Value>(data_str) else {
            continue;
        };
        if ptype == "text" {
            if let Some(t) = data.get("text").and_then(Value::as_str)
                && !t.trim().is_empty()
            {
                tl.events.push(TimelineEvent {
                    step,
                    timestamp_s: ts,
                    model: None,
                    input_tokens: 0,
                    cache_read_tokens: 0,
                    output_tokens: 0,
                    kind: EventKind::AssistantText(t.trim().to_string()),
                });
                step += 1;
            }
            continue;
        }
        let name = data.get("name").and_then(Value::as_str).unwrap_or("tool");
        let state = data.get("state");
        let input = state.and_then(|s| s.get("input"));
        let (cmd, target) = extract_tool_command_and_target(name, input);
        let is_recall = is_raw_recall_call(cmd.as_deref(), target.as_deref());
        let mut te = ToolEvent {
            tool: name.to_string(),
            category: classify_tool(name, cmd.as_deref()),
            command: cmd,
            target,
            is_raw_recall: is_recall,
            ..ToolEvent::default()
        };
        let status_err =
            state.and_then(|s| s.get("status")).and_then(Value::as_str) == Some("error");
        let err_msg = state.and_then(|s| s.get("error")).and_then(|e| {
            e.as_str()
                .map(str::to_string)
                .or_else(|| e.get("message").and_then(Value::as_str).map(str::to_string))
        });
        let exit_meta = state
            .and_then(|s| s.get("metadata"))
            .and_then(|m| m.get("exit"))
            .and_then(Value::as_i64)
            .map(|n| n as i32);
        let out_text = state
            .and_then(|s| s.get("content"))
            .and_then(|c| extract_content_value_text(Some(c)))
            .unwrap_or_default();
        if let Some(code) = exit_meta {
            te.exit_code = Some(code);
        }
        apply_tool_output_text(
            &mut te,
            &out_text,
            status_err || exit_meta.is_some_and(|c| c != 0),
            err_msg.as_deref(),
        );
        tl.events.push(TimelineEvent {
            step,
            timestamp_s: ts,
            model: None,
            input_tokens: 0,
            cache_read_tokens: 0,
            output_tokens: 0,
            kind: EventKind::Tool(te),
        });
        step += 1;
    }
}
