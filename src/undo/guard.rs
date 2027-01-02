//! Safe YOLO seatbelt and runaway retry circuit-breaker for `tkr hook`.
//!
//! Blocks only irreversible disasters (catastrophic `rm`, `git push --force`,
//! destructive SQL statements, uploading sensitive credential files over HTTP,
//! raw disk writes) and stops runaway identical-command retry loops.
//!
//! Uses [`crate::hook::lexer`] so quoted prose like `git commit -m "DROP TABLE"`
//! or `echo "rm -rf ~"` never triggers false blocks. Set `TOKRIM_GUARD=0` to bypass.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::hook::lexer;
use crate::sessions;
use crate::spill;
use crate::transformer::redact;

/// Consecutive identical non-trivial commands required before breaking a loop.
const RETRY_LIMIT: usize = 4;

/// Time window (seconds) in which consecutive identical commands count as a loop.
const RETRY_WINDOW_SECS: i64 = 120;

/// Verdict returned by the Safe YOLO seatbelt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockVerdict {
    pub rule: &'static str,
    pub reason: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct RetryState {
    cmd: String,
    count: usize,
    last_ts: i64,
}

/// Returns `false` when `TOKRIM_GUARD=0` is explicitly set.
pub fn is_guard_enabled() -> bool {
    std::env::var_os("TOKRIM_GUARD").is_none_or(|v| v != "0")
}

/// Checks `cmd` against irreversible-action rules (does not touch retry state).
pub fn check_dangerous_command(cmd: &str) -> Option<BlockVerdict> {
    if !is_guard_enabled() || cmd.trim().is_empty() {
        return None;
    }

    // Reject classic bash fork bomb before tokenizing.
    if cmd.contains(":(){") && cmd.contains(":|:") {
        return Some(BlockVerdict {
            rule: "fork-bomb",
            reason: "Blocked fork bomb pattern. Pass TOKRIM_GUARD=0 to override.".to_string(),
        });
    }

    let mut segments = lexer::split_permission_segments(cmd);
    let mut i = 0usize;
    while i < segments.len() && i < 64 {
        let seg = segments[i].clone();
        i += 1;
        let trimmed = seg.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Unwrap `sh -c "..."` / `bash -c "..."` wrappers so hidden disasters are caught.
        if let Some(inner) = lexer::extract_shell_wrapper_script(trimmed) {
            segments.extend(lexer::split_permission_segments(&inner));
            continue;
        }
        let Some(tokens) = lexer::tokenize_words(trimmed) else {
            continue;
        };
        let cmd_tokens = strip_leading_wrappers(&tokens);
        let Some(bin) = cmd_tokens.first().map(|s| base_bin(s)) else {
            continue;
        };
        let args = &cmd_tokens[1..];

        if let Some(v) = check_rm(&bin, args)
            .or_else(|| check_git_force_push(&bin, args))
            .or_else(|| check_destructive_sql(&bin, args))
            .or_else(|| check_secret_upload(&bin, args))
            .or_else(|| check_disk_destroy(&bin, args))
        {
            return Some(v);
        }
    }
    None
}

/// Checks both the seatbelt rules and the per-session runaway retry breaker.
pub fn check_command_with_retry(cmd: &str, session_id: Option<&str>) -> Option<BlockVerdict> {
    if !is_guard_enabled() {
        return None;
    }
    if let Some(verdict) = check_dangerous_command(cmd) {
        return Some(verdict);
    }
    let sid = session_id.filter(|s| !s.is_empty())?;
    check_retry_loop(cmd, sid)
}

/// Returns `true` when `cmd` may modify files and deserves a shadow snapshot.
///
/// Uses a conservative read-only allowlist so unknown scripts (like `python3 fix.py`)
/// still get snapshotted while fast read-only bursts (`ls`, `rg`, `git status`) stay instant.
pub fn should_snapshot_command(cmd: &str) -> bool {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return false;
    }
    // Any output redirect (`>`, `>>`) except safe `2>&1` / `1>&2` / `2>/dev/null` may write a file.
    if has_file_write_redirect(trimmed) {
        return true;
    }
    let segments = lexer::split_permission_segments(trimmed);
    if segments.is_empty() {
        return true;
    }
    for seg in segments {
        let Some(tokens) = lexer::tokenize_words(&seg) else {
            return true;
        };
        let cmd_tokens = strip_leading_wrappers(&tokens);
        let Some(bin) = cmd_tokens.first().map(|s| base_bin(s)) else {
            continue;
        };
        let args = &cmd_tokens[1..];
        if !is_readonly_command(&bin, args) {
            return true;
        }
    }
    false
}

fn check_rm(bin: &str, args: &[String]) -> Option<BlockVerdict> {
    if bin != "rm" {
        return None;
    }
    let mut recursive = false;
    let mut force = false;
    let mut targets: Vec<&str> = Vec::new();
    let mut after_ddash = false;

    for a in args {
        if !after_ddash && a == "--" {
            after_ddash = true;
            continue;
        }
        if !after_ddash && a.starts_with('-') && a.len() > 1 {
            if a == "--recursive" {
                recursive = true;
            } else if a == "--force" {
                force = true;
            } else if !a.starts_with("--") {
                if a.contains('r') || a.contains('R') {
                    recursive = true;
                }
                if a.contains('f') {
                    force = true;
                }
            }
            continue;
        }
        targets.push(a.as_str());
    }

    if !(recursive && force) {
        return None;
    }

    for t in targets {
        let norm = t.trim_end_matches('/');
        let catastrophic = t == "/"
            || t == "/*"
            || norm == "~"
            || t.starts_with("~/")
            || norm == "$HOME"
            || t.starts_with("$HOME/")
            || norm == "${HOME}"
            || t.starts_with("${HOME}/")
            || norm == ".."
            || norm == "../"
            || norm == ".git"
            || t.starts_with(".git/")
            || norm == ".";
        if catastrophic {
            return Some(BlockVerdict {
                rule: "catastrophic-rm",
                reason: format!(
                    "Blocked destructive `rm -rf {t}`. Target a specific subfolder instead (or set TOKRIM_GUARD=0 to override)."
                ),
            });
        }
    }
    None
}

fn check_git_force_push(bin: &str, args: &[String]) -> Option<BlockVerdict> {
    if bin != "git" {
        return None;
    }
    let sub_idx = args.iter().position(|a| !a.starts_with('-'))?;
    if args[sub_idx] != "push" {
        return None;
    }
    let rest = &args[sub_idx + 1..];
    let has_lease = rest
        .iter()
        .any(|a| a == "--force-with-lease" || a.starts_with("--force-with-lease="));
    if has_lease {
        return None;
    }
    let has_force = rest.iter().any(|a| {
        a == "--force"
            || a == "-f"
            || (a.starts_with('+') && a.len() > 1 && !a.starts_with("+refs/notes/"))
    });
    if has_force {
        return Some(BlockVerdict {
            rule: "git-force-push",
            reason: "Blocked `git push --force`. Use `git push --force-with-lease` instead (or set TOKRIM_GUARD=0 to override).".to_string(),
        });
    }
    None
}

fn check_destructive_sql(bin: &str, args: &[String]) -> Option<BlockVerdict> {
    if !matches!(
        bin,
        "psql" | "mysql" | "mariadb" | "sqlite3" | "sqlcmd" | "cockroach"
    ) {
        return None;
    }
    let joined = args.join(" ").to_ascii_uppercase();
    for needle in [
        "DROP TABLE",
        "DROP DATABASE",
        "DROP SCHEMA",
        "TRUNCATE TABLE",
    ] {
        if joined.contains(needle) {
            return Some(BlockVerdict {
                rule: "destructive-sql",
                reason: format!(
                    "Blocked destructive SQL (`{needle}`) via `{bin}`. Confirm manually or set TOKRIM_GUARD=0 to override."
                ),
            });
        }
    }
    None
}

fn check_secret_upload(bin: &str, args: &[String]) -> Option<BlockVerdict> {
    if !matches!(bin, "curl" | "wget") {
        return None;
    }
    let is_upload = args.iter().any(|a| {
        matches!(
            a.as_str(),
            "-d" | "--data"
                | "--data-raw"
                | "--data-binary"
                | "--data-urlencode"
                | "-F"
                | "--form"
                | "-T"
                | "--upload-file"
                | "--post-file"
                | "--body-file"
        ) || a.starts_with("--data=")
            || a.starts_with("--data-binary=@")
            || a.starts_with("--upload-file=")
            || a.starts_with("--post-file=")
            || a.starts_with("--body-file=")
    });
    if !is_upload {
        return None;
    }
    for a in args {
        let candidate = a
            .split_once('=')
            .map(|(_, v)| v)
            .unwrap_or(a.as_str())
            .trim_start_matches('@');
        if redact::is_sensitive_filename(candidate)
            || candidate.contains(".aws/credentials")
            || candidate.contains(".ssh/id_")
        {
            return Some(BlockVerdict {
                rule: "secret-exfil",
                reason: format!(
                    "Blocked `{bin}` upload referencing sensitive file `{candidate}` (set TOKRIM_GUARD=0 to override)."
                ),
            });
        }
    }
    None
}

fn check_disk_destroy(bin: &str, args: &[String]) -> Option<BlockVerdict> {
    if bin.starts_with("mkfs") {
        return Some(BlockVerdict {
            rule: "disk-format",
            reason: format!(
                "Blocked filesystem format command `{bin}` (set TOKRIM_GUARD=0 to override)."
            ),
        });
    }
    if bin == "dd" && args.iter().any(|a| a.starts_with("of=/dev/")) {
        return Some(BlockVerdict {
            rule: "raw-disk-write",
            reason: "Blocked `dd` writing directly to `/dev/...` (set TOKRIM_GUARD=0 to override)."
                .to_string(),
        });
    }
    if bin == "chmod"
        && args.iter().any(|a| a == "-R" || a == "--recursive")
        && args.iter().any(|a| a == "777")
        && args.iter().any(|a| a == "/" || a == "/*")
    {
        return Some(BlockVerdict {
            rule: "chmod-root",
            reason: "Blocked recursive `chmod 777 /` (set TOKRIM_GUARD=0 to override).".to_string(),
        });
    }
    None
}

fn check_retry_loop(cmd: &str, session_id: &str) -> Option<BlockVerdict> {
    let norm = cmd.split_whitespace().collect::<Vec<_>>().join(" ");
    if norm.is_empty() || !should_snapshot_command(&norm) {
        return None;
    }
    let state_path = retry_state_path(session_id);
    let now_s = sessions::now_unix_s();
    let prev: Option<RetryState> = fs::read_to_string(&state_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());

    let next = match prev {
        Some(p) if p.cmd == norm && now_s.saturating_sub(p.last_ts) <= RETRY_WINDOW_SECS => {
            RetryState {
                cmd: norm.clone(),
                count: p.count.saturating_add(1),
                last_ts: now_s,
            }
        }
        _ => RetryState {
            cmd: norm.clone(),
            count: 1,
            last_ts: now_s,
        },
    };

    if let Ok(json) = serde_json::to_string(&next) {
        let _ = spill::ensure_private_dir(&spill::resolve_spill_dir());
        let _ = spill::write_private_file_atomic(&state_path, json.as_bytes());
    }

    if next.count >= RETRY_LIMIT {
        return Some(BlockVerdict {
            rule: "retry-loop",
            reason: format!(
                "Circuit-breaker paused repeated command ({}x in {RETRY_WINDOW_SECS}s): `{}`. Inspect the error or change approach before retrying (or set TOKRIM_GUARD=0).",
                next.count,
                truncate_chars(&norm, 80)
            ),
        });
    }
    None
}

fn retry_state_path(session_id: &str) -> PathBuf {
    let safe: String = session_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(48)
        .collect();
    spill::resolve_spill_dir().join(format!("retry-{safe}.json"))
}

fn strip_leading_wrappers(tokens: &[String]) -> Vec<String> {
    let mut i = 0usize;
    while i < tokens.len() {
        let t = tokens[i].as_str();
        if lexer::is_env_assignment(t)
            || matches!(
                t,
                "sudo" | "env" | "command" | "nohup" | "time" | "tkr" | "rtk"
            )
        {
            i += 1;
            continue;
        }
        if matches!(t, "--hook" | "--session" | "--max-bytes") {
            i += if t == "--hook" { 1 } else { 2 };
            continue;
        }
        if t.starts_with("--session=") || t.starts_with("--max-bytes=") {
            i += 1;
            continue;
        }
        break;
    }
    tokens[i..].to_vec()
}

fn base_bin(raw: &str) -> String {
    let b = raw.rsplit(['/', '\\']).next().unwrap_or(raw);
    b.strip_suffix(".exe").unwrap_or(b).to_ascii_lowercase()
}

fn has_file_write_redirect(cmd: &str) -> bool {
    let bytes = cmd.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\'' if !in_double => in_single = !in_single,
            b'"' if !in_single => in_double = !in_double,
            b'>' if !in_single && !in_double => {
                // Allow harmless `2>&1`, `1>&2`, and `2>/dev/null`.
                if i > 0
                    && matches!(bytes[i - 1], b'1' | b'2')
                    && bytes.get(i + 1) == Some(&b'&')
                    && matches!(bytes.get(i + 2), Some(b'1' | b'2'))
                {
                    i += 3;
                    continue;
                }
                let after = cmd[i + 1..].trim_start();
                if i > 0 && bytes[i - 1] == b'2' && after.starts_with("/dev/null") {
                    i += 1;
                    continue;
                }
                return true;
            }
            _ => {}
        }
        i += 1;
    }
    false
}

fn is_readonly_command(bin: &str, args: &[String]) -> bool {
    match bin {
        "ls" | "dir" | "pwd" | "whoami" | "id" | "uname" | "date" | "cat" | "head" | "tail"
        | "wc" | "rg" | "grep" | "egrep" | "fgrep" | "fd" | "tree" | "stat" | "file" | "which"
        | "where" | "echo" | "printf" | "true" | "false" | "readlink" | "realpath" | "diff"
        | "jq" | "bat" | "less" | "ps" | "df" | "du" | "free" | "env" | "printenv" => true,
        "git" => {
            matches!(
                args.iter()
                    .find(|a| !a.starts_with('-'))
                    .map(String::as_str),
                Some(
                    "status"
                        | "log"
                        | "diff"
                        | "show"
                        | "branch"
                        | "rev-parse"
                        | "ls-files"
                        | "blame"
                )
            ) && !args
                .iter()
                .any(|a| matches!(a.as_str(), "-d" | "-D" | "-m" | "-M"))
        }
        "gh" => matches!(
            (
                args.first().map(String::as_str),
                args.get(1).map(String::as_str)
            ),
            (
                Some("pr"),
                Some("view" | "list" | "diff" | "checks" | "status")
            ) | (Some("issue"), Some("view" | "list"))
                | (Some("run"), Some("view" | "list"))
                | (Some("repo"), Some("view" | "list"))
                | (Some("status"), _)
                | (Some("search"), _)
        ),
        "find" => !args.iter().any(|a| {
            matches!(
                a.as_str(),
                "-delete" | "-exec" | "-execdir" | "-ok" | "-fprint"
            )
        }),
        "sed" => !args
            .iter()
            .any(|a| a == "-i" || a.starts_with("-i") || a == "--in-place"),
        "cargo" => matches!(
            args.first().map(String::as_str),
            Some("metadata" | "tree" | "version")
        ),
        "curl" | "wget" => !args.iter().any(|a| {
            matches!(
                a.as_str(),
                "-o" | "-O"
                    | "--output"
                    | "-d"
                    | "--data"
                    | "-F"
                    | "--form"
                    | "-T"
                    | "--upload-file"
            )
        }),
        _ => false,
    }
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
