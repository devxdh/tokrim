//! Hook and plugin installers for Antigravity (`agy`), Claude Code (`claude`),
//! Cursor (`cursor`), OpenAI Codex CLI (`codex`), OpenCode (`opencode`), and Pi (`pi`).

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::{AgentTarget, InitOutcome};
use crate::runner;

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
fn entry_has_doubled_windows_backslash(val: &Value, hook_target: &str) -> bool {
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
            if matches!(pre, InitOutcome::Removed(_) | InitOutcome::WouldModify(_)) {
                Ok(pre)
            } else if matches!(post, InitOutcome::Removed(_) | InitOutcome::WouldModify(_)) {
                Ok(post)
            } else {
                Ok(post_fail)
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
            let legacy = remove_hook_from_array(&path, &["PreToolUse"], "codex", dry_run)?;
            if matches!(
                nested,
                InitOutcome::Removed(_) | InitOutcome::WouldModify(_)
            ) {
                Ok(nested)
            } else {
                Ok(legacy)
            }
        }
        AgentTarget::GeminiCli => remove_hook_from_array(
            &home.join(".gemini").join("settings.json"),
            &["hooks", "BeforeTool"],
            "gemini",
            dry_run,
        ),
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

fn remove_file_if_present(path: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    if !path.exists() {
        return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(path.to_path_buf()));
    }
    fs::remove_file(path)?;
    Ok(InitOutcome::Removed(path.to_path_buf()))
}

fn remove_hook_from_array(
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
fn entry_has_hook_command(entry: &Value, hook_target: &str) -> bool {
    is_exec_form_tkr_hook(entry, hook_target)
        || entry
            .get("hooks")
            .and_then(Value::as_array)
            .is_some_and(|arr| arr.iter().any(|h| is_exec_form_tkr_hook(h, hook_target)))
        || has_hook_command(&entry.to_string(), hook_target)
}

fn is_exec_form_tkr_hook(handler: &Value, hook_target: &str) -> bool {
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
            args.len() == 2
                && args[0].as_str() == Some("hook")
                && args[1].as_str() == Some(hook_target)
        })
}

fn has_hook_command(content: &str, hook_target: &str) -> bool {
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

fn apply_hook_agy(home: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    let plugin_dir = home
        .join(".gemini")
        .join("config")
        .join("plugins")
        .join("tokrim");
    let hooks_path = plugin_dir.join("hooks.json");

    let existing_json: Option<Value> = fs::read_to_string(&hooks_path)
        .ok()
        .and_then(|c| serde_json::from_str(&c).ok());
    let has_current = existing_json.as_ref().is_some_and(|v| {
        let s = v.to_string();
        has_hook_command(&s, "antigravity")
            && has_hook_command(&s, "agy-post")
            && has_hook_command(&s, "agy-post-invalidate")
            && !(cfg!(windows) && entry_has_doubled_windows_backslash(v, "antigravity"))
    });

    if hooks_path.exists() && has_current {
        return Ok(InitOutcome::AlreadyPresent(hooks_path));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(hooks_path));
    }

    let existed = hooks_path.exists();
    write_agy_plugin_manifest(&plugin_dir)?;
    let pre_cmd = resolve_tkr_hook_command("antigravity");
    let post_cmd = resolve_tkr_hook_command("agy-post");
    let post_inv = resolve_tkr_hook_command("agy-post-invalidate");
    let hooks_json = json!({
        "tokrim-rewrite": {
            "enabled": true,
            "PreToolUse": [{
                "matcher": "run_command",
                "hooks": [{
                    "type": "command",
                    "command": pre_cmd,
                    "timeout": 5
                }]
            }],
            "PostToolUse": [
                {
                    "matcher": "run_command",
                    "hooks": [{
                        "type": "command",
                        "command": post_cmd,
                        "timeout": 5
                    }]
                },
                {
                    "matcher": "edit_file|write_file",
                    "hooks": [{
                        "type": "command",
                        "command": post_inv,
                        "timeout": 5
                    }]
                }
            ]
        }
    });
    super::rules::write_file_atomic(
        &hooks_path,
        (serde_json::to_string_pretty(&hooks_json)? + "\n").as_bytes(),
    )?;
    Ok(if existed {
        InitOutcome::Updated(hooks_path)
    } else {
        InitOutcome::Created(hooks_path)
    })
}

/// Ensures `~/.gemini/config/plugins/tokrim/plugin.json` exists with the current version
/// and tool list so `agy plugin validate --strict` passes for rules-only or hook+rules installs.
pub(super) fn write_agy_plugin_manifest(plugin_dir: &Path) -> io::Result<()> {
    let plugin_path = plugin_dir.join("plugin.json");
    let tools = crate::router::PRIMARY_BINARIES.join(", ");
    let plugin_json = json!({
        "name": "tokrim",
        "version": env!("CARGO_PKG_VERSION"),
        "description": format!("Antigravity plugin for transparent compaction of {tools} using tkr"),
    });
    super::rules::write_file_atomic(
        &plugin_path,
        (serde_json::to_string_pretty(&plugin_json)? + "\n").as_bytes(),
    )
}

fn apply_hook_claude(home: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    let claude_dir = home.join(".claude");
    let settings_path = claude_dir.join("settings.json");

    let mut root: Value = if settings_path.exists() {
        let raw = fs::read_to_string(&settings_path)?;
        if raw.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?
        }
    } else {
        json!({})
    };

    let has_pre_current = root
        .get("hooks")
        .and_then(|h| h.get("PreToolUse"))
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter().any(|entry| {
                entry.get("matcher").and_then(Value::as_str) == Some("Bash|PowerShell")
                    && entry
                        .get("hooks")
                        .and_then(Value::as_array)
                        .is_some_and(|hooks| {
                            hooks.iter().any(|h| is_exec_form_tkr_hook(h, "claude"))
                        })
            })
        });
    let has_post_current = root
        .get("hooks")
        .and_then(|h| h.get("PostToolUse"))
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter().any(|entry| {
                entry.get("matcher").and_then(Value::as_str)
                    == Some("Bash|PowerShell|mcp__.*|WebFetch")
                    && entry
                        .get("hooks")
                        .and_then(Value::as_array)
                        .is_some_and(|hooks| hooks.iter().any(|h| is_exec_form_tkr_hook(h, "post")))
            })
        });
    let has_post_failure_current = root
        .get("hooks")
        .and_then(|h| h.get("PostToolUseFailure"))
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter().any(|entry| {
                entry.get("matcher").and_then(Value::as_str) == Some("Edit|MultiEdit")
                    && entry
                        .get("hooks")
                        .and_then(Value::as_array)
                        .is_some_and(|hooks| {
                            hooks
                                .iter()
                                .any(|h| is_exec_form_tkr_hook(h, "post-failure"))
                        })
            })
        });

    if has_pre_current && has_post_current && has_post_failure_current {
        return Ok(InitOutcome::AlreadyPresent(settings_path));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(settings_path));
    }

    let obj = root.as_object_mut().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "settings.json must be an object",
        )
    })?;
    let hooks_obj = obj
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "hooks must be an object"))?;

    if !has_pre_current {
        let pre_arr = hooks_obj
            .entry("PreToolUse")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "PreToolUse must be an array")
            })?;
        // Exec form avoids shell quoting bugs in PowerShell on Windows without Git Bash.
        let tkr_bin = resolve_tkr_binary_path();
        let exec_handler = json!({
            "type": "command",
            "command": tkr_bin,
            "args": ["hook", "claude"]
        });
        let mut upgraded = false;
        for entry in pre_arr.iter_mut() {
            if entry_has_hook_command(entry, "claude")
                && let Some(obj) = entry.as_object_mut()
            {
                obj.insert(
                    "matcher".to_string(),
                    Value::String("Bash|PowerShell".to_string()),
                );
                if let Some(inner) = obj.get_mut("hooks").and_then(Value::as_array_mut) {
                    for h in inner.iter_mut() {
                        if entry_has_hook_command(h, "claude") {
                            *h = exec_handler.clone();
                        }
                    }
                }
                upgraded = true;
            }
        }
        if !upgraded {
            pre_arr.push(json!({
                "matcher": "Bash|PowerShell",
                "hooks": [exec_handler]
            }));
        }
    }

    if !has_post_current {
        let post_arr = hooks_obj
            .entry("PostToolUse")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "PostToolUse must be an array")
            })?;
        // Upgrade any older tokrim post hook matcher/shell-form entry in-place.
        let tkr_bin = resolve_tkr_binary_path();
        let exec_handler = json!({
            "type": "command",
            "command": tkr_bin,
            "args": ["hook", "post"]
        });
        let mut upgraded = false;
        for entry in post_arr.iter_mut() {
            if entry_has_hook_command(entry, "post")
                && let Some(obj) = entry.as_object_mut()
            {
                obj.insert(
                    "matcher".to_string(),
                    Value::String("Bash|PowerShell|mcp__.*|WebFetch".to_string()),
                );
                if let Some(inner) = obj.get_mut("hooks").and_then(Value::as_array_mut) {
                    for h in inner.iter_mut() {
                        if entry_has_hook_command(h, "post") {
                            *h = exec_handler.clone();
                        }
                    }
                }
                upgraded = true;
            }
        }
        if !upgraded {
            post_arr.push(json!({
                "matcher": "Bash|PowerShell|mcp__.*|WebFetch",
                "hooks": [exec_handler]
            }));
        }
    }

    if !has_post_failure_current {
        let fail_arr = hooks_obj
            .entry("PostToolUseFailure")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "PostToolUseFailure must be an array",
                )
            })?;
        let tkr_bin = resolve_tkr_binary_path();
        let exec_handler = json!({
            "type": "command",
            "command": tkr_bin,
            "args": ["hook", "post-failure"]
        });
        let mut upgraded = false;
        for entry in fail_arr.iter_mut() {
            if entry_has_hook_command(entry, "post-failure")
                && let Some(obj) = entry.as_object_mut()
            {
                obj.insert(
                    "matcher".to_string(),
                    Value::String("Edit|MultiEdit".to_string()),
                );
                if let Some(inner) = obj.get_mut("hooks").and_then(Value::as_array_mut) {
                    for h in inner.iter_mut() {
                        if entry_has_hook_command(h, "post-failure") {
                            *h = exec_handler.clone();
                        }
                    }
                }
                upgraded = true;
            }
        }
        if !upgraded {
            fail_arr.push(json!({
                "matcher": "Edit|MultiEdit",
                "hooks": [exec_handler]
            }));
        }
    }

    let existed = settings_path.exists();
    super::rules::write_file_atomic(
        &settings_path,
        (serde_json::to_string_pretty(&root)? + "\n").as_bytes(),
    )?;
    Ok(if existed {
        InitOutcome::Appended(settings_path)
    } else {
        InitOutcome::Created(settings_path)
    })
}

fn apply_hook_cursor(home: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    let cursor_dir = home.join(".cursor");
    let hooks_path = cursor_dir.join("hooks.json");
    let existed = hooks_path.exists();

    let mut root: Value = if existed {
        let raw = fs::read_to_string(&hooks_path)?;
        if raw.trim().is_empty() {
            json!({ "version": 1 })
        } else {
            serde_json::from_str(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?
        }
    } else {
        json!({ "version": 1 })
    };

    let has_pre = root
        .get("hooks")
        .and_then(|h| h.get("beforeShellExecution"))
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter()
                .any(|entry| has_hook_command(&entry.to_string(), "cursor"))
        });
    let has_post = root
        .get("hooks")
        .and_then(|h| h.get("postToolUse"))
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter()
                .any(|entry| has_hook_command(&entry.to_string(), "post-cursor"))
        });

    let has_broken_pre = cfg!(windows)
        && root
            .get("hooks")
            .and_then(|h| h.get("beforeShellExecution"))
            .is_some_and(|v| entry_has_doubled_windows_backslash(v, "cursor"));
    let has_broken_post = cfg!(windows)
        && root
            .get("hooks")
            .and_then(|h| h.get("postToolUse"))
            .is_some_and(|v| entry_has_doubled_windows_backslash(v, "post-cursor"));

    if has_pre && has_post && !has_broken_pre && !has_broken_post {
        return Ok(InitOutcome::AlreadyPresent(hooks_path));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(hooks_path));
    }

    let obj = root.as_object_mut().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "cursor hooks.json must be an object",
        )
    })?;
    obj.entry("version").or_insert_with(|| json!(1));
    let hooks_obj = obj
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "hooks must be an object"))?;
    if !has_pre || has_broken_pre {
        let arr = hooks_obj
            .entry("beforeShellExecution")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "beforeShellExecution must be an array",
                )
            })?;
        arr.retain(|entry| !has_hook_command(&entry.to_string(), "cursor"));
        arr.push(json!({
            "command": resolve_tkr_hook_command("cursor"),
            "timeout": 5
        }));
    }
    if !has_post || has_broken_post {
        let post_arr = hooks_obj
            .entry("postToolUse")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "postToolUse must be an array")
            })?;
        post_arr.retain(|entry| !has_hook_command(&entry.to_string(), "post-cursor"));
        post_arr.push(json!({
            "matcher": "mcp__.*",
            "command": resolve_tkr_hook_command("post-cursor"),
            "timeout": 5
        }));
    }

    super::rules::write_file_atomic(
        &hooks_path,
        (serde_json::to_string_pretty(&root)? + "\n").as_bytes(),
    )?;
    Ok(if existed {
        InitOutcome::Appended(hooks_path)
    } else {
        InitOutcome::Created(hooks_path)
    })
}

fn apply_hook_codex(home: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    let codex_dir = home.join(".codex");
    let hooks_path = codex_dir.join("hooks.json");
    let existed = hooks_path.exists();

    let mut root: Value = if existed {
        let raw = fs::read_to_string(&hooks_path)?;
        if raw.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?
        }
    } else {
        json!({})
    };

    // Why: Codex CLI `HooksFile` (`#[serde(deny_unknown_fields)]`) strictly expects
    // `{ "hooks": { "PreToolUse": [...] } }`. Migrate any legacy root-level `PreToolUse`.
    let has_legacy_root = root.get("PreToolUse").is_some();
    let already_nested = root
        .get("hooks")
        .and_then(|h| h.get("PreToolUse"))
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter()
                .any(|entry| has_hook_command(&entry.to_string(), "codex"))
        });

    let has_broken_windows = cfg!(windows)
        && root
            .get("hooks")
            .and_then(|h| h.get("PreToolUse"))
            .is_some_and(|v| entry_has_doubled_windows_backslash(v, "codex"));

    if already_nested && !has_legacy_root && !has_broken_windows {
        return Ok(InitOutcome::AlreadyPresent(hooks_path));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(hooks_path));
    }

    let obj = root.as_object_mut().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "codex hooks.json must be an object",
        )
    })?;
    let legacy_entries: Vec<Value> = obj
        .remove("PreToolUse")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();

    let hooks_obj = obj
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "hooks must be an object"))?;
    let pre_arr = hooks_obj
        .entry("PreToolUse")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "PreToolUse must be an array"))?;

    if has_broken_windows {
        pre_arr.retain(|entry| !has_hook_command(&entry.to_string(), "codex"));
    }

    // Preserve any unrelated user hooks from legacy root `PreToolUse` without duplicating `tkr`.
    for entry in legacy_entries {
        if !has_hook_command(&entry.to_string(), "codex") {
            pre_arr.push(entry);
        }
    }

    let has_tkr = pre_arr
        .iter()
        .any(|entry| has_hook_command(&entry.to_string(), "codex"));
    if !has_tkr {
        pre_arr.push(json!({
            "matcher": "Bash",
            "hooks": [{
                "type": "command",
                "command": resolve_tkr_hook_command("codex")
            }]
        }));
    }

    super::rules::write_file_atomic(
        &hooks_path,
        (serde_json::to_string_pretty(&root)? + "\n").as_bytes(),
    )?;
    Ok(if existed {
        InitOutcome::Appended(hooks_path)
    } else {
        InitOutcome::Created(hooks_path)
    })
}

fn render_opencode_plugin(tkr_bin: &str) -> String {
    let escaped_bin = tkr_bin.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        r#"// Auto-generated by `tkr init --opencode --hook`.
// Delegates shell/bash command rewriting to `tkr rewrite` and fails open on any error.
// Compatible with OpenCode 2.x (`setup`) and OpenCode 1.4.x (`server`).
import {{ execFileSync }} from "node:child_process";

const TKR_BIN = "{escaped_bin}";

function rewriteCommand(cmd: string): string | null {{
  try {{
    const out = execFileSync(TKR_BIN, ["rewrite", cmd], {{
      encoding: "utf8",
      timeout: 5000,
      stdio: ["ignore", "pipe", "ignore"],
    }}).trim();
    return out.length > 0 ? out : null;
  }} catch {{
    // Fail open: exit 1 means no rewrite; errors must never block the agent.
    return null;
  }}
}}

export default {{
  id: "tokrim",
  // OpenCode 2.x plugin API (`shell` tool, `ctx.tool.hook("execute.before", ...)`).
  async setup(ctx: any) {{
    await ctx.tool.hook("execute.before", async (event: any) => {{
      if (
        (event?.tool !== "shell" && event?.tool !== "bash") ||
        typeof event?.input?.command !== "string"
      ) {{
        return;
      }}
      const rewritten = rewriteCommand(event.input.command);
      if (rewritten) {{
        event.input = {{ ...event.input, command: rewritten }};
      }}
    }});
  }},
  // OpenCode 1.4.x plugin module API (`bash` tool, `tool.execute.before`).
  async server() {{
    return {{
      "tool.execute.before": async (input: any, output: any) => {{
        if (
          (input?.tool !== "bash" && input?.tool !== "shell") ||
          typeof output?.args?.command !== "string"
        ) {{
          return;
        }}
        const rewritten = rewriteCommand(output.args.command);
        if (rewritten) {{
          output.args.command = rewritten;
        }}
      }},
    }};
  }},
}};
"#
    )
}

fn apply_plugin_opencode(home: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    let plugin_path = home.join(OPENCODE_PLUGIN_REL_PATH);
    let desired = render_opencode_plugin(&resolve_tkr_binary_path());

    if plugin_path.exists()
        && fs::read_to_string(&plugin_path)
            .map(|c| c == desired)
            .unwrap_or(false)
    {
        return Ok(InitOutcome::AlreadyPresent(plugin_path));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(plugin_path));
    }

    let existed = plugin_path.exists();
    super::rules::write_file_atomic(&plugin_path, desired.as_bytes())?;
    Ok(if existed {
        InitOutcome::Updated(plugin_path)
    } else {
        InitOutcome::Created(plugin_path)
    })
}

fn render_pi_extension(tkr_bin: &str) -> String {
    let escaped_bin = tkr_bin.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        r#"// Auto-generated by `tkr init --pi --hook`.
// Delegates bash command rewriting to `tkr rewrite` and post-tool compaction to `tkr hook post-pi`.
import {{ execFileSync }} from "node:child_process";

const TKR_BIN = "{escaped_bin}";

function rewriteCommand(cmd: string): string | null {{
  try {{
    const out = execFileSync(TKR_BIN, ["rewrite", cmd], {{
      encoding: "utf8",
      timeout: 5000,
      stdio: ["ignore", "pipe", "ignore"],
    }}).trim();
    return out.length > 0 ? out : null;
  }} catch {{
    // Fail open: exit 1 means no rewrite; errors must never block Pi.
    return null;
  }}
}}

function compactResult(toolName: string, command: string, text: string): string | null {{
  try {{
    const payload = JSON.stringify({{ toolName, input: {{ command }}, text }});
    const out = execFileSync(TKR_BIN, ["hook", "post-pi"], {{
      input: payload,
      encoding: "utf8",
      timeout: 5000,
      stdio: ["pipe", "pipe", "ignore"],
    }}).trim();
    if (!out) return null;
    const parsed = JSON.parse(out);
    return typeof parsed?.text === "string" ? parsed.text : null;
  }} catch {{
    return null;
  }}
}}

export default function (pi: any) {{
  pi.on("tool_call", async (event: any) => {{
    if ((event?.toolName ?? event?.tool) !== "bash" || typeof event?.input?.command !== "string") {{
      return;
    }}
    const rewritten = rewriteCommand(event.input.command);
    if (rewritten) {{
      event.input.command = rewritten;
    }}
  }});

  pi.on("tool_result", async (event: any) => {{
    const toolName = String(event?.toolName ?? event?.tool ?? "");
    if (!toolName || !Array.isArray(event?.content)) {{
      return;
    }}
    if (toolName === "read" || toolName === "edit" || toolName === "write") {{
      return;
    }}
    const cmd = typeof event?.input?.command === "string" ? event.input.command : "";
    let changed = false;
    const nextContent = event.content.map((block: any) => {{
      if (block?.type === "text" && typeof block.text === "string" && block.text.length >= 1024) {{
        const updated = compactResult(toolName, cmd, block.text);
        if (updated) {{
          changed = true;
          return {{ ...block, text: updated }};
        }}
      }}
      return block;
    }});
    if (changed) {{
      return {{ content: nextContent }};
    }}
  }});
}}
"#
    )
}

fn apply_plugin_pi(home: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    let ext_path = home.join(PI_EXTENSION_REL_PATH);
    let desired = render_pi_extension(&resolve_tkr_binary_path());

    if ext_path.exists()
        && fs::read_to_string(&ext_path)
            .map(|c| c == desired)
            .unwrap_or(false)
    {
        return Ok(InitOutcome::AlreadyPresent(ext_path));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(ext_path));
    }

    let existed = ext_path.exists();
    super::rules::write_file_atomic(&ext_path, desired.as_bytes())?;
    Ok(if existed {
        InitOutcome::Updated(ext_path)
    } else {
        InitOutcome::Created(ext_path)
    })
}

fn apply_hook_gemini(home: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    let settings_path = home.join(".gemini").join("settings.json");
    let existed = settings_path.exists();
    let mut root: Value = if existed {
        let raw = fs::read_to_string(&settings_path)?;
        if raw.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?
        }
    } else {
        json!({})
    };

    let already = root
        .get("hooks")
        .and_then(|h| h.get("BeforeTool"))
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter()
                .any(|entry| has_hook_command(&entry.to_string(), "gemini"))
        });
    let has_broken_windows = cfg!(windows)
        && root
            .get("hooks")
            .and_then(|h| h.get("BeforeTool"))
            .is_some_and(|v| entry_has_doubled_windows_backslash(v, "gemini"));
    if already && !has_broken_windows {
        return Ok(InitOutcome::AlreadyPresent(settings_path));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(settings_path));
    }

    let obj = root.as_object_mut().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "settings.json must be an object",
        )
    })?;
    let hooks_obj = obj
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "hooks must be an object"))?;
    let before_arr = hooks_obj
        .entry("BeforeTool")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "BeforeTool must be an array"))?;
    if has_broken_windows {
        before_arr.retain(|entry| !has_hook_command(&entry.to_string(), "gemini"));
    }
    before_arr.push(json!({
        "matcher": "run_shell_command",
        "hooks": [{
            "name": "tokrim",
            "type": "command",
            "command": resolve_tkr_hook_command("gemini"),
            "timeout": 5000
        }]
    }));

    super::rules::write_file_atomic(
        &settings_path,
        (serde_json::to_string_pretty(&root)? + "\n").as_bytes(),
    )?;
    Ok(if existed {
        InitOutcome::Appended(settings_path)
    } else {
        InitOutcome::Created(settings_path)
    })
}

fn apply_hook_copilot(home: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    let hooks_path = home.join(".copilot").join("hooks").join("tokrim.json");
    let bin = resolve_tkr_binary_path();
    let pre_cmd = format_hook_command(&bin, "copilot", cfg!(windows));
    let pre_ps = format_powershell_hook_command(&bin, "copilot");
    let post_cmd = format_hook_command(&bin, "post-copilot", cfg!(windows));
    let post_ps = format_powershell_hook_command(&bin, "post-copilot");
    let desired = serde_json::to_string_pretty(&json!({
        "version": 1,
        "hooks": {
            "preToolUse": [{
                "matcher": "bash",
                "type": "command",
                "bash": pre_cmd,
                "powershell": pre_ps,
                "timeoutSec": 5
            }],
            "postToolUse": [{
                "matcher": "bash|mcp__.*",
                "type": "command",
                "bash": post_cmd,
                "powershell": post_ps,
                "timeoutSec": 5
            }]
        }
    }))? + "\n";

    if hooks_path.exists()
        && fs::read_to_string(&hooks_path)
            .map(|c| c == desired)
            .unwrap_or(false)
    {
        return Ok(InitOutcome::AlreadyPresent(hooks_path));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(hooks_path));
    }

    let existed = hooks_path.exists();
    super::rules::write_file_atomic(&hooks_path, desired.as_bytes())?;
    Ok(if existed {
        InitOutcome::Updated(hooks_path)
    } else {
        InitOutcome::Created(hooks_path)
    })
}

fn render_openclaw_plugin(tkr_bin: &str) -> String {
    let escaped_bin = tkr_bin.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        r#"// Auto-generated by `tkr init --openclaw --hook`.
// Intercepts `exec` via `before_tool_call` and compacts oversized results via synchronous `tool_result_persist`.
import {{ execFileSync }} from "node:child_process";

const TKR_BIN = "{escaped_bin}";

function rewriteCommand(cmd: string): string | null {{
  try {{
    const out = execFileSync(TKR_BIN, ["rewrite", cmd], {{
      encoding: "utf8",
      timeout: 5000,
      stdio: ["ignore", "pipe", "ignore"],
    }}).trim();
    return out.length > 0 ? out : null;
  }} catch {{
    return null;
  }}
}}

function compactResult(toolName: string, command: string, result: string): string | null {{
  try {{
    const payload = JSON.stringify({{ toolName, params: {{ command }}, result }});
    const out = execFileSync(TKR_BIN, ["hook", "post-openclaw"], {{
      input: payload,
      encoding: "utf8",
      timeout: 5000,
      stdio: ["pipe", "pipe", "ignore"],
    }}).trim();
    if (!out) return null;
    const parsed = JSON.parse(out);
    return typeof parsed?.result === "string" ? parsed.result : null;
  }} catch {{
    return null;
  }}
}}

export default function register(api: any) {{
  api.on(
    "before_tool_call",
    async (event: any) => {{
      if (event?.toolName !== "exec" || typeof event?.params?.command !== "string") {{
        return;
      }}
      const rewritten = rewriteCommand(event.params.command);
      if (rewritten) {{
        return {{
          params: {{
            ...event.params,
            command: rewritten,
          }},
        }};
      }}
    }},
    {{ matcher: ["exec"], priority: 10 }},
  );

  // OpenClaw `tool_result_persist` MUST be synchronous (never async).
  api.on("tool_result_persist", (event: any) => {{
    const toolName = String(event?.toolName ?? "");
    if (!toolName || typeof event?.result !== "string" || event.result.length < 1024) {{
      return;
    }}
    const cmd = typeof event?.params?.command === "string" ? event.params.command : "";
    const updated = compactResult(toolName, cmd, event.result);
    if (updated) {{
      return {{ result: updated }};
    }}
  }});
}}
"#
    )
}

fn apply_plugin_openclaw(home: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    let dir = home.join(OPENCLAW_PLUGIN_REL_DIR);
    let manifest_path = dir.join("openclaw.plugin.json");
    let entry_path = dir.join("index.ts");
    let manifest = serde_json::to_string_pretty(&json!({
        "id": "tokrim",
        "name": "tokrim",
        "description": "Rewrite allowlisted exec commands through tkr to cut noisy output.",
        "entry": "./index.ts"
    }))? + "\n";
    let entry = render_openclaw_plugin(&resolve_tkr_binary_path());

    let manifest_ok = manifest_path.exists()
        && fs::read_to_string(&manifest_path)
            .map(|c| c == manifest)
            .unwrap_or(false);
    let entry_ok = entry_path.exists()
        && fs::read_to_string(&entry_path)
            .map(|c| c == entry)
            .unwrap_or(false);
    if manifest_ok && entry_ok {
        return Ok(InitOutcome::AlreadyPresent(entry_path));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(entry_path));
    }

    let existed = entry_path.exists() || manifest_path.exists();
    super::rules::write_file_atomic(&manifest_path, manifest.as_bytes())?;
    super::rules::write_file_atomic(&entry_path, entry.as_bytes())?;
    Ok(if existed {
        InitOutcome::Updated(entry_path)
    } else {
        InitOutcome::Created(entry_path)
    })
}

fn apply_hook_cline(home: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    let hook_path = home.join(CLINE_HOOK_REL_PATH);
    let cmd = resolve_tkr_hook_command("cline");
    let desired = format!("#!/bin/sh\n{CLINE_HOOK_MARKER}\nexec {cmd}\n");

    if hook_path.exists() {
        let existing = fs::read_to_string(&hook_path).unwrap_or_default();
        if existing == desired {
            return Ok(InitOutcome::AlreadyPresent(hook_path));
        }
        // Do not overwrite a user's custom PreToolUse script.
        if !existing.contains(CLINE_HOOK_MARKER) {
            return Ok(InitOutcome::AlreadyPresent(hook_path));
        }
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(hook_path));
    }

    let existed = hook_path.exists();
    super::rules::write_file_atomic(&hook_path, desired.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&hook_path)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&hook_path, perms)?;
    }
    Ok(if existed {
        InitOutcome::Updated(hook_path)
    } else {
        InitOutcome::Created(hook_path)
    })
}
