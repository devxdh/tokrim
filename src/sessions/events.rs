//! Normalized ordered session event timelines across all 10 supported AI coding harnesses.
//!
//! Used by both `tkr learn` (cross-agent mistake & wasted-token mining) and
//! `tkr autopsy` (single-session forensic waterfall & HTML/SVG reports).
//! Read-only and local only.

use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use serde_json::Value;

use super::providers::{
    SessionMeta, extract_content_value_text, extract_user_request_tag, load_session_transcript,
    parse_timestamp_to_unix, unquote_json_str,
};
use super::sqlite::{query_sqlite_json, sql_quote};

/// High-level tool category for grouping, filtering, and waterfall coloring.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolCategory {
    Shell,
    FileRead,
    FileEdit,
    Search,
    Web,
    #[default]
    Other,
}

impl ToolCategory {
    /// Lowercase label used in JSON, HTML filters, and terminal summaries.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Shell => "shell",
            Self::FileRead => "read",
            Self::FileEdit => "edit",
            Self::Search => "search",
            Self::Web => "web",
            Self::Other => "other",
        }
    }
}

/// One normalized tool invocation paired with its result (when recorded).
#[derive(Debug, Clone, Default)]
pub struct ToolEvent {
    pub tool: String,
    pub category: ToolCategory,
    pub command: Option<String>,
    pub target: Option<String>,
    pub output_bytes: usize,
    pub exit_code: Option<i32>,
    pub is_error: bool,
    pub error_excerpt: Option<String>,
    pub truncated: bool,
    pub secret_redacted: bool,
    pub duration_ms: Option<u64>,
    pub is_raw_recall: bool,
    pub line_span: Option<usize>,
    pub tkr_rewritten: bool,
}

/// Event payload inside a [`TimelineEvent`].
#[derive(Debug, Clone)]
pub enum EventKind {
    UserPrompt(String),
    AssistantText(String),
    Tool(ToolEvent),
}

/// One ordered event in a coding-agent session.
#[derive(Debug, Clone)]
pub struct TimelineEvent {
    pub step: usize,
    pub timestamp_s: i64,
    pub model: Option<String>,
    pub input_tokens: u64,
    pub cache_read_tokens: u64,
    pub output_tokens: u64,
    pub kind: EventKind,
}

/// Full normalized timeline for one session across any supported harness.
#[derive(Debug, Clone)]
pub struct SessionTimeline {
    pub meta: SessionMeta,
    pub git_branch: Option<String>,
    pub events: Vec<TimelineEvent>,
    pub total_input_tokens: u64,
    pub total_cache_read_tokens: u64,
    pub total_output_tokens: u64,
    pub total_tool_bytes: usize,
    pub has_token_metrics: bool,
}

impl SessionTimeline {
    fn new(meta: SessionMeta) -> Self {
        let seed_in = meta.tokens_in;
        let seed_cache = meta.tokens_cache_read;
        let seed_out = meta.tokens_out;
        let has_tokens = seed_in > 0 || seed_cache > 0 || seed_out > 0;
        Self {
            meta,
            git_branch: None,
            events: Vec::new(),
            total_input_tokens: seed_in,
            total_cache_read_tokens: seed_cache,
            total_output_tokens: seed_out,
            total_tool_bytes: 0,
            has_token_metrics: has_tokens,
        }
    }

    fn finalize(&mut self) {
        let mut sum_in = 0u64;
        let mut sum_cache = 0u64;
        let mut sum_out = 0u64;
        let mut sum_bytes = 0usize;
        for ev in &self.events {
            sum_in = sum_in.saturating_add(ev.input_tokens);
            sum_cache = sum_cache.saturating_add(ev.cache_read_tokens);
            sum_out = sum_out.saturating_add(ev.output_tokens);
            if let EventKind::Tool(t) = &ev.kind {
                sum_bytes = sum_bytes.saturating_add(t.output_bytes);
            }
        }
        if sum_in > 0 || sum_cache > 0 || sum_out > 0 {
            self.total_input_tokens = sum_in;
            self.total_cache_read_tokens = sum_cache;
            self.total_output_tokens = sum_out;
            self.has_token_metrics = true;
        }
        self.total_tool_bytes = sum_bytes;
    }

    /// Returns total tool events in this session.
    pub fn tool_count(&self) -> usize {
        self.events
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Tool(_)))
            .count()
    }

    /// Returns total failed tool events in this session.
    pub fn error_count(&self) -> usize {
        self.events
            .iter()
            .filter(|e| matches!(&e.kind, EventKind::Tool(t) if t.is_error))
            .count()
    }

    /// Returns total host-truncated tool outputs in this session.
    pub fn truncation_count(&self) -> usize {
        self.events
            .iter()
            .filter(|e| matches!(&e.kind, EventKind::Tool(t) if t.truncated))
            .count()
    }

    /// Returns total `.raw` recall tool invocations in this session.
    pub fn raw_recall_count(&self) -> usize {
        self.events
            .iter()
            .filter(|e| matches!(&e.kind, EventKind::Tool(t) if t.is_raw_recall))
            .count()
    }

    /// Returns total tool events where a secret redaction marker was seen.
    pub fn secret_hit_count(&self) -> usize {
        self.events
            .iter()
            .filter(|e| matches!(&e.kind, EventKind::Tool(t) if t.secret_redacted))
            .count()
    }

    /// Returns a coarse waste score used by `tkr autopsy --worst`.
    pub fn waste_score(&self) -> u64 {
        let mut score = 0u64;
        let mut prev_cmd: Option<&str> = None;
        for ev in &self.events {
            if let EventKind::Tool(t) = &ev.kind {
                if t.is_error {
                    score += 120;
                }
                if t.truncated {
                    score += 150;
                }
                if t.is_raw_recall {
                    score += 80;
                }
                if t.category == ToolCategory::FileRead
                    && (t.output_bytes >= 12_288 || t.line_span.is_some_and(|n| n >= 300))
                {
                    score += 60;
                }
                if t.category == ToolCategory::Shell {
                    if let Some(cmd) = t.command.as_deref() {
                        if prev_cmd == Some(cmd) {
                            score += 100;
                        }
                        prev_cmd = Some(cmd);
                    }
                } else {
                    prev_cmd = None;
                }
                score += (t.output_bytes as u64) / 2_048;
            }
        }
        score
    }
}

/// Loads normalized ordered timelines for a batch of sessions in one pass.
///
/// Batches SQLite queries per OpenCode database file so scanning 100+ OpenCode
/// sessions takes milliseconds instead of spawning one subprocess per session.
pub fn load_session_timelines(metas: &[SessionMeta]) -> Vec<SessionTimeline> {
    let mut oc_by_db: HashMap<std::path::PathBuf, Vec<String>> = HashMap::new();
    for m in metas {
        if m.agent == "opencode" {
            oc_by_db
                .entry(m.source_path.clone())
                .or_default()
                .push(m.id.clone());
        }
    }
    let mut oc_parts_cache: HashMap<String, Vec<(i64, String, String)>> = HashMap::new();
    let mut queried_dbs: std::collections::HashSet<std::path::PathBuf> =
        std::collections::HashSet::new();
    for (db_path, ids) in &oc_by_db {
        let mut all_ok = true;
        for chunk in ids.chunks(100) {
            let in_list = chunk
                .iter()
                .map(|id| sql_quote(id))
                .collect::<Vec<_>>()
                .join(",");
            let sql = format!(
                "SELECT session_id, type, time_created, data FROM session_part WHERE session_id IN ({in_list}) AND type IN ('text', 'tool') ORDER BY session_id ASC, time_created ASC"
            );
            if let Some(rows) = query_sqlite_json(db_path, &sql) {
                for row in rows {
                    let Some(sid) = row.get("session_id").and_then(Value::as_str) else {
                        continue;
                    };
                    let ptype = row
                        .get("type")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let raw_ts = row.get("time_created").and_then(Value::as_i64).unwrap_or(0);
                    let Some(data_str) = row.get("data").and_then(Value::as_str) else {
                        continue;
                    };
                    oc_parts_cache.entry(sid.to_string()).or_default().push((
                        raw_ts,
                        ptype,
                        data_str.to_string(),
                    ));
                }
            } else {
                all_ok = false;
            }
        }
        if all_ok {
            queried_dbs.insert(db_path.clone());
        }
    }

    metas
        .iter()
        .map(|m| {
            if m.agent == "opencode"
                && let Some(rows) = oc_parts_cache.get(&m.id)
            {
                let mut tl = SessionTimeline::new(m.clone());
                populate_opencode_rows(rows, &mut tl);
                tl.finalize();
                return tl;
            }
            if m.agent == "opencode" && queried_dbs.contains(&m.source_path) {
                let mut tl = SessionTimeline::new(m.clone());
                tl.finalize();
                return tl;
            }
            load_session_timeline(m)
        })
        .collect()
}

/// Loads a normalized ordered timeline for `meta` from any of the 10 supported harnesses.
pub fn load_session_timeline(meta: &SessionMeta) -> SessionTimeline {
    let mut tl = SessionTimeline::new(meta.clone());
    match meta.agent.as_str() {
        "agy" => load_agy_timeline(&meta.source_path, &mut tl),
        "claude" => load_claude_timeline(&meta.source_path, &mut tl),
        "codex" => load_codex_timeline(&meta.source_path, &mut tl),
        "opencode" => load_opencode_timeline(&meta.source_path, &meta.id, &mut tl),
        "cursor" => load_cursor_timeline(&meta.source_path, &mut tl),
        "cline" => load_cline_timeline(&meta.source_path, &mut tl),
        _ => load_fallback_timeline(meta, &mut tl),
    }
    tl.finalize();
    tl
}

// ============================================================================
// Antigravity (`agy`)
// ============================================================================

fn load_agy_timeline(path: &Path, tl: &mut SessionTimeline) {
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

fn load_claude_timeline(path: &Path, tl: &mut SessionTimeline) {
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

fn load_codex_timeline(path: &Path, tl: &mut SessionTimeline) {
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

fn load_opencode_timeline(db_path: &Path, session_id: &str, tl: &mut SessionTimeline) {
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

fn populate_opencode_rows(rows: &[(i64, String, String)], tl: &mut SessionTimeline) {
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

// ============================================================================
// Cursor CLI (`store.db`)
// ============================================================================

fn load_cursor_timeline(db_path: &Path, tl: &mut SessionTimeline) {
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

fn load_cline_timeline(source_path: &Path, tl: &mut SessionTimeline) {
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

fn load_fallback_timeline(meta: &SessionMeta, tl: &mut SessionTimeline) {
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

// ============================================================================
// Shared Extraction & Classification Helpers
// ============================================================================

fn extract_tool_command_and_target(
    tool_name: &str,
    args: Option<&Value>,
) -> (Option<String>, Option<String>) {
    let Some(a) = args else {
        return (None, None);
    };
    let cmd = a
        .get("CommandLine")
        .or_else(|| a.get("command"))
        .or_else(|| a.get("cmd"))
        .and_then(Value::as_str)
        .map(|s| unquote_json_str(s).trim().to_string())
        .filter(|s| !s.is_empty());
    let target = a
        .get("Path")
        .or_else(|| a.get("file_path"))
        .or_else(|| a.get("filePath"))
        .or_else(|| a.get("path"))
        .or_else(|| a.get("target_file"))
        .or_else(|| a.get("url"))
        .or_else(|| a.get("pattern"))
        .or_else(|| a.get("query"))
        .and_then(Value::as_str)
        .map(|s| unquote_json_str(s).trim().to_string())
        .filter(|s| !s.is_empty());
    let _ = tool_name;
    (cmd, target)
}

fn classify_tool(name: &str, cmd: Option<&str>) -> ToolCategory {
    let low = name.to_ascii_lowercase();
    if matches!(
        low.as_str(),
        "run_command" | "bash" | "shell" | "powershell" | "run_commands" | "terminal"
    ) || low.contains("exec")
    {
        return ToolCategory::Shell;
    }
    if matches!(low.as_str(), "read_file" | "read" | "read_files" | "view")
        || low.contains("read_file")
    {
        return ToolCategory::FileRead;
    }
    if low.contains("edit")
        || low.contains("write")
        || low.contains("replace")
        || low.contains("patch")
        || low.contains("create")
        || low.contains("delete")
    {
        return ToolCategory::FileEdit;
    }
    if low.contains("grep")
        || low.contains("search")
        || low.contains("find")
        || low.contains("glob")
        || low.contains("list")
    {
        return ToolCategory::Search;
    }
    if low.contains("web") || low.contains("fetch") || low.contains("http") || low.contains("curl")
    {
        return ToolCategory::Web;
    }
    if cmd.is_some() {
        ToolCategory::Shell
    } else {
        ToolCategory::Other
    }
}

fn apply_tool_output_text(
    t: &mut ToolEvent,
    content: &str,
    status_err: bool,
    err_field: Option<&str>,
) {
    t.output_bytes = content.len();
    if content.contains("[REDACTED:") {
        t.secret_redacted = true;
    }
    if content.contains("A pre-tool hook changed the arguments of this tool call before it ran") {
        t.tkr_rewritten = true;
    }
    if let Some(code) = parse_exit_code(content) {
        t.exit_code = Some(code);
        if code != 0 {
            t.is_error = true;
        }
    }
    if status_err {
        t.is_error = true;
    }
    if t.category == ToolCategory::FileRead {
        t.line_span = content
            .lines()
            .take(4)
            .filter_map(parse_showing_lines_span)
            .next();
    }
    // Only check host truncation banners on non-FileRead outputs and only in the
    // leading/trailing boundary lines so source code mentioning "output truncated" never triggers.
    if t.category != ToolCategory::FileRead && has_host_truncation_banner(content) {
        t.truncated = true;
    }
    if t.is_error && t.error_excerpt.is_none() {
        let source = err_field.unwrap_or(content);
        let excerpt = first_meaningful_line(source);
        if !excerpt.is_empty() {
            t.error_excerpt = Some(excerpt);
        }
    }
}

fn has_host_truncation_banner(content: &str) -> bool {
    let check_line = |line: &str| {
        let t = line.trim();
        let low = t.to_ascii_lowercase();
        low.starts_with("<output truncated")
            || low.starts_with("[output truncated")
            || low.starts_with("... [truncated")
            || low.starts_with("... (truncated")
            || low.contains("the output was truncated")
            || low.contains("output was truncated to")
            || low.contains("truncated because it exceeded")
            || low.contains("bytes omitted]")
            || (low.starts_with("<truncated ") && low.ends_with('>'))
            || (low.contains("... ") && low.contains(" bytes truncated"))
    };
    content.lines().take(6).any(check_line) || content.lines().rev().take(6).any(check_line)
}

fn parse_exit_code(content: &str) -> Option<i32> {
    for line in content.lines().take(8) {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Command exited with code ") {
            let num = rest.trim_end_matches('.').trim();
            if let Ok(code) = num.parse::<i32>() {
                return Some(code);
            }
        }
        if let Some(rest) = trimmed.strip_prefix("Exit code ") {
            let tok = rest.split_whitespace().next().unwrap_or("");
            if let Ok(code) = tok.trim_end_matches(['.', ':', ',']).parse::<i32>() {
                return Some(code);
            }
        }
        if let Some(rest) = trimmed.strip_prefix("Exit code:") {
            let tok = rest.split_whitespace().next().unwrap_or("");
            if let Ok(code) = tok.parse::<i32>() {
                return Some(code);
            }
        }
    }
    None
}

fn parse_showing_lines_span(line: &str) -> Option<usize> {
    let rest = line.strip_prefix("Showing lines ")?;
    let (range, _after) = rest.split_once(" of ")?;
    let (s, e) = range.split_once('-')?;
    let start: usize = s.trim().parse().ok()?;
    let end: usize = e.trim().parse().ok()?;
    (end >= start).then_some(end - start + 1)
}

fn is_raw_recall_call(cmd: Option<&str>, target: Option<&str>) -> bool {
    if let Some(t) = target
        && t.contains("tokrim/")
        && t.ends_with(".raw")
    {
        return true;
    }
    if let Some(c) = cmd
        && ((c.contains("tokrim/") && c.contains(".raw")) || c.contains("tkr recall "))
    {
        return true;
    }
    false
}

/// Extracts the most informative single error line, skipping host headers and blank lines.
pub(crate) fn first_meaningful_line(raw: &str) -> String {
    let mut best = "";
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty()
            || t.starts_with("Created At:")
            || t.starts_with("Completed At:")
            || t.starts_with("A pre-tool hook changed")
            || t.starts_with("Command exited with code")
            || t == "Command output:"
            || t.starts_with("Encountered error in step")
        {
            continue;
        }
        if t.contains("error")
            || t.contains("Error")
            || t.contains("ERROR")
            || t.contains("FAILED")
            || t.contains("not found")
            || t.contains("No such file")
            || t.contains("permission denied")
        {
            return truncate_chars(t, 140);
        }
        if best.is_empty() {
            best = t;
        }
    }
    truncate_chars(best, 140)
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(3)).collect();
        out.push_str("...");
        out
    }
}
