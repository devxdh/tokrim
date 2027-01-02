//! Hook and plugin installers for Antigravity (`agy`), Claude Code (`claude`),
//! Cursor (`cursor`), OpenAI Codex CLI (`codex`), OpenCode (`opencode`), and Pi (`pi`).

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::{AgentTarget, InitOutcome};
use crate::runner;

mod plugins;
mod primary;

use plugins::{
    apply_hook_cline, apply_hook_copilot, apply_hook_gemini, apply_plugin_openclaw,
    apply_plugin_opencode, apply_plugin_pi,
};
pub(super) use primary::write_agy_plugin_manifest;
use primary::{apply_hook_agy, apply_hook_claude, apply_hook_codex, apply_hook_cursor};

/// Resolves a stable absolute path to the `tkr` binary (falling back to `"tkr"`).
pub fn resolve_tkr_binary_path() -> String {
    find_stable_tkr_path()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "tkr".to_string())
}

/// Resolves a stable path to the `tkr` binary for non-interactive `PreToolUse` hooks
/// (`sh -c ...` on Unix, `cmd /C` / PowerShell on Windows), avoiding versioned Cellar symlinks.
pub fn resolve_tkr_hook_command(hook_target: &str) -> String {
    format_hook_command(&resolve_tkr_binary_path(), hook_target, cfg!(windows))
}

/// Formats a hook command string for POSIX (`windows = false`) or Windows (`windows = true`).
///
/// Why: On Windows, every absolute path contains `\`. Doubling backslashes to `\\` breaks
/// `cmd.exe` and PowerShell because `\` is not an escape character inside Windows quotes.
pub fn format_hook_command(bin: &str, hook_target: &str, windows: bool) -> String {
    if windows {
        let needs_quote = bin.contains(|c: char| {
            c.is_whitespace() || matches!(c, '$' | '`' | '&' | '(' | ')' | '"' | '\'')
        });
        if needs_quote {
            format!("\"{}\" hook {}", bin, hook_target)
        } else {
            format!("{} hook {}", bin, hook_target)
        }
    } else {
        let needs_quote =
            bin.contains(|c: char| c.is_whitespace() || matches!(c, '$' | '`' | '\\' | '"' | '\''));
        if needs_quote {
            let escaped = bin
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('$', "\\$")
                .replace('`', "\\`");
            format!("\"{}\" hook {}", escaped, hook_target)
        } else {
            format!("{} hook {}", bin, hook_target)
        }
    }
}

/// Formats a hook command specifically for PowerShell (uses `& '...'` single quotes on Windows
/// so `$` or backticks in binary paths are never expanded).
pub(crate) fn format_powershell_hook_command(bin: &str, hook_target: &str) -> String {
    if cfg!(windows) {
        let needs_quote = bin.chars().any(|c| {
            c.is_whitespace() || matches!(c, '"' | '\'' | '$' | '`' | '&' | ';' | '(' | ')')
        });
        if needs_quote {
            let escaped = bin.replace('\'', "''");
            return format!("& '{}' hook {}", escaped, hook_target);
        }
    }
    format_hook_command(bin, hook_target, cfg!(windows))
}

/// Returns true on Windows when a stored hook command string contains doubled backslashes
/// (`C:\\Users\\...\\tkr.exe`) written by older versions of `resolve_tkr_hook_command`.
pub(super) fn entry_has_doubled_windows_backslash(val: &Value, hook_target: &str) -> bool {
    match val {
        Value::String(s) => {
            s.contains("\\\\") && has_hook_command(&json!(s).to_string(), hook_target)
        }
        Value::Array(arr) => arr
            .iter()
            .any(|v| entry_has_doubled_windows_backslash(v, hook_target)),
        Value::Object(map) => map
            .values()
            .any(|v| entry_has_doubled_windows_backslash(v, hook_target)),
        _ => false,
    }
}

fn is_stable_exe_path(p: &Path) -> bool {
    let s = p.to_string_lossy();
    p.file_stem().and_then(|st| st.to_str()) == Some("tkr")
        && !s.contains("/Cellar/")
        && !s.contains("\\Cellar\\")
        && !s.contains("/linuxbrew/")
        && !s.contains("/target/debug/")
        && !s.contains("\\target\\debug\\")
}

fn find_stable_tkr_path() -> Option<PathBuf> {
    // Prefer the running binary when it lives at a stable location (e.g. ~/.cargo/bin,
    // ~/.local/bin, or target/release) so `tkr init --hook` always wires the exact binary
    // the user invoked. Fall back to `$PATH` for versioned Homebrew Cellar or debug paths.
    if let Ok(exe) = env::current_exe()
        && is_stable_exe_path(&exe)
    {
        return Some(exe);
    }

    if let Some(path_var) = env::var_os("PATH") {
        for dir in env::split_paths(&path_var) {
            #[cfg(windows)]
            {
                let with_exe = dir.join("tkr.exe");
                if runner::is_executable(&with_exe) {
                    return Some(with_exe);
                }
            }
            let direct = dir.join("tkr");
            if runner::is_executable(&direct) {
                return Some(direct);
            }
        }
    }

    env::current_exe()
        .ok()
        .filter(|p| p.file_stem().and_then(|s| s.to_str()) == Some("tkr"))
}

/// Relative path to OpenCode's native plugin file under `$HOME`.
pub(super) const OPENCODE_PLUGIN_REL_PATH: &str = ".config/opencode/plugins/tokrim.ts";

/// Relative path to Pi's native global extension file under `$HOME`.
pub(super) const PI_EXTENSION_REL_PATH: &str = ".pi/agent/extensions/tokrim.ts";

/// Relative directory for OpenClaw's native plugin under `$HOME`.
pub(super) const OPENCLAW_PLUGIN_REL_DIR: &str = ".openclaw/extensions/tokrim";

/// Relative path to Cline CLI's executable global PreToolUse hook script.
pub(super) const CLINE_HOOK_REL_PATH: &str = ".cline/hooks/PreToolUse";

/// Marker comment placed in Cline's executable hook so `--remove` only removes ours.
const CLINE_HOOK_MARKER: &str = "# tokrim-managed-hook";

/// Installs the command-rewriting hook or plugin for supported agents.
pub fn apply_hook(home: &Path, target: AgentTarget, dry_run: bool) -> io::Result<InitOutcome> {
    match target {
        AgentTarget::Agy => apply_hook_agy(home, dry_run),
        AgentTarget::Claude => apply_hook_claude(home, dry_run),
        AgentTarget::Cursor => apply_hook_cursor(home, dry_run),
        AgentTarget::Codex => apply_hook_codex(home, dry_run),
        AgentTarget::GeminiCli => apply_hook_gemini(home, dry_run),
        AgentTarget::Copilot => apply_hook_copilot(home, dry_run),
        AgentTarget::OpenClaw => apply_plugin_openclaw(home, dry_run),
        AgentTarget::Cline => apply_hook_cline(home, dry_run),
        AgentTarget::OpenCode => apply_plugin_opencode(home, dry_run),
        AgentTarget::Pi => apply_plugin_pi(home, dry_run),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "agent does not support PreToolUse hooks",
        )),
    }
}

/// Removes the `tokrim` hook entry or plugin file for supported agents without
/// disturbing other hooks configured by the user.
pub fn remove_hook(home: &Path, target: AgentTarget, dry_run: bool) -> io::Result<InitOutcome> {
    match target {
        AgentTarget::Agy => {
            let p = home
                .join(".gemini")
                .join("config")
                .join("plugins")
                .join("tokrim")
                .join("hooks.json");
            remove_file_if_present(&p, dry_run)
        }
        AgentTarget::Claude => {
            let path = home.join(".claude").join("settings.json");
            let pre = remove_hook_from_array(&path, &["hooks", "PreToolUse"], "claude", dry_run)?;
            let post = remove_hook_from_array(&path, &["hooks", "PostToolUse"], "post", dry_run)?;
            let post_fail = remove_hook_from_array(
                &path,
                &["hooks", "PostToolUseFailure"],
                "post-failure",
                dry_run,
            )?;
            let start = remove_hook_from_array(
                &path,
                &["hooks", "SessionStart"],
                "session-start",
                dry_run,
            )?;
            if matches!(pre, InitOutcome::Removed(_) | InitOutcome::WouldModify(_)) {
                Ok(pre)
            } else if matches!(post, InitOutcome::Removed(_) | InitOutcome::WouldModify(_)) {
                Ok(post)
            } else if matches!(
                post_fail,
                InitOutcome::Removed(_) | InitOutcome::WouldModify(_)
            ) {
                Ok(post_fail)
            } else {
                Ok(start)
            }
        }
        AgentTarget::Cursor => {
            let path = home.join(".cursor").join("hooks.json");
            let pre = remove_hook_from_array(
                &path,
                &["hooks", "beforeShellExecution"],
                "cursor",
                dry_run,
            )?;
            let post =
                remove_hook_from_array(&path, &["hooks", "postToolUse"], "post-cursor", dry_run)?;
            if matches!(pre, InitOutcome::Removed(_) | InitOutcome::WouldModify(_)) {
                Ok(pre)
            } else {
                Ok(post)
            }
        }
        AgentTarget::Codex => {
            let path = home.join(".codex").join("hooks.json");
            let nested = remove_hook_from_array(&path, &["hooks", "PreToolUse"], "codex", dry_run)?;
            let start = remove_hook_from_array(
                &path,
                &["hooks", "SessionStart"],
                "session-start",
                dry_run,
            )?;
            let legacy = remove_hook_from_array(&path, &["PreToolUse"], "codex", dry_run)?;
            if matches!(
                nested,
                InitOutcome::Removed(_) | InitOutcome::WouldModify(_)
            ) {
                Ok(nested)
            } else if matches!(start, InitOutcome::Removed(_) | InitOutcome::WouldModify(_)) {
                Ok(start)
            } else {
                Ok(legacy)
            }
        }
        AgentTarget::GeminiCli => {
            let p = home.join(".gemini").join("settings.json");
            let pre = remove_hook_from_array(&p, &["hooks", "BeforeTool"], "gemini", dry_run)?;
            let start =
                remove_hook_from_array(&p, &["hooks", "SessionStart"], "session-start", dry_run)?;
            if matches!(pre, InitOutcome::Removed(_) | InitOutcome::WouldModify(_)) {
                Ok(pre)
            } else {
                Ok(start)
            }
        }
        AgentTarget::Copilot => remove_file_if_present(
            &home.join(".copilot").join("hooks").join("tokrim.json"),
            dry_run,
        ),
        AgentTarget::OpenClaw => {
            let dir = home.join(OPENCLAW_PLUGIN_REL_DIR);
            if !dir.exists() {
                return Ok(InitOutcome::AlreadyPresent(dir));
            }
            if dry_run {
                return Ok(InitOutcome::WouldModify(dir));
            }
            fs::remove_dir_all(&dir)?;
            Ok(InitOutcome::Removed(dir))
        }
        AgentTarget::Cline => {
            let p = home.join(CLINE_HOOK_REL_PATH);
            if !p.exists() {
                return Ok(InitOutcome::AlreadyPresent(p));
            }
            let content = fs::read_to_string(&p).unwrap_or_default();
            if !content.contains(CLINE_HOOK_MARKER) {
                return Ok(InitOutcome::AlreadyPresent(p));
            }
            remove_file_if_present(&p, dry_run)
        }
        AgentTarget::OpenCode => {
            remove_file_if_present(&home.join(OPENCODE_PLUGIN_REL_PATH), dry_run)
        }
        AgentTarget::Pi => remove_file_if_present(&home.join(PI_EXTENSION_REL_PATH), dry_run),
        _ => Ok(InitOutcome::AlreadyPresent(home.join(target.rel_path()))),
    }
}

/// Installation state of a `tokrim` hook/plugin for an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HookState {
    NotInstalled,
    InstalledCurrent,
    InstalledOutdated,
}

/// Inspects whether `target` has a `tokrim` hook/plugin installed and whether it is current.
/// Separating `InstalledOutdated` from `NotInstalled` ensures `tkr update`, `tkr doctor --fix`,
/// and `tkr init --upgrade-existing` upgrade stale hooks and keep slim rules active.
pub(crate) fn hook_state(home: &Path, target: AgentTarget) -> HookState {
    let has_any = has_any_tokrim_hook(home, target);
    if !has_any {
        return HookState::NotInstalled;
    }
    match apply_hook(home, target, true) {
        Ok(InitOutcome::AlreadyPresent(_)) => HookState::InstalledCurrent,
        Ok(InitOutcome::WouldModify(_)) => HookState::InstalledOutdated,
        _ => HookState::InstalledCurrent,
    }
}

/// Returns true when the given agent already has a `tokrim` hook or plugin installed
/// (whether current or outdated).
pub(crate) fn is_hook_installed(home: &Path, target: AgentTarget) -> bool {
    hook_state(home, target) != HookState::NotInstalled
}

fn json_contains_exec_hook(val: &Value, hook_target: &str) -> bool {
    if is_exec_form_tkr_hook(val, hook_target) {
        return true;
    }
    match val {
        Value::Array(arr) => arr.iter().any(|v| json_contains_exec_hook(v, hook_target)),
        Value::Object(map) => map
            .values()
            .any(|v| json_contains_exec_hook(v, hook_target)),
        _ => false,
    }
}

fn content_has_tokrim_hook(content: &str, hook_target: &str) -> bool {
    if has_hook_command(content, hook_target) {
        return true;
    }
    serde_json::from_str::<Value>(content)
        .ok()
        .is_some_and(|v| json_contains_exec_hook(&v, hook_target))
}

fn has_any_tokrim_hook(home: &Path, target: AgentTarget) -> bool {
    match target {
        AgentTarget::Agy => {
            let p = home
                .join(super::rules::AGY_PLUGIN_REL_DIR)
                .join("hooks.json");
            fs::read_to_string(p).is_ok_and(|c| {
                content_has_tokrim_hook(&c, "antigravity")
                    || content_has_tokrim_hook(&c, "agy-post")
            })
        }
        AgentTarget::Claude => {
            let p = home.join(".claude").join("settings.json");
            fs::read_to_string(p).is_ok_and(|c| {
                content_has_tokrim_hook(&c, "claude")
                    || content_has_tokrim_hook(&c, "post")
                    || content_has_tokrim_hook(&c, "post-failure")
            })
        }
        AgentTarget::Cursor => {
            let p = home.join(".cursor").join("hooks.json");
            fs::read_to_string(p).is_ok_and(|c| {
                content_has_tokrim_hook(&c, "cursor") || content_has_tokrim_hook(&c, "post-cursor")
            })
        }
        AgentTarget::Codex => {
            let p = home.join(".codex").join("hooks.json");
            fs::read_to_string(p).is_ok_and(|c| content_has_tokrim_hook(&c, "codex"))
        }
        AgentTarget::GeminiCli => {
            let p = home.join(".gemini").join("settings.json");
            fs::read_to_string(p).is_ok_and(|c| content_has_tokrim_hook(&c, "gemini"))
        }
        AgentTarget::Copilot => {
            let p = home.join(".copilot").join("hooks").join("tokrim.json");
            p.is_file()
        }
        AgentTarget::OpenClaw => home
            .join(OPENCLAW_PLUGIN_REL_DIR)
            .join("index.ts")
            .is_file(),
        AgentTarget::Cline => fs::read_to_string(home.join(CLINE_HOOK_REL_PATH))
            .is_ok_and(|c| c.contains(CLINE_HOOK_MARKER)),
        AgentTarget::OpenCode => home.join(OPENCODE_PLUGIN_REL_PATH).is_file(),
        AgentTarget::Pi => home.join(PI_EXTENSION_REL_PATH).is_file(),
        AgentTarget::Windsurf => false,
    }
}

pub(super) fn remove_file_if_present(path: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    if !path.exists() {
        return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(path.to_path_buf()));
    }
    fs::remove_file(path)?;
    Ok(InitOutcome::Removed(path.to_path_buf()))
}

pub(super) fn remove_hook_from_array(
    path: &Path,
    keys: &[&str],
    hook_target: &str,
    dry_run: bool,
) -> io::Result<InitOutcome> {
    if !path.exists() {
        return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
    }
    let raw = fs::read_to_string(path)?;
    if raw.trim().is_empty() {
        return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
    }
    let mut root: Value =
        serde_json::from_str(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    let mut cur = &mut root;
    for k in keys {
        let Some(next) = cur.get_mut(*k) else {
            return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
        };
        cur = next;
    }
    let Some(arr) = cur.as_array_mut() else {
        return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
    };

    let mut changed = false;
    arr.retain_mut(|entry| {
        if let Some(inner) = entry.get_mut("hooks").and_then(|v| v.as_array_mut()) {
            let inner_before = inner.len();
            inner.retain(|h| !entry_has_hook_command(h, hook_target));
            if inner.len() != inner_before {
                changed = true;
            }
            !inner.is_empty()
        } else {
            let remove = entry_has_hook_command(entry, hook_target);
            if remove {
                changed = true;
            }
            !remove
        }
    });
    if !changed {
        return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(path.to_path_buf()));
    }
    super::rules::write_file_atomic(
        path,
        (serde_json::to_string_pretty(&root)? + "\n").as_bytes(),
    )?;
    Ok(InitOutcome::Removed(path.to_path_buf()))
}

/// Matches both exec-form (`"command": ".../tkr", "args": ["hook", target]`) and
/// legacy shell-form (`"command": ".../tkr hook target"`) hook entries.
pub(super) fn entry_has_hook_command(entry: &Value, hook_target: &str) -> bool {
    is_exec_form_tkr_hook(entry, hook_target)
        || entry
            .get("hooks")
            .and_then(Value::as_array)
            .is_some_and(|arr| arr.iter().any(|h| is_exec_form_tkr_hook(h, hook_target)))
        || has_hook_command(&entry.to_string(), hook_target)
}

pub(super) fn is_exec_form_tkr_hook(handler: &Value, hook_target: &str) -> bool {
    let Some(cmd) = handler.get("command").and_then(Value::as_str) else {
        return false;
    };
    let base = cmd.rsplit(['/', '\\']).next().unwrap_or(cmd);
    if base != "tkr" && base != "tkr.exe" {
        return false;
    }
    handler
        .get("args")
        .and_then(Value::as_array)
        .is_some_and(|args| {
            args.len() >= 2
                && args.len() <= 3
                && args[0].as_str() == Some("hook")
                && args[1].as_str() == Some(hook_target)
        })
}

pub(super) fn has_hook_command(content: &str, hook_target: &str) -> bool {
    let patterns = [
        format!("tkr hook {}", hook_target),
        format!("tkr\\\" hook {}", hook_target),
        format!("tkr.exe hook {}", hook_target),
        format!("tkr.exe\\\" hook {}", hook_target),
    ];
    patterns.iter().any(|pat| {
        let mut search = content;
        while let Some(idx) = search.find(pat.as_str()) {
            let before_ok = idx == 0
                || matches!(
                    search.as_bytes()[idx - 1],
                    b'"' | b'\'' | b' ' | b'/' | b'\\' | b':'
                );
            let after_idx = idx + pat.len();
            let after_ok = after_idx >= search.len()
                || matches!(
                    search.as_bytes()[after_idx],
                    b'"' | b'\'' | b' ' | b'\t' | b'\r' | b'\n' | b',' | b'}' | b']'
                );
            if before_ok && after_ok {
                return true;
            }
            search = &search[after_idx..];
        }
        false
    })
}
