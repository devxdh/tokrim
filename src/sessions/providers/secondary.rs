//! Secondary harness session loaders: Copilot CLI, Gemini CLI, Pi, Cursor, OpenClaw, and Cline.

use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::super::sqlite::{query_sqlite_json, sql_quote};
use super::{
    SessionMeta, SessionTranscript, SessionTurn, clean_single_line, collect_files_recursive,
    decode_dashed_dir, extract_content_value_text, file_mtime_unix, parse_timestamp_to_unix,
    push_recent_unique, trim_tail,
};

// ============================================================================
// Secondary Harnesses (`copilot`, `gemini`, `pi`, `cursor`, `openclaw`, `cline`)
// ============================================================================

pub(super) fn discover_copilot_sessions(home: &Path) -> Vec<SessionMeta> {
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

pub(super) fn load_copilot_transcript(path: &Path) -> SessionTranscript {
    load_generic_jsonl_transcript(path)
}

pub(super) fn discover_gemini_sessions(home: &Path) -> Vec<SessionMeta> {
    let root = home.join(".gemini").join("tmp");
    let mut files = Vec::new();
    collect_files_recursive(&root, "jsonl", 3, &mut files);
    collect_files_recursive(&root, "json", 3, &mut files);
    let mut sessions = Vec::new();
    for p in files {
        if !p.components().any(|c| c.as_os_str() == "chats") {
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

pub(super) fn discover_pi_sessions(home: &Path) -> Vec<SessionMeta> {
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
        // Pi wraps dashed directory names in `--<path>--`; preserve one leading `-` for `decode_dashed_dir`.
        let trimmed = encoded.trim_matches('-');
        let fallback_dir = if trimmed.is_empty() {
            String::new()
        } else {
            decode_dashed_dir(&format!("-{trimmed}"))
        };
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

pub(super) fn discover_cursor_sessions(home: &Path) -> Vec<SessionMeta> {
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

pub(super) fn decode_cursor_meta_json(raw: &str) -> Option<Value> {
    let trimmed = raw.trim();
    if trimmed.starts_with('{') {
        return serde_json::from_str::<Value>(trimmed).ok();
    }
    let bytes = decode_hex_bytes(trimmed)?;
    let text = std::str::from_utf8(&bytes).ok()?;
    serde_json::from_str::<Value>(text).ok()
}

pub(super) fn decode_hex_bytes(hex: &str) -> Option<Vec<u8>> {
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

pub(super) fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub(super) fn load_cursor_transcript(db_path: &Path) -> SessionTranscript {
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
                                    let low_name = name.to_ascii_lowercase();
                                    if low_name.contains("edit")
                                        || low_name.contains("write")
                                        || low_name.contains("replace")
                                        || low_name.contains("patch")
                                        || low_name.contains("create")
                                        || low_name.contains("delete")
                                    {
                                        push_recent_unique(&mut mods, fp.to_string());
                                    } else {
                                        push_recent_unique(&mut reads, fp.to_string());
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

pub(super) fn discover_openclaw_sessions(home: &Path) -> Vec<SessionMeta> {
    let root = home.join(".openclaw").join("agents");
    let mut sessions = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();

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
                if !seen_ids.insert(id.to_string()) {
                    continue;
                }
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
        if !seen_ids.insert(id.clone()) {
            continue;
        }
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

pub(super) fn load_openclaw_transcript(source_path: &Path, session_id: &str) -> SessionTranscript {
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

pub(super) fn discover_cline_sessions(home: &Path) -> Vec<SessionMeta> {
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
        if id.contains(['/', '\\', '\0']) || id.contains("..") {
            continue;
        }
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
            if id.contains(['/', '\\', '\0']) || id.contains("..") {
                continue;
            }
            let msg_path = row
                .get("messages_path")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .filter(|p| {
                    p.is_file()
                        && p.extension().and_then(|e| e.to_str()).is_some_and(|ext| {
                            ext.eq_ignore_ascii_case("json") || ext.eq_ignore_ascii_case("jsonl")
                        })
                        && fs::canonicalize(p).is_ok_and(|cp| cp.starts_with(&data_dir))
                })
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

pub(super) fn load_cline_transcript(source_path: &Path, _session_id: &str) -> SessionTranscript {
    let mut tr = SessionTranscript::default();
    if matches!(
        source_path.extension().and_then(|e| e.to_str()),
        Some("db" | "sqlite" | "sqlite3")
    ) {
        return tr;
    }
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

pub(super) fn strip_cline_user_input(s: &str) -> &str {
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

pub(super) fn parse_any_timestamp(val: Option<&Value>) -> Option<i64> {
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

pub(super) fn peek_generic_title_and_dir(path: &Path) -> (String, String) {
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

pub(super) fn load_generic_jsonl_transcript(path: &Path) -> SessionTranscript {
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
