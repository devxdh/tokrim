//! Read-only session discovery and transcript loading across all supported AI coding harnesses.
//!
//! Supported session stores:
//! - `agy` (Antigravity: `conversation_summaries.db` + `brain/<id>/.system_generated/logs/transcript.jsonl`)
//! - `claude` (Claude Code: `~/.claude/projects/<encoded-cwd>/<uuid>.jsonl`)
//! - `codex` (OpenAI Codex CLI: `~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl`)
//! - `opencode` (OpenCode: `~/.local/share/opencode/opencode.db` `session_v2` / `session_message` / `session_part`)
//! - `copilot` (GitHub Copilot CLI: `~/.copilot/session-state/<id>/workspace.yaml` + `events.jsonl`)
//! - `gemini` (Gemini CLI: `~/.gemini/tmp/<hash>/chats/*.jsonl` / `*.json`)
//! - `pi` (Pi: `~/.pi/agent/sessions/--<encoded-cwd>--/*.jsonl`)
//! - `cursor` (Cursor CLI: `~/.cursor/chats/<md5>/<id>/store.db`)
//! - `openclaw` (OpenClaw: `~/.openclaw/agents/<id>/agent/openclaw-agent.sqlite` or legacy `.jsonl`)
//! - `cline` (Cline CLI: `~/.cline/data/sessions/*.json` / `db/sessions.db`)

use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::sqlite::{query_sqlite_json, sql_quote};

/// Normalized metadata for one local coding-agent session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionMeta {
    pub agent: String,
    pub id: String,
    pub directory: String,
    pub title: String,
    pub updated_unix_s: i64,
    pub step_count: usize,
    pub source_path: PathBuf,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub tokens_cache_read: u64,
}

/// One distilled conversation turn extracted from a session transcript.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionTurn {
    pub role: &'static str,
    pub text: String,
}

/// Structured session transcript used to assemble a compact, redacted handoff brief.
#[derive(Debug, Default, Clone)]
pub struct SessionTranscript {
    pub git_branch: Option<String>,
    pub turns: Vec<SessionTurn>,
    pub files_read: Vec<String>,
    pub files_modified: Vec<String>,
    pub recent_errors: Vec<String>,
    pub recent_commands: Vec<String>,
}

/// Canonical list of harness names supported by `tkr session` / `tkr handoff`.
pub const SUPPORTED_SESSION_AGENTS: &[&str] = &[
    "agy", "claude", "codex", "opencode", "copilot", "gemini", "pi", "cursor", "openclaw", "cline",
];

/// Normalizes user-supplied agent aliases (`antigravity` -> `agy`, `claude-code` -> `claude`, etc.).
pub fn normalize_agent_name(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "antigravity" | "agy" => "agy".to_string(),
        "claude" | "claude-code" | "claudecode" => "claude".to_string(),
        "codex" | "openai-codex" => "codex".to_string(),
        "opencode" | "open-code" => "opencode".to_string(),
        "copilot" | "github-copilot" | "gh-copilot" => "copilot".to_string(),
        "gemini" | "gemini-cli" => "gemini".to_string(),
        "pi" | "pi-dev" => "pi".to_string(),
        "cursor" => "cursor".to_string(),
        "openclaw" | "open-claw" => "openclaw".to_string(),
        "cline" => "cline".to_string(),
        "windsurf" => "windsurf".to_string(),
        other => other.to_string(),
    }
}

/// Discovers sessions across all supported harnesses under `home`.
pub fn discover_all_sessions(home: &Path, agent_filter: Option<&str>) -> Vec<SessionMeta> {
    let filter = agent_filter.map(normalize_agent_name);
    let want = |name: &str| filter.as_deref().is_none_or(|f| f == name);

    let mut out = Vec::new();
    if want("agy") {
        out.extend(discover_agy_sessions(home));
    }
    if want("claude") {
        out.extend(discover_claude_sessions(home));
    }
    if want("codex") {
        out.extend(discover_codex_sessions(home));
    }
    if want("opencode") {
        out.extend(discover_opencode_sessions(home));
    }
    if want("copilot") {
        out.extend(discover_copilot_sessions(home));
    }
    if want("gemini") {
        out.extend(discover_gemini_sessions(home));
    }
    if want("pi") {
        out.extend(discover_pi_sessions(home));
    }
    if want("cursor") {
        out.extend(discover_cursor_sessions(home));
    }
    if want("openclaw") {
        out.extend(discover_openclaw_sessions(home));
    }
    if want("cline") {
        out.extend(discover_cline_sessions(home));
    }
    out.sort_by(|a, b| {
        b.updated_unix_s
            .cmp(&a.updated_unix_s)
            .then_with(|| a.agent.cmp(&b.agent))
            .then_with(|| a.id.cmp(&b.id))
    });
    out
}

/// Loads full distilled turns, touched files, commands, and errors for `meta`.
pub fn load_session_transcript(meta: &SessionMeta) -> SessionTranscript {
    match meta.agent.as_str() {
        "agy" => load_agy_transcript(&meta.source_path),
        "claude" => load_claude_transcript(&meta.source_path),
        "codex" => load_codex_transcript(&meta.source_path),
        "opencode" => load_opencode_transcript(&meta.source_path, &meta.id),
        "copilot" => load_copilot_transcript(&meta.source_path),
        "cursor" => load_cursor_transcript(&meta.source_path),
        "openclaw" => load_openclaw_transcript(&meta.source_path, &meta.id),
        "cline" => load_cline_transcript(&meta.source_path, &meta.id),
        "gemini" => load_generic_jsonl_transcript(&meta.source_path),
        "pi" => load_generic_jsonl_transcript(&meta.source_path),
        _ => SessionTranscript::default(),
    }
}

/// Returns the native CLI resume command for `agent` + `id`, when documented.
pub fn native_resume_command(agent: &str, id: &str) -> Option<String> {
    match agent {
        "agy" => Some("agy --continue".to_string()),
        "claude" => Some(format!("claude --resume {id}")),
        "codex" => Some(format!("codex resume {id}")),
        "opencode" => Some(format!("opencode --session {id}")),
        "copilot" => Some(format!("copilot --resume {id}")),
        "cline" => Some(format!("cline --id {id}")),
        "gemini" => Some("gemini --resume".to_string()),
        "pi" => Some(format!("pi --session {id}")),
        _ => None,
    }
}

/// Returns the CLI binary + args to launch `target_agent` seeded with `brief_path`.
pub fn target_launch_command(
    target_agent: &str,
    brief_path: &Path,
) -> Option<(String, Vec<String>)> {
    let prompt = format!(
        "Read {} and continue seamlessly from the current git state.",
        brief_path.display()
    );
    match target_agent {
        "claude" => Some(("claude".to_string(), vec![prompt])),
        "codex" => Some(("codex".to_string(), vec![prompt])),
        "opencode" => Some(("opencode".to_string(), vec!["--prompt".to_string(), prompt])),
        "cline" => Some((
            "cline".to_string(),
            vec!["--auto-approve".to_string(), "false".to_string(), prompt],
        )),
        "gemini" => Some(("gemini".to_string(), vec!["-i".to_string(), prompt])),
        "copilot" => Some(("copilot".to_string(), vec!["-i".to_string(), prompt])),
        "pi" => Some(("pi".to_string(), vec![prompt])),
        "agy" => Some(("agy".to_string(), vec![prompt])),
        _ => None,
    }
}

// ============================================================================
// Antigravity (`agy`)
// ============================================================================

fn discover_agy_sessions(home: &Path) -> Vec<SessionMeta> {
    let agy_root = home.join(".gemini").join("antigravity-cli");
    let db_path = agy_root.join("conversation_summaries.db");
    let brain_dir = agy_root.join("brain");

    if let Some(rows) = query_sqlite_json(
        &db_path,
        "SELECT conversation_id, title, preview, step_count, last_modified_time, workspace_uris FROM conversation_summaries ORDER BY last_modified_time DESC LIMIT 600",
    ) {
        let mut sessions = Vec::with_capacity(rows.len());
        for row in rows {
            let Some(id) = row
                .get("conversation_id")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let title = row
                .get("title")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .or_else(|| row.get("preview").and_then(Value::as_str))
                .unwrap_or("")
                .trim()
                .to_string();
            let dir = row
                .get("workspace_uris")
                .and_then(Value::as_str)
                .and_then(parse_first_workspace_uri)
                .unwrap_or_default();
            let ts = row
                .get("last_modified_time")
                .and_then(Value::as_str)
                .and_then(parse_timestamp_to_unix)
                .unwrap_or(0);
            let steps = row.get("step_count").and_then(Value::as_u64).unwrap_or(0) as usize;
            let tr_path = brain_dir
                .join(id)
                .join(".system_generated")
                .join("logs")
                .join("transcript.jsonl");
            sessions.push(SessionMeta {
                agent: "agy".to_string(),
                id: id.to_string(),
                directory: dir,
                title: clean_single_line(&title),
                updated_unix_s: ts,
                step_count: steps,
                source_path: tr_path,
                tokens_in: 0,
                tokens_out: 0,
                tokens_cache_read: 0,
            });
        }
        if !sessions.is_empty() {
            return sessions;
        }
    }

    // Pure-Rust fallback if neither sqlite3 nor python3 is available.
    let Ok(entries) = fs::read_dir(&brain_dir) else {
        return Vec::new();
    };
    let mut sessions = Vec::new();
    for entry in entries.flatten() {
        let id = entry.file_name().to_string_lossy().into_owned();
        let tr = entry
            .path()
            .join(".system_generated")
            .join("logs")
            .join("transcript.jsonl");
        if !tr.is_file() {
            continue;
        }
        let updated = file_mtime_unix(&tr);
        let (title, dir) = peek_agy_title_and_dir(&tr);
        sessions.push(SessionMeta {
            agent: "agy".to_string(),
            id,
            directory: dir,
            title,
            updated_unix_s: updated,
            step_count: 0,
            source_path: tr,
            tokens_in: 0,
            tokens_out: 0,
            tokens_cache_read: 0,
        });
    }
    sessions
}

fn parse_first_workspace_uri(raw: &str) -> Option<String> {
    if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(raw)
        && let Some(first) = arr.first().and_then(Value::as_str)
    {
        return Some(strip_file_uri(first));
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(strip_file_uri(trimmed))
    }
}

fn strip_file_uri(uri: &str) -> String {
    if let Some(rest) = uri.strip_prefix("file://") {
        // Handle Windows `file:///C:/...` cleanly.
        let bytes = rest.as_bytes();
        if bytes.len() >= 3
            && bytes[0] == b'/'
            && bytes[1].is_ascii_alphabetic()
            && bytes[2] == b':'
        {
            return rest[1..].to_string();
        }
        return rest.to_string();
    }
    uri.to_string()
}

fn peek_agy_title_and_dir(tr_path: &Path) -> (String, String) {
    let Ok(file) = File::open(tr_path) else {
        return (String::new(), String::new());
    };
    let mut title = String::new();
    let mut dir = String::new();
    for line in BufReader::new(file).lines().take(20).map_while(Result::ok) {
        let Ok(val) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if title.is_empty()
            && val.get("type").and_then(Value::as_str) == Some("USER_INPUT")
            && let Some(c) = val.get("content").and_then(Value::as_str)
        {
            title = clean_single_line(extract_user_request_tag(c));
        }
        if dir.is_empty()
            && let Some(calls) = val.get("tool_calls").and_then(Value::as_array)
        {
            for tc in calls {
                if let Some(p) = tc
                    .get("args")
                    .and_then(|a| a.get("Path").or_else(|| a.get("Cwd")))
                    .and_then(Value::as_str)
                {
                    let unq = unquote_json_str(p);
                    if let Some(parent) = Path::new(&unq).parent() {
                        dir = parent.to_string_lossy().into_owned();
                        break;
                    }
                }
            }
        }
        if !title.is_empty() && !dir.is_empty() {
            break;
        }
    }
    (title, dir)
}

fn load_agy_transcript(path: &Path) -> SessionTranscript {
    let mut tr = SessionTranscript::default();
    let Ok(file) = File::open(path) else {
        return tr;
    };
    let mut reads: Vec<String> = Vec::new();
    let mut mods: Vec<String> = Vec::new();
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let Ok(val) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match val.get("type").and_then(Value::as_str) {
            Some("USER_INPUT") => {
                if let Some(c) = val.get("content").and_then(Value::as_str) {
                    let clean = extract_user_request_tag(c).trim();
                    if !clean.is_empty() {
                        tr.turns.push(SessionTurn {
                            role: "user",
                            text: clean.to_string(),
                        });
                    }
                }
            }
            Some("PLANNER_RESPONSE") => {
                if let Some(c) = val.get("content").and_then(Value::as_str) {
                    let clean = c.trim();
                    if !clean.is_empty() {
                        tr.turns.push(SessionTurn {
                            role: "assistant",
                            text: clean.to_string(),
                        });
                    }
                }
                if let Some(calls) = val.get("tool_calls").and_then(Value::as_array) {
                    for tc in calls {
                        let name = tc.get("name").and_then(Value::as_str).unwrap_or("");
                        let args = tc.get("args");
                        match name {
                            "read_file" | "Read" => {
                                if let Some(p) = args
                                    .and_then(|a| a.get("Path").or_else(|| a.get("file_path")))
                                    .and_then(Value::as_str)
                                {
                                    push_recent_unique(&mut reads, unquote_json_str(p));
                                }
                            }
                            "edit_file" | "write_file" | "Edit" | "Write" => {
                                if let Some(p) = args
                                    .and_then(|a| a.get("Path").or_else(|| a.get("file_path")))
                                    .and_then(Value::as_str)
                                {
                                    push_recent_unique(&mut mods, unquote_json_str(p));
                                }
                            }
                            "run_command" | "Bash" => {
                                if let Some(cmd) = args
                                    .and_then(|a| a.get("CommandLine").or_else(|| a.get("command")))
                                    .and_then(Value::as_str)
                                {
                                    let c = unquote_json_str(cmd);
                                    if !c.is_empty() {
                                        tr.recent_commands.push(c);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
        if val.get("status").and_then(Value::as_str) == Some("ERROR")
            && let Some(err) = val.get("error").and_then(Value::as_str)
            && !err.trim().is_empty()
        {
            tr.recent_errors.push(err.trim().to_string());
        }
    }
    reads.reverse();
    mods.reverse();
    tr.files_read = reads;
    tr.files_modified = mods;
    trim_tail(&mut tr.recent_errors, 5);
    trim_tail(&mut tr.recent_commands, 8);
    tr
}

// ============================================================================
// Claude Code (`~/.claude/projects/<encoded-cwd>/<uuid>.jsonl`)
// ============================================================================

fn discover_claude_sessions(home: &Path) -> Vec<SessionMeta> {
    let projects = home.join(".claude").join("projects");
    let Ok(dirs) = fs::read_dir(&projects) else {
        return Vec::new();
    };
    let mut sessions = Vec::new();
    for proj in dirs.flatten() {
        let proj_path = proj.path();
        if !proj_path.is_dir() {
            continue;
        }
        let fallback_dir = decode_dashed_dir(&proj.file_name().to_string_lossy());
        let Ok(files) = fs::read_dir(&proj_path) else {
            continue;
        };
        for file in files.flatten() {
            let p = file.path();
            if p.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }
            let Some(id) = p.file_stem().and_then(|s| s.to_str()).map(str::to_string) else {
                continue;
            };
            let (dir, title, ts, steps) = peek_claude_meta(&p, &fallback_dir);
            sessions.push(SessionMeta {
                agent: "claude".to_string(),
                id,
                directory: dir,
                title,
                updated_unix_s: ts,
                step_count: steps,
                source_path: p,
                tokens_in: 0,
                tokens_out: 0,
                tokens_cache_read: 0,
            });
        }
    }
    sessions
}

fn peek_claude_meta(path: &Path, fallback_dir: &str) -> (String, String, i64, usize) {
    let mut dir = fallback_dir.to_string();
    let mut title = String::new();
    let mut ts = file_mtime_unix(path);
    let mut steps = 0usize;
    let Ok(file) = File::open(path) else {
        return (dir, title, ts, 0);
    };
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let Ok(val) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        steps += 1;
        if let Some(cwd) = val.get("cwd").and_then(Value::as_str)
            && !cwd.is_empty()
        {
            dir = cwd.to_string();
        }
        if let Some(t_str) = val.get("timestamp").and_then(Value::as_str)
            && let Some(parsed) = parse_timestamp_to_unix(t_str)
        {
            ts = ts.max(parsed);
        }
        if title.is_empty()
            && val.get("type").and_then(Value::as_str) == Some("user")
            && let Some(text) = extract_message_text(val.get("message"))
        {
            title = clean_single_line(&text);
        }
    }
    (dir, title, ts, steps)
}

fn load_claude_transcript(path: &Path) -> SessionTranscript {
    let mut tr = SessionTranscript::default();
    let Ok(file) = File::open(path) else {
        return tr;
    };
    let mut reads: Vec<String> = Vec::new();
    let mut mods: Vec<String> = Vec::new();
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let Ok(val) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if tr.git_branch.is_none()
            && let Some(b) = val.get("gitBranch").and_then(Value::as_str)
            && !b.is_empty()
        {
            tr.git_branch = Some(b.to_string());
        }
        match val.get("type").and_then(Value::as_str) {
            Some("user") => {
                if let Some(text) = extract_message_text(val.get("message")) {
                    tr.turns.push(SessionTurn { role: "user", text });
                }
                if let Some(blocks) = val
                    .get("message")
                    .and_then(|m| m.get("content"))
                    .and_then(Value::as_array)
                {
                    for b in blocks {
                        if b.get("type").and_then(Value::as_str) == Some("tool_result")
                            && b.get("is_error").and_then(Value::as_bool) == Some(true)
                            && let Some(err) = extract_content_value_text(b.get("content"))
                        {
                            tr.recent_errors.push(err);
                        }
                    }
                }
            }
            Some("assistant") => {
                if let Some(text) = extract_message_text(val.get("message")) {
                    tr.turns.push(SessionTurn {
                        role: "assistant",
                        text,
                    });
                }
                if let Some(blocks) = val
                    .get("message")
                    .and_then(|m| m.get("content"))
                    .and_then(Value::as_array)
                {
                    for b in blocks {
                        if b.get("type").and_then(Value::as_str) != Some("tool_use") {
                            continue;
                        }
                        let name = b.get("name").and_then(Value::as_str).unwrap_or("");
                        let inp = b.get("input");
                        match name {
                            "Read" => {
                                if let Some(fp) =
                                    inp.and_then(|i| i.get("file_path")).and_then(Value::as_str)
                                {
                                    push_recent_unique(&mut reads, fp.to_string());
                                }
                            }
                            "Edit" | "Write" | "MultiEdit" => {
                                if let Some(fp) =
                                    inp.and_then(|i| i.get("file_path")).and_then(Value::as_str)
                                {
                                    push_recent_unique(&mut mods, fp.to_string());
                                }
                            }
                            "Bash" | "PowerShell" => {
                                if let Some(cmd) =
                                    inp.and_then(|i| i.get("command")).and_then(Value::as_str)
                                {
                                    tr.recent_commands.push(cmd.to_string());
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
    }
    reads.reverse();
    mods.reverse();
    tr.files_read = reads;
    tr.files_modified = mods;
    trim_tail(&mut tr.recent_errors, 5);
    trim_tail(&mut tr.recent_commands, 8);
    tr
}

// ============================================================================
// OpenAI Codex CLI (`~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl`)
// ============================================================================

fn discover_codex_sessions(home: &Path) -> Vec<SessionMeta> {
    let root = home.join(".codex").join("sessions");
    let mut files = Vec::new();
    collect_files_recursive(&root, "jsonl", 4, &mut files);
    let mut sessions = Vec::new();
    for p in files {
        let (id, dir, title, ts, steps) = peek_codex_meta(&p);
        sessions.push(SessionMeta {
            agent: "codex".to_string(),
            id,
            directory: dir,
            title,
            updated_unix_s: ts,
            step_count: steps,
            source_path: p,
            tokens_in: 0,
            tokens_out: 0,
            tokens_cache_read: 0,
        });
    }
    sessions
}

fn peek_codex_meta(path: &Path) -> (String, String, String, i64, usize) {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown");
    let mut id = stem
        .rsplit('-')
        .next()
        .filter(|s| s.len() >= 6)
        .unwrap_or(stem)
        .to_string();
    let mut dir = String::new();
    let mut title = String::new();
    let mut ts = file_mtime_unix(path);
    let mut steps = 0usize;
    let Ok(file) = File::open(path) else {
        return (id, dir, title, ts, 0);
    };
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let Ok(val) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        steps += 1;
        if let Some(t_str) = val.get("timestamp").and_then(Value::as_str)
            && let Some(parsed) = parse_timestamp_to_unix(t_str)
        {
            ts = ts.max(parsed);
        }
        let payload = val.get("payload").unwrap_or(&val);
        if val.get("type").and_then(Value::as_str) == Some("session_meta") {
            if let Some(sid) = payload
                .get("id")
                .or_else(|| payload.get("session_id"))
                .and_then(Value::as_str)
                && !sid.is_empty()
            {
                id = sid.to_string();
            }
            if let Some(cwd) = payload.get("cwd").and_then(Value::as_str)
                && !cwd.is_empty()
            {
                dir = cwd.to_string();
            }
        }
        if title.is_empty()
            && (val.get("role").and_then(Value::as_str) == Some("user")
                || payload.get("role").and_then(Value::as_str) == Some("user"))
            && let Some(text) =
                extract_content_value_text(val.get("content").or_else(|| payload.get("content")))
        {
            title = clean_single_line(&text);
        }
    }
    (id, dir, title, ts, steps)
}

fn load_codex_transcript(path: &Path) -> SessionTranscript {
    let mut tr = SessionTranscript::default();
    let Ok(file) = File::open(path) else {
        return tr;
    };
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let Ok(val) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let payload = val.get("payload").unwrap_or(&val);
        if let Some(role) = val
            .get("role")
            .or_else(|| payload.get("role"))
            .and_then(Value::as_str)
            && let Some(text) =
                extract_content_value_text(val.get("content").or_else(|| payload.get("content")))
        {
            match role {
                "user" => tr.turns.push(SessionTurn { role: "user", text }),
                "assistant" => tr.turns.push(SessionTurn {
                    role: "assistant",
                    text,
                }),
                _ => {}
            }
        }
        if payload.get("type").and_then(Value::as_str) == Some("function_call")
            && let Some(args_str) = payload.get("arguments").and_then(Value::as_str)
            && let Ok(args_val) = serde_json::from_str::<Value>(args_str)
            && let Some(cmd) = args_val
                .get("command")
                .or_else(|| args_val.get("cmd"))
                .and_then(Value::as_str)
        {
            tr.recent_commands.push(cmd.to_string());
        }
    }
    trim_tail(&mut tr.recent_commands, 8);
    tr
}

// ============================================================================
// OpenCode (`~/.local/share/opencode/opencode.db`)
// ============================================================================

fn discover_opencode_sessions(home: &Path) -> Vec<SessionMeta> {
    let db_path = home
        .join(".local")
        .join("share")
        .join("opencode")
        .join("opencode.db");
    let sql = "SELECT id, directory, title, time_updated, tokens_input, tokens_output, tokens_cache_read FROM session_v2 ORDER BY time_updated DESC LIMIT 200";
    let Some(rows) = query_sqlite_json(&db_path, sql) else {
        return Vec::new();
    };
    let mut sessions = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(id) = row
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let dir = row
            .get("directory")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let title = row
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let raw_ts = row.get("time_updated").and_then(Value::as_i64).unwrap_or(0);
        // OpenCode stores epoch milliseconds in `session_v2.time_updated`.
        let ts_s = if raw_ts > 10_000_000_000 {
            raw_ts / 1000
        } else {
            raw_ts
        };
        sessions.push(SessionMeta {
            agent: "opencode".to_string(),
            id: id.to_string(),
            directory: dir,
            title: clean_single_line(&title),
            updated_unix_s: ts_s,
            step_count: 0,
            source_path: db_path.clone(),
            tokens_in: row.get("tokens_input").and_then(Value::as_u64).unwrap_or(0),
            tokens_out: row
                .get("tokens_output")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            tokens_cache_read: row
                .get("tokens_cache_read")
                .and_then(Value::as_u64)
                .unwrap_or(0),
        });
    }
    sessions
}

fn load_opencode_transcript(db_path: &Path, session_id: &str) -> SessionTranscript {
    let mut tr = SessionTranscript::default();
    let qid = sql_quote(session_id);
    let msg_sql =
        format!("SELECT type, data FROM session_message WHERE session_id = {qid} ORDER BY seq ASC");
    if let Some(rows) = query_sqlite_json(db_path, &msg_sql) {
        for row in rows {
            let mtype = row.get("type").and_then(Value::as_str).unwrap_or("");
            let Some(data_str) = row.get("data").and_then(Value::as_str) else {
                continue;
            };
            let Ok(data) = serde_json::from_str::<Value>(data_str) else {
                continue;
            };
            match mtype {
                "user" => {
                    if let Some(t) = data.get("text").and_then(Value::as_str)
                        && !t.trim().is_empty()
                    {
                        tr.turns.push(SessionTurn {
                            role: "user",
                            text: t.trim().to_string(),
                        });
                    }
                }
                "assistant" => {
                    if let Some(t) = extract_content_value_text(data.get("content")) {
                        tr.turns.push(SessionTurn {
                            role: "assistant",
                            text: t,
                        });
                    }
                }
                _ => {}
            }
        }
    }

    let part_sql = format!(
        "SELECT type, data FROM session_part WHERE session_id = {qid} AND type = 'tool' ORDER BY time_created ASC"
    );
    let mut reads: Vec<String> = Vec::new();
    let mut mods: Vec<String> = Vec::new();
    if let Some(rows) = query_sqlite_json(db_path, &part_sql) {
        for row in rows {
            let Some(data_str) = row.get("data").and_then(Value::as_str) else {
                continue;
            };
            let Ok(data) = serde_json::from_str::<Value>(data_str) else {
                continue;
            };
            let name = data.get("name").and_then(Value::as_str).unwrap_or("");
            let state = data.get("state");
            let input = state.and_then(|s| s.get("input"));
            match name {
                "read" | "read_file" => {
                    if let Some(fp) = input
                        .and_then(|i| i.get("filePath").or_else(|| i.get("path")))
                        .and_then(Value::as_str)
                    {
                        push_recent_unique(&mut reads, fp.to_string());
                    }
                }
                "edit" | "write" | "edit_file" | "write_file" => {
                    if let Some(fp) = input
                        .and_then(|i| i.get("filePath").or_else(|| i.get("path")))
                        .and_then(Value::as_str)
                    {
                        push_recent_unique(&mut mods, fp.to_string());
                    }
                }
                "bash" | "shell" => {
                    if let Some(cmd) = input.and_then(|i| i.get("command")).and_then(Value::as_str)
                    {
                        tr.recent_commands.push(cmd.to_string());
                    }
                }
                _ => {}
            }
            if state.and_then(|s| s.get("status")).and_then(Value::as_str) == Some("error")
                && let Some(err) = state
                    .and_then(|s| s.get("content"))
                    .and_then(|c| extract_content_value_text(Some(c)))
            {
                tr.recent_errors.push(err);
            }
        }
    }
    reads.reverse();
    mods.reverse();
    tr.files_read = reads;
    tr.files_modified = mods;
    trim_tail(&mut tr.recent_errors, 5);
    trim_tail(&mut tr.recent_commands, 8);
    tr
}

// ============================================================================
// Secondary Harnesses (`copilot`, `gemini`, `pi`, `cursor`, `openclaw`, `cline`)
// ============================================================================

fn discover_copilot_sessions(home: &Path) -> Vec<SessionMeta> {
    let root = home.join(".copilot").join("session-state");
    let Ok(entries) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut sessions = Vec::new();
    for entry in entries.flatten() {
        let dir_path = entry.path();
        if !dir_path.is_dir() {
            continue;
        }
        let id = entry.file_name().to_string_lossy().into_owned();
        let events = dir_path.join("events.jsonl");
        let ws_yaml = dir_path.join("workspace.yaml");
        let mut cwd = String::new();
        let mut title = String::new();
        if let Ok(raw) = fs::read_to_string(&ws_yaml) {
            for line in raw.lines() {
                if let Some(v) = line.strip_prefix("cwd:") {
                    cwd = v.trim().trim_matches(['"', '\'']).to_string();
                } else if let Some(v) = line.strip_prefix("title:") {
                    title = clean_single_line(v.trim().trim_matches(['"', '\'']));
                }
            }
        }
        if events.is_file() || ws_yaml.is_file() {
            let src = if events.is_file() { events } else { ws_yaml };
            sessions.push(SessionMeta {
                agent: "copilot".to_string(),
                id,
                directory: cwd,
                title,
                updated_unix_s: file_mtime_unix(&src),
                step_count: 0,
                source_path: src,
                tokens_in: 0,
                tokens_out: 0,
                tokens_cache_read: 0,
            });
        }
    }
    sessions
}

fn load_copilot_transcript(path: &Path) -> SessionTranscript {
    load_generic_jsonl_transcript(path)
}

fn discover_gemini_sessions(home: &Path) -> Vec<SessionMeta> {
    let root = home.join(".gemini").join("tmp");
    let mut files = Vec::new();
    collect_files_recursive(&root, "jsonl", 3, &mut files);
    let mut sessions = Vec::new();
    for p in files {
        if !p.to_string_lossy().contains("chats") {
            continue;
        }
        let id = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();
        let (title, dir) = peek_generic_title_and_dir(&p);
        sessions.push(SessionMeta {
            agent: "gemini".to_string(),
            id,
            directory: dir,
            title,
            updated_unix_s: file_mtime_unix(&p),
            step_count: 0,
            source_path: p,
            tokens_in: 0,
            tokens_out: 0,
            tokens_cache_read: 0,
        });
    }
    sessions
}

fn discover_pi_sessions(home: &Path) -> Vec<SessionMeta> {
    let root = home.join(".pi").join("agent").join("sessions");
    let Ok(dirs) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut sessions = Vec::new();
    for d in dirs.flatten() {
        let dir_path = d.path();
        if !dir_path.is_dir() {
            continue;
        }
        let encoded = d.file_name().to_string_lossy().into_owned();
        let trimmed = encoded.trim_matches('-');
        let fallback_dir = decode_dashed_dir(trimmed);
        let Ok(files) = fs::read_dir(&dir_path) else {
            continue;
        };
        for f in files.flatten() {
            let p = f.path();
            if p.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("unknown");
            let id = stem.rsplit('_').next().unwrap_or(stem).to_string();
            let (title, parsed_dir) = peek_generic_title_and_dir(&p);
            sessions.push(SessionMeta {
                agent: "pi".to_string(),
                id,
                directory: if parsed_dir.is_empty() {
                    fallback_dir.clone()
                } else {
                    parsed_dir
                },
                title,
                updated_unix_s: file_mtime_unix(&p),
                step_count: 0,
                source_path: p,
                tokens_in: 0,
                tokens_out: 0,
                tokens_cache_read: 0,
            });
        }
    }
    sessions
}

fn discover_cursor_sessions(home: &Path) -> Vec<SessionMeta> {
    let root = home.join(".cursor").join("chats");
    let mut files = Vec::new();
    collect_files_recursive(&root, "db", 3, &mut files);
    let mut sessions = Vec::new();
    for p in files {
        if p.file_name().and_then(|n| n.to_str()) != Some("store.db") {
            continue;
        }
        let mut id = p
            .parent()
            .and_then(|d| d.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();
        let mut directory = String::new();
        let mut title = String::new();
        let mut updated = file_mtime_unix(&p);

        if let Some(meta_path) = p.parent().map(|d| d.join("meta.json"))
            && let Ok(raw) = fs::read_to_string(&meta_path)
            && let Ok(val) = serde_json::from_str::<Value>(&raw)
        {
            if let Some(cwd) = val.get("cwd").and_then(Value::as_str) {
                directory = cwd.to_string();
            }
            if let Some(name) = val
                .get("title")
                .or_else(|| val.get("name"))
                .and_then(Value::as_str)
            {
                title = clean_single_line(name);
            }
            if let Some(ts) =
                parse_any_timestamp(val.get("updatedAt").or_else(|| val.get("createdAt")))
            {
                updated = updated.max(ts);
            }
        }

        if let Some(rows) = query_sqlite_json(&p, "SELECT key, value FROM meta LIMIT 8") {
            for row in rows {
                let Some(raw_val) = row.get("value").and_then(Value::as_str) else {
                    continue;
                };
                let Some(meta_obj) = decode_cursor_meta_json(raw_val) else {
                    continue;
                };
                if let Some(aid) = meta_obj.get("agentId").and_then(Value::as_str)
                    && !aid.is_empty()
                {
                    id = aid.to_string();
                }
                if let Some(name) = meta_obj
                    .get("name")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                {
                    title = clean_single_line(name);
                }
                if let Some(ts) = parse_any_timestamp(
                    meta_obj
                        .get("createdAtMs")
                        .or_else(|| meta_obj.get("createdAt")),
                ) {
                    updated = updated.max(ts);
                }
            }
        }

        sessions.push(SessionMeta {
            agent: "cursor".to_string(),
            id,
            directory,
            title,
            updated_unix_s: updated,
            step_count: 0,
            source_path: p,
            tokens_in: 0,
            tokens_out: 0,
            tokens_cache_read: 0,
        });
    }
    sessions
}

fn decode_cursor_meta_json(raw: &str) -> Option<Value> {
    let trimmed = raw.trim();
    if trimmed.starts_with('{') {
        return serde_json::from_str::<Value>(trimmed).ok();
    }
    let bytes = decode_hex_bytes(trimmed)?;
    let text = std::str::from_utf8(&bytes).ok()?;
    serde_json::from_str::<Value>(text).ok()
}

fn decode_hex_bytes(hex: &str) -> Option<Vec<u8>> {
    if hex.is_empty() || !hex.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    let bytes = hex.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let hi = hex_nibble(bytes[i])?;
        let lo = hex_nibble(bytes[i + 1])?;
        out.push((hi << 4) | lo);
        i += 2;
    }
    Some(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn load_cursor_transcript(db_path: &Path) -> SessionTranscript {
    let mut tr = SessionTranscript::default();
    let mut reads: Vec<String> = Vec::new();
    let mut mods: Vec<String> = Vec::new();
    // Skip binary protobuf tree nodes safely; extract plaintext Vercel AI SDK JSON leaves.
    let Some(rows) = query_sqlite_json(
        db_path,
        "SELECT rowid, CASE WHEN typeof(data)='text' THEN data WHEN typeof(data)='blob' AND substr(data,1,1)=X'7B' THEN CAST(data AS TEXT) ELSE NULL END AS data FROM blobs ORDER BY rowid ASC",
    ) else {
        return tr;
    };
    for row in rows {
        let Some(text) = row.get("data").and_then(Value::as_str) else {
            continue;
        };
        let trimmed = text.trim();
        if !trimmed.starts_with('{') {
            continue;
        }
        let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let role = val.get("role").and_then(Value::as_str).unwrap_or("");
        match role {
            "user" | "assistant" => {
                if let Some(content) = val.get("content") {
                    if let Some(t) = extract_content_value_text(Some(content)) {
                        let mapped = if role == "user" { "user" } else { "assistant" };
                        tr.turns.push(SessionTurn {
                            role: mapped,
                            text: t,
                        });
                    }
                    if let Some(arr) = content.as_array() {
                        for item in arr {
                            if item.get("type").and_then(Value::as_str) == Some("tool-call") {
                                let name =
                                    item.get("toolName").and_then(Value::as_str).unwrap_or("");
                                let args = item.get("args");
                                if let Some(cmd) = args
                                    .and_then(|a| a.get("command").or_else(|| a.get("cmd")))
                                    .and_then(Value::as_str)
                                {
                                    tr.recent_commands.push(cmd.to_string());
                                }
                                if let Some(fp) = args
                                    .and_then(|a| {
                                        a.get("path")
                                            .or_else(|| a.get("file_path"))
                                            .or_else(|| a.get("target_file"))
                                    })
                                    .and_then(Value::as_str)
                                {
                                    if name.contains("read") || name.contains("Read") {
                                        push_recent_unique(&mut reads, fp.to_string());
                                    } else {
                                        push_recent_unique(&mut mods, fp.to_string());
                                    }
                                }
                            }
                        }
                    }
                }
            }
            "tool" => {
                if let Some(arr) = val.get("content").and_then(Value::as_array) {
                    for item in arr {
                        if item.get("isError").and_then(Value::as_bool) == Some(true)
                            && let Some(err) = extract_content_value_text(item.get("result"))
                        {
                            tr.recent_errors.push(err);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    reads.reverse();
    mods.reverse();
    tr.files_read = reads;
    tr.files_modified = mods;
    trim_tail(&mut tr.recent_errors, 5);
    trim_tail(&mut tr.recent_commands, 8);
    tr
}

fn discover_openclaw_sessions(home: &Path) -> Vec<SessionMeta> {
    let root = home.join(".openclaw").join("agents");
    let mut sessions = Vec::new();

    // Modern SQLite: `~/.openclaw/agents/<agentId>/agent/openclaw-agent.sqlite`
    let mut db_files = Vec::new();
    collect_files_recursive(&root, "sqlite", 4, &mut db_files);
    for db in db_files {
        if db.file_name().and_then(|n| n.to_str()) != Some("openclaw-agent.sqlite") {
            continue;
        }
        let sql = "SELECT session_id, session_key, display_name, created_at, updated_at, transcript_updated_at FROM session_windows ORDER BY COALESCE(transcript_updated_at, updated_at, created_at) DESC LIMIT 200";
        if let Some(rows) = query_sqlite_json(&db, sql) {
            for row in rows {
                let Some(id) = row
                    .get("session_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                else {
                    continue;
                };
                let title = row
                    .get("display_name")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| row.get("session_key").and_then(Value::as_str))
                    .unwrap_or("")
                    .to_string();
                let ts = parse_any_timestamp(
                    row.get("transcript_updated_at")
                        .or_else(|| row.get("updated_at"))
                        .or_else(|| row.get("created_at")),
                )
                .unwrap_or_else(|| file_mtime_unix(&db));
                sessions.push(SessionMeta {
                    agent: "openclaw".to_string(),
                    id: id.to_string(),
                    directory: String::new(),
                    title: clean_single_line(&title),
                    updated_unix_s: ts,
                    step_count: 0,
                    source_path: db.clone(),
                    tokens_in: 0,
                    tokens_out: 0,
                    tokens_cache_read: 0,
                });
            }
        }
    }

    // Legacy JSONL fallback: `~/.openclaw/agents/<agentId>/sessions/*.jsonl`
    let mut files = Vec::new();
    collect_files_recursive(&root, "jsonl", 3, &mut files);
    for p in files {
        let id = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();
        let (title, dir) = peek_generic_title_and_dir(&p);
        sessions.push(SessionMeta {
            agent: "openclaw".to_string(),
            id,
            directory: dir,
            title,
            updated_unix_s: file_mtime_unix(&p),
            step_count: 0,
            source_path: p,
            tokens_in: 0,
            tokens_out: 0,
            tokens_cache_read: 0,
        });
    }
    sessions
}

fn load_openclaw_transcript(source_path: &Path, session_id: &str) -> SessionTranscript {
    if source_path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
        return load_generic_jsonl_transcript(source_path);
    }
    let mut tr = SessionTranscript::default();
    let qid = sql_quote(session_id);
    let sql = format!(
        "SELECT seq, event_json, message_role FROM transcript_events WHERE session_id = {qid} ORDER BY seq ASC"
    );
    let Some(rows) = query_sqlite_json(source_path, &sql) else {
        return tr;
    };
    for row in rows {
        let Some(raw) = row.get("event_json").and_then(Value::as_str) else {
            // Rows stored only in `event_zstd` are skipped gracefully.
            continue;
        };
        let Ok(val) = serde_json::from_str::<Value>(raw) else {
            continue;
        };
        let role = row
            .get("message_role")
            .and_then(Value::as_str)
            .or_else(|| val.get("role").and_then(Value::as_str))
            .unwrap_or("");
        let msg = val.get("message").unwrap_or(&val);
        if let Some(t) = extract_content_value_text(msg.get("content").or_else(|| msg.get("text")))
        {
            match role {
                "user" => tr.turns.push(SessionTurn {
                    role: "user",
                    text: t,
                }),
                "assistant" => tr.turns.push(SessionTurn {
                    role: "assistant",
                    text: t,
                }),
                _ => {}
            }
        }
    }
    tr
}

fn discover_cline_sessions(home: &Path) -> Vec<SessionMeta> {
    let data_dir = home.join(".cline").join("data");
    let sessions_dir = data_dir.join("sessions");
    let mut sessions = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();

    // Primary (zero SQLite needed!): `~/.cline/data/sessions/<id>/<id>.json` (verified on Cline 3.0.77).
    let mut json_files = Vec::new();
    collect_files_recursive(&sessions_dir, "json", 2, &mut json_files);
    for p in json_files {
        let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if fname.ends_with(".messages.json") {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&p) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        let Some(id) = val
            .get("session_id")
            .or_else(|| val.get("sessionId"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if !seen_ids.insert(id.to_string()) {
            continue;
        }
        let dir = val
            .get("cwd")
            .or_else(|| val.get("workspace_root"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let title = val
            .get("prompt")
            .and_then(Value::as_str)
            .map(clean_single_line)
            .unwrap_or_default();
        let ts = parse_any_timestamp(
            val.get("ended_at")
                .or_else(|| val.get("updated_at"))
                .or_else(|| val.get("started_at")),
        )
        .unwrap_or_else(|| file_mtime_unix(&p));
        let msg_path = p.with_file_name(format!("{id}.messages.json"));
        let source_path = if msg_path.is_file() { msg_path } else { p };
        sessions.push(SessionMeta {
            agent: "cline".to_string(),
            id: id.to_string(),
            directory: dir,
            title,
            updated_unix_s: ts,
            step_count: 0,
            source_path,
            tokens_in: 0,
            tokens_out: 0,
            tokens_cache_read: 0,
        });
    }

    // Secondary SQLite fallback: `~/.cline/data/db/sessions.db`
    let db_path = data_dir.join("db").join("sessions.db");
    if let Some(rows) = query_sqlite_json(
        &db_path,
        "SELECT session_id, cwd, workspace_root, prompt, started_at, updated_at, messages_path FROM sessions WHERE COALESCE(is_subagent, 0) = 0 ORDER BY COALESCE(updated_at, started_at) DESC LIMIT 200",
    ) {
        for row in rows {
            let Some(id) = row
                .get("session_id")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            if !seen_ids.insert(id.to_string()) {
                continue;
            }
            let dir = row
                .get("cwd")
                .or_else(|| row.get("workspace_root"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let title = row
                .get("prompt")
                .and_then(Value::as_str)
                .map(clean_single_line)
                .unwrap_or_default();
            let ts = parse_any_timestamp(row.get("updated_at").or_else(|| row.get("started_at")))
                .unwrap_or_else(|| file_mtime_unix(&db_path));
            let msg_path = row
                .get("messages_path")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .filter(|p| p.is_file())
                .unwrap_or_else(|| db_path.clone());
            sessions.push(SessionMeta {
                agent: "cline".to_string(),
                id: id.to_string(),
                directory: dir,
                title,
                updated_unix_s: ts,
                step_count: 0,
                source_path: msg_path,
                tokens_in: 0,
                tokens_out: 0,
                tokens_cache_read: 0,
            });
        }
    }

    sessions
}

fn load_cline_transcript(source_path: &Path, _session_id: &str) -> SessionTranscript {
    let mut tr = SessionTranscript::default();
    if source_path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
        return load_generic_jsonl_transcript(source_path);
    }
    let Ok(raw) = fs::read_to_string(source_path) else {
        return tr;
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return tr;
    };
    let Some(msgs) = val.get("messages").and_then(Value::as_array) else {
        return tr;
    };
    let mut reads: Vec<String> = Vec::new();
    let mut mods: Vec<String> = Vec::new();
    for m in msgs {
        let role = m.get("role").and_then(Value::as_str).unwrap_or("");
        let Some(blocks) = m.get("content").and_then(Value::as_array) else {
            continue;
        };
        for b in blocks {
            match b.get("type").and_then(Value::as_str) {
                Some("text") => {
                    if let Some(t) = b.get("text").and_then(Value::as_str) {
                        let clean = strip_cline_user_input(t);
                        if !clean.is_empty()
                            && !clean.starts_with("[SYSTEM] This run is not complete")
                        {
                            let mapped = if role == "user" { "user" } else { "assistant" };
                            tr.turns.push(SessionTurn {
                                role: mapped,
                                text: clean.to_string(),
                            });
                        }
                    }
                }
                Some("tool_use") => {
                    let name = b.get("name").and_then(Value::as_str).unwrap_or("");
                    let inp = b.get("input");
                    match name {
                        "run_commands" => {
                            if let Some(cmds) = inp
                                .and_then(|i| i.get("commands"))
                                .and_then(Value::as_array)
                            {
                                for c in cmds.iter().filter_map(Value::as_str) {
                                    tr.recent_commands.push(c.to_string());
                                }
                            }
                        }
                        "read_files" => {
                            if let Some(files) =
                                inp.and_then(|i| i.get("files")).and_then(Value::as_array)
                            {
                                for f in files {
                                    if let Some(p) = f.get("path").and_then(Value::as_str) {
                                        push_recent_unique(&mut reads, p.to_string());
                                    }
                                }
                            }
                        }
                        "write_file" | "edit_file" | "replace_in_file" | "apply_patch" => {
                            if let Some(p) = inp
                                .and_then(|i| i.get("path").or_else(|| i.get("file_path")))
                                .and_then(Value::as_str)
                            {
                                push_recent_unique(&mut mods, p.to_string());
                            }
                        }
                        "submit_and_exit" => {
                            if let Some(summary) = inp
                                .and_then(|i| i.get("summary"))
                                .and_then(Value::as_str)
                                .filter(|s| !s.trim().is_empty())
                            {
                                tr.turns.push(SessionTurn {
                                    role: "assistant",
                                    text: summary.trim().to_string(),
                                });
                            }
                        }
                        _ => {}
                    }
                }
                Some("tool_result") => {
                    if b.get("is_error").and_then(Value::as_bool) == Some(true)
                        && let Some(err) = extract_content_value_text(b.get("content"))
                    {
                        tr.recent_errors.push(err);
                    } else if let Some(arr) = b.get("content").and_then(Value::as_array) {
                        // Cline 3.0.77 reports command/file failures per entry via `success: false`.
                        for item in arr {
                            if item.get("success").and_then(Value::as_bool) == Some(false)
                                && let Some(err) = extract_content_value_text(item.get("result"))
                            {
                                tr.recent_errors.push(err);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    reads.reverse();
    mods.reverse();
    tr.files_read = reads;
    tr.files_modified = mods;
    trim_tail(&mut tr.recent_errors, 5);
    trim_tail(&mut tr.recent_commands, 8);
    tr
}

fn strip_cline_user_input(s: &str) -> &str {
    let t = s.trim();
    if let Some(pos) = t.find("<user_input")
        && let Some(gt) = t[pos..].find('>')
        && let Some(end) = t.rfind("</user_input>")
    {
        let start = pos + gt + 1;
        if start <= end {
            return t[start..end].trim();
        }
    }
    t
}

fn parse_any_timestamp(val: Option<&Value>) -> Option<i64> {
    let v = val?;
    if let Some(n) = v.as_i64() {
        return Some(if n > 10_000_000_000 { n / 1000 } else { n });
    }
    if let Some(f) = v.as_f64() {
        let n = f as i64;
        return Some(if n > 10_000_000_000 { n / 1000 } else { n });
    }
    v.as_str().and_then(parse_timestamp_to_unix)
}

fn peek_generic_title_and_dir(path: &Path) -> (String, String) {
    let mut title = String::new();
    let mut dir = String::new();
    let Ok(file) = File::open(path) else {
        return (title, dir);
    };
    for line in BufReader::new(file).lines().take(30).map_while(Result::ok) {
        let Ok(val) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if dir.is_empty()
            && let Some(c) = val
                .get("cwd")
                .or_else(|| val.get("directory"))
                .and_then(Value::as_str)
            && !c.is_empty()
        {
            dir = c.to_string();
        }
        if title.is_empty() {
            let role = val
                .get("role")
                .or_else(|| val.get("type"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if matches!(role, "user" | "USER_INPUT")
                && let Some(t) = extract_content_value_text(
                    val.get("content")
                        .or_else(|| val.get("text"))
                        .or_else(|| val.get("message").and_then(|m| m.get("content"))),
                )
            {
                title = clean_single_line(&t);
            }
        }
        if !title.is_empty() && !dir.is_empty() {
            break;
        }
    }
    (title, dir)
}

fn load_generic_jsonl_transcript(path: &Path) -> SessionTranscript {
    let mut tr = SessionTranscript::default();
    let Ok(file) = File::open(path) else {
        return tr;
    };
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let Ok(val) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let role = val
            .get("role")
            .or_else(|| val.get("type"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let text = extract_content_value_text(
            val.get("content")
                .or_else(|| val.get("text"))
                .or_else(|| val.get("message").and_then(|m| m.get("content"))),
        );
        if let Some(t) = text {
            match role {
                "user" | "USER_INPUT" => tr.turns.push(SessionTurn {
                    role: "user",
                    text: t,
                }),
                "assistant" | "PLANNER_RESPONSE" => tr.turns.push(SessionTurn {
                    role: "assistant",
                    text: t,
                }),
                _ => {}
            }
        }
    }
    tr
}

// ============================================================================
// Shared parsing & timestamp helpers
// ============================================================================

fn collect_files_recursive(dir: &Path, ext: &str, max_depth: usize, out: &mut Vec<PathBuf>) {
    if max_depth == 0 || !dir.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_files_recursive(&p, ext, max_depth - 1, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some(ext) {
            out.push(p);
        }
    }
}

fn extract_user_request_tag(content: &str) -> &str {
    if let Some((_, rest)) = content.split_once("<USER_REQUEST>")
        && let Some((inner, _)) = rest.split_once("</USER_REQUEST>")
    {
        return inner.trim();
    }
    content.trim()
}

fn extract_message_text(msg: Option<&Value>) -> Option<String> {
    let msg = msg?;
    extract_content_value_text(msg.get("content"))
}

fn extract_content_value_text(val: Option<&Value>) -> Option<String> {
    let val = val?;
    match val {
        Value::String(s) => {
            let t = s.trim();
            (!t.is_empty()).then(|| t.to_string())
        }
        Value::Array(arr) => {
            let mut parts = Vec::new();
            for item in arr {
                if let Some(s) = item.as_str() {
                    if !s.trim().is_empty() {
                        parts.push(s.trim().to_string());
                    }
                } else if matches!(
                    item.get("type").and_then(Value::as_str),
                    Some("text" | "input_text" | "output_text")
                ) && let Some(s) = item.get("text").and_then(Value::as_str)
                    && !s.trim().is_empty()
                {
                    parts.push(s.trim().to_string());
                }
            }
            (!parts.is_empty()).then(|| parts.join("\n"))
        }
        _ => None,
    }
}

fn decode_dashed_dir(encoded: &str) -> String {
    if let Some(rest) = encoded.strip_prefix('-') {
        format!("/{}", rest.replace('-', "/"))
    } else {
        encoded.to_string()
    }
}

fn unquote_json_str(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        serde_json::from_str::<String>(t).unwrap_or_else(|_| t[1..t.len() - 1].to_string())
    } else {
        t.to_string()
    }
}

fn clean_single_line(s: &str) -> String {
    let collapsed: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= 60 {
        collapsed
    } else {
        let mut out: String = collapsed.chars().take(57).collect();
        out.push_str("...");
        out
    }
}

fn trim_tail<T>(v: &mut Vec<T>, keep: usize) {
    if v.len() > keep {
        let drop_n = v.len() - keep;
        v.drain(0..drop_n);
    }
}

/// Moves `item` to the end of `list` so reversing yields most-recently-touched files first.
fn push_recent_unique(list: &mut Vec<String>, item: String) {
    if let Some(pos) = list.iter().position(|x| x == &item) {
        list.remove(pos);
    }
    list.push(item);
}

fn file_mtime_unix(path: &Path) -> i64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Parses RFC3339 / SQLite datetime strings (`YYYY-MM-DD[T ]HH:MM:SS...`) into UTC Unix seconds.
pub fn parse_timestamp_to_unix(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 {
        return None;
    }
    let y: i64 = s.get(0..4)?.parse().ok()?;
    let m: i64 = s.get(5..7)?.parse().ok()?;
    let d: i64 = s.get(8..10)?.parse().ok()?;
    let hh: i64 = s.get(11..13)?.parse().ok()?;
    let mm: i64 = s.get(14..16)?.parse().ok()?;
    let ss: i64 = s.get(17..19)?.parse().ok()?;
    let days = days_from_civil(y, m, d);
    Some(days * 86_400 + hh * 3_600 + mm * 60 + ss)
}

/// Howard Hinnant's civil-from-days inverse (UTC days since 1970-01-01).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Formats `SystemTime::now()` as Unix seconds.
pub fn now_unix_s() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
