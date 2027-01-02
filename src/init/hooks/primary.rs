//! Hook installers for Antigravity (`agy`), Claude Code, Cursor, and Codex CLI.

use std::fs;
use std::io;
use std::path::Path;

use serde_json::{Value, json};

use super::super::rules::{self, InitOutcome};
use super::{
    entry_has_doubled_windows_backslash, entry_has_hook_command, has_hook_command,
    is_exec_form_tkr_hook, resolve_tkr_binary_path, resolve_tkr_hook_command,
};

pub(super) fn apply_hook_agy(home: &Path, dry_run: bool) -> io::Result<InitOutcome> {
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
            && has_hook_command(&s, "session-start")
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
    let start_cmd = resolve_tkr_hook_command("session-start antigravity");
    let hooks_json = json!({
        "tokrim-rewrite": {
            "enabled": true,
            "SessionStart": [{
                "type": "command",
                "command": start_cmd,
                "timeout": 5
            }],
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
    rules::write_file_atomic(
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
pub(in crate::init) fn write_agy_plugin_manifest(plugin_dir: &Path) -> io::Result<()> {
    let plugin_path = plugin_dir.join("plugin.json");
    let tools = crate::router::PRIMARY_BINARIES.join(", ");
    let plugin_json = json!({
        "name": "tokrim",
        "version": env!("CARGO_PKG_VERSION"),
        "description": format!("Antigravity plugin for transparent compaction of {tools} using tkr"),
    });
    rules::write_file_atomic(
        &plugin_path,
        (serde_json::to_string_pretty(&plugin_json)? + "\n").as_bytes(),
    )
}

pub(super) fn apply_hook_claude(home: &Path, dry_run: bool) -> io::Result<InitOutcome> {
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

    let has_session_start_current = root
        .get("hooks")
        .and_then(|h| h.get("SessionStart"))
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter().any(|entry| {
                entry
                    .get("hooks")
                    .and_then(Value::as_array)
                    .is_some_and(|hooks| {
                        hooks
                            .iter()
                            .any(|h| is_exec_form_tkr_hook(h, "session-start"))
                    })
            })
        });

    if has_pre_current && has_post_current && has_post_failure_current && has_session_start_current
    {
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

    if !has_session_start_current {
        let start_arr = hooks_obj
            .entry("SessionStart")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "SessionStart must be an array")
            })?;
        let tkr_bin = resolve_tkr_binary_path();
        start_arr.push(json!({
            "hooks": [{
                "type": "command",
                "command": tkr_bin,
                "args": ["hook", "session-start", "claude"]
            }]
        }));
    }

    let existed = settings_path.exists();
    rules::write_file_atomic(
        &settings_path,
        (serde_json::to_string_pretty(&root)? + "\n").as_bytes(),
    )?;
    Ok(if existed {
        InitOutcome::Appended(settings_path)
    } else {
        InitOutcome::Created(settings_path)
    })
}

pub(super) fn apply_hook_cursor(home: &Path, dry_run: bool) -> io::Result<InitOutcome> {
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

    rules::write_file_atomic(
        &hooks_path,
        (serde_json::to_string_pretty(&root)? + "\n").as_bytes(),
    )?;
    Ok(if existed {
        InitOutcome::Appended(hooks_path)
    } else {
        InitOutcome::Created(hooks_path)
    })
}

pub(super) fn apply_hook_codex(home: &Path, dry_run: bool) -> io::Result<InitOutcome> {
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
    let has_start = root
        .get("hooks")
        .and_then(|h| h.get("SessionStart"))
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter()
                .any(|entry| has_hook_command(&entry.to_string(), "session-start"))
        });
    let has_broken_start = cfg!(windows)
        && root
            .get("hooks")
            .and_then(|h| h.get("SessionStart"))
            .is_some_and(|v| entry_has_doubled_windows_backslash(v, "session-start"));

    if already_nested && has_start && !has_legacy_root && !has_broken_windows && !has_broken_start {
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
    if !has_start || has_broken_start {
        let start_arr = hooks_obj
            .entry("SessionStart")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "SessionStart must be an array")
            })?;
        if has_broken_start {
            start_arr.retain(|entry| !has_hook_command(&entry.to_string(), "session-start"));
        }
        start_arr.push(json!({
            "hooks": [{
                "type": "command",
                "command": resolve_tkr_hook_command("session-start codex")
            }]
        }));
    }

    rules::write_file_atomic(
        &hooks_path,
        (serde_json::to_string_pretty(&root)? + "\n").as_bytes(),
    )?;
    Ok(if existed {
        InitOutcome::Appended(hooks_path)
    } else {
        InitOutcome::Created(hooks_path)
    })
}
