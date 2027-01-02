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

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

mod primary;
mod secondary;

use primary::{
    discover_agy_sessions, discover_claude_sessions, discover_codex_sessions,
    discover_opencode_sessions, load_agy_transcript, load_claude_transcript, load_codex_transcript,
    load_opencode_transcript,
};
use secondary::{
    discover_cline_sessions, discover_copilot_sessions, discover_cursor_sessions,
    discover_gemini_sessions, discover_openclaw_sessions, discover_pi_sessions,
    load_cline_transcript, load_copilot_transcript, load_cursor_transcript,
    load_generic_jsonl_transcript, load_openclaw_transcript,
};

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
        "Read {} and continue from the current git state.",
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
// Shared parsing & timestamp helpers
// ============================================================================

pub(super) fn collect_files_recursive(
    dir: &Path,
    ext: &str,
    max_depth: usize,
    out: &mut Vec<PathBuf>,
) {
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

pub(super) fn extract_user_request_tag(content: &str) -> &str {
    if let Some((_, rest)) = content.split_once("<USER_REQUEST>")
        && let Some((inner, _)) = rest.split_once("</USER_REQUEST>")
    {
        return inner.trim();
    }
    content.trim()
}

pub(super) fn extract_message_text(msg: Option<&Value>) -> Option<String> {
    let msg = msg?;
    extract_content_value_text(msg.get("content"))
}

pub(super) fn extract_content_value_text(val: Option<&Value>) -> Option<String> {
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

pub(super) fn decode_dashed_dir(encoded: &str) -> String {
    if let Some(rest) = encoded.strip_prefix('-') {
        format!("/{}", rest.replace('-', "/"))
    } else {
        encoded.to_string()
    }
}

pub(super) fn unquote_json_str(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        serde_json::from_str::<String>(t).unwrap_or_else(|_| t[1..t.len() - 1].to_string())
    } else {
        t.to_string()
    }
}

pub(super) fn clean_single_line(s: &str) -> String {
    let collapsed: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= 60 {
        collapsed
    } else {
        let mut out: String = collapsed.chars().take(57).collect();
        out.push_str("...");
        out
    }
}

pub(super) fn trim_tail<T>(v: &mut Vec<T>, keep: usize) {
    if v.len() > keep {
        let drop_n = v.len() - keep;
        v.drain(0..drop_n);
    }
}

/// Moves `item` to the end of `list` so reversing yields most-recently-touched files first.
pub(super) fn push_recent_unique(list: &mut Vec<String>, item: String) {
    if let Some(pos) = list.iter().position(|x| x == &item) {
        list.remove(pos);
    }
    list.push(item);
}

pub(super) fn file_mtime_unix(path: &Path) -> i64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Parses RFC3339 / SQLite datetime strings (`YYYY-MM-DD[T ]HH:MM:SS[Z|+HH:MM|-HH:MM]`) into UTC Unix seconds.
pub fn parse_timestamp_to_unix(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let y: i64 = s.get(0..4)?.parse().ok()?;
    let m: i64 = s.get(5..7)?.parse().ok()?;
    let d: i64 = s.get(8..10)?.parse().ok()?;
    let hh: i64 = s.get(11..13)?.parse().ok()?;
    let mm: i64 = s.get(14..16)?.parse().ok()?;
    let ss: i64 = s.get(17..19)?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    let days = days_from_civil(y, m, d);
    let mut epoch = days * 86_400 + hh * 3_600 + mm * 60 + ss;

    // Apply optional RFC 3339 timezone offset (`+05:30`, `-08:00`, `+0530`) after fractional seconds.
    let mut tail = &s[19..];
    if let Some(after_dot) = tail.strip_prefix('.') {
        let frac_len = after_dot.bytes().take_while(u8::is_ascii_digit).count();
        tail = &after_dot[frac_len..];
    }
    if let Some(sign) = tail.as_bytes().first().copied()
        && (sign == b'+' || sign == b'-')
    {
        let off = &tail[1..];
        let (oh, om): (i64, i64) = if let Some((h, m_str)) = off.split_once(':') {
            (
                h.parse().ok()?,
                m_str.get(..2).unwrap_or(m_str).parse().ok()?,
            )
        } else if off.len() >= 4 && off.as_bytes()[..4].iter().all(u8::is_ascii_digit) {
            (off[..2].parse().ok()?, off[2..4].parse().ok()?)
        } else {
            return Some(epoch);
        };
        let delta = oh * 3_600 + om * 60;
        if sign == b'+' {
            epoch -= delta;
        } else {
            epoch += delta;
        }
    }
    Some(epoch)
}

/// Howard Hinnant's civil-from-days inverse (UTC days since 1970-01-01).
pub(super) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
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
