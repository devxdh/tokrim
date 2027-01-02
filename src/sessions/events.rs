//! Normalized ordered session event timelines across all 10 supported AI coding harnesses.
//!
//! Used by both `tkr learn` (cross-agent mistake & wasted-token mining) and
//! `tkr autopsy` (single-session forensic waterfall & HTML/SVG reports).
//! Read-only and local only.

use std::collections::HashMap;

use serde_json::Value;

use super::providers::{SessionMeta, unquote_json_str};
use super::sqlite::{query_sqlite_json, sql_quote};

mod primary;
mod secondary;

use primary::{
    load_agy_timeline, load_claude_timeline, load_codex_timeline, load_opencode_timeline,
    populate_opencode_rows,
};
use secondary::{load_cline_timeline, load_cursor_timeline, load_fallback_timeline};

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
    pub(super) fn new(meta: SessionMeta) -> Self {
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

    pub(super) fn finalize(&mut self) {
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
// Shared Extraction & Classification Helpers
// ============================================================================

pub(super) fn extract_tool_command_and_target(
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

pub(super) fn classify_tool(name: &str, cmd: Option<&str>) -> ToolCategory {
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

pub(super) fn apply_tool_output_text(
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

pub(super) fn is_raw_recall_call(cmd: Option<&str>, target: Option<&str>) -> bool {
    if let Some(t) = target {
        let norm = t.replace('\\', "/");
        if norm.contains("tokrim/") && norm.ends_with(".raw") {
            return true;
        }
    }
    if let Some(c) = cmd {
        let norm = c.replace('\\', "/");
        if (norm.contains("tokrim/") && norm.contains(".raw")) || norm.contains("tkr recall ") {
            return true;
        }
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
