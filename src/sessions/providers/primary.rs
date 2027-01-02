//! Primary harness session loaders: Antigravity (`agy`), Claude Code, Codex CLI, and OpenCode.

use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::Path;

use serde_json::Value;

use super::super::sqlite::{query_sqlite_json, sql_quote};
use super::{
    SessionMeta, SessionTranscript, SessionTurn, clean_single_line, collect_files_recursive,
    decode_dashed_dir, extract_content_value_text, extract_message_text, extract_user_request_tag,
    file_mtime_unix, parse_timestamp_to_unix, push_recent_unique, trim_tail, unquote_json_str,
};

// ============================================================================
// Antigravity (`agy`)
// ============================================================================

pub(super) fn discover_agy_sessions(home: &Path) -> Vec<SessionMeta> {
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
            if id.is_empty() || id.contains(['/', '\\', '\0']) || id.contains("..") {
                continue;
            }
            let tr_path = brain_dir
                .join(id)
                .join(".system_generated")
                .join("logs")
                .join("transcript.jsonl");
            if let (Ok(canon_base), Ok(canon_tr)) =
                (fs::canonicalize(&brain_dir), fs::canonicalize(&tr_path))
                && !canon_tr.starts_with(&canon_base)
            {
                continue;
            }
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

pub(super) fn parse_first_workspace_uri(raw: &str) -> Option<String> {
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

pub(super) fn strip_file_uri(uri: &str) -> String {
    if let Some(rest) = uri.strip_prefix("file://") {
        let decoded = percent_decode_path(rest);
        // Handle Windows `file:///C:/...` (including Electron-encoded `file:///c%3A/...`) cleanly.
        let bytes = decoded.as_bytes();
        if bytes.len() >= 3
            && bytes[0] == b'/'
            && bytes[1].is_ascii_alphabetic()
            && bytes[2] == b':'
        {
            return decoded[1..].to_string();
        }
        return decoded;
    }
    uri.to_string()
}

fn percent_decode_path(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
            && let Ok(byte) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(super) fn peek_agy_title_and_dir(tr_path: &Path) -> (String, String) {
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

pub(super) fn load_agy_transcript(path: &Path) -> SessionTranscript {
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

pub(super) fn discover_claude_sessions(home: &Path) -> Vec<SessionMeta> {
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

pub(super) fn peek_claude_meta(path: &Path, fallback_dir: &str) -> (String, String, i64, usize) {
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

pub(super) fn load_claude_transcript(path: &Path) -> SessionTranscript {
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

pub(super) fn discover_codex_sessions(home: &Path) -> Vec<SessionMeta> {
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

pub(super) fn peek_codex_meta(path: &Path) -> (String, String, String, i64, usize) {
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

pub(super) fn load_codex_transcript(path: &Path) -> SessionTranscript {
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

pub(super) fn discover_opencode_sessions(home: &Path) -> Vec<SessionMeta> {
    let xdg_db = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(|base| {
            std::path::PathBuf::from(base)
                .join("opencode")
                .join("opencode.db")
        })
        .filter(|p| p.is_file());
    let db_path = xdg_db.unwrap_or_else(|| {
        home.join(".local")
            .join("share")
            .join("opencode")
            .join("opencode.db")
    });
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

pub(super) fn load_opencode_transcript(db_path: &Path, session_id: &str) -> SessionTranscript {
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
                    .and_then(|s| s.get("error"))
                    .and_then(|e| {
                        e.as_str().map(str::to_string).or_else(|| {
                            e.get("message").and_then(Value::as_str).map(str::to_string)
                        })
                    })
                    .or_else(|| {
                        state
                            .and_then(|s| s.get("content"))
                            .and_then(|c| extract_content_value_text(Some(c)))
                    })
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
