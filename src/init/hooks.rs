//! `PreToolUse` hook installers for Antigravity (`agy`) and Claude Code (`claude`).

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::{AgentTarget, InitOutcome};
use crate::runner;

/// Resolves a stable path to the `tkr` binary for non-interactive `PreToolUse` hooks
/// (`sh -c ...` on Unix, `cmd /C ...` on Windows), avoiding versioned Cellar symlinks.
pub fn resolve_tkr_hook_command(hook_target: &str) -> String {
    let bin = find_stable_tkr_path()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "tkr".to_string());
    if bin.contains(char::is_whitespace) {
        format!("\"{}\" hook {}", bin.replace('"', "\\\""), hook_target)
    } else {
        format!("{} hook {}", bin, hook_target)
    }
}

fn find_stable_tkr_path() -> Option<PathBuf> {
    if let Some(arg0) = env::args_os().next() {
        let p = PathBuf::from(arg0);
        if p.is_absolute()
            && p.file_stem().and_then(|s| s.to_str()) == Some("tkr")
            && runner::is_executable(&p)
        {
            return Some(p);
        }
    }

    if let Some(path_var) = env::var_os("PATH") {
        for dir in env::split_paths(&path_var) {
            let direct = dir.join("tkr");
            if runner::is_executable(&direct) {
                return Some(direct);
            }
            #[cfg(windows)]
            {
                let with_exe = dir.join("tkr.exe");
                if runner::is_executable(&with_exe) {
                    return Some(with_exe);
                }
            }
        }
    }

    env::current_exe()
        .ok()
        .filter(|p| p.file_stem().and_then(|s| s.to_str()) == Some("tkr"))
}

/// Installs the `PreToolUse` command-rewriting hook for Antigravity (`agy`) or Claude Code.
pub fn apply_hook(home: &Path, target: AgentTarget, dry_run: bool) -> io::Result<InitOutcome> {
    match target {
        AgentTarget::Agy => apply_hook_agy(home, dry_run),
        AgentTarget::Claude => apply_hook_claude(home, dry_run),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "agent does not support PreToolUse hooks",
        )),
    }
}

fn has_hook_command(content: &str, hook_target: &str) -> bool {
    content.contains(&format!("tkr hook {}", hook_target))
        || content.contains(&format!("tkr\\\" hook {}", hook_target))
        || content.contains(&format!("tkr.exe hook {}", hook_target))
        || content.contains(&format!("tkr.exe\\\" hook {}", hook_target))
}

fn apply_hook_agy(home: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    let plugin_dir = home
        .join(".gemini")
        .join("config")
        .join("plugins")
        .join("tokrim");
    let hooks_path = plugin_dir.join("hooks.json");

    if hooks_path.exists()
        && fs::read_to_string(&hooks_path)
            .map(|c| has_hook_command(&c, "antigravity"))
            .unwrap_or(false)
    {
        return Ok(InitOutcome::AlreadyPresent(hooks_path));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(hooks_path));
    }

    fs::create_dir_all(&plugin_dir)?;
    write_agy_plugin_manifest(&plugin_dir)?;
    let hook_cmd = resolve_tkr_hook_command("antigravity");
    let hooks_json = json!({
        "tokrim-rewrite": {
            "enabled": true,
            "PreToolUse": [{
                "matcher": "run_command",
                "hooks": [{
                    "type": "command",
                    "command": hook_cmd,
                    "timeout": 5
                }]
            }]
        }
    });
    fs::write(
        &hooks_path,
        serde_json::to_string_pretty(&hooks_json)? + "\n",
    )?;
    Ok(InitOutcome::Created(hooks_path))
}

/// Ensures `~/.gemini/config/plugins/tokrim/plugin.json` exists with the current version
/// and tool list so `agy plugin validate --strict` passes for rules-only or hook+rules installs.
pub(super) fn write_agy_plugin_manifest(plugin_dir: &Path) -> io::Result<()> {
    fs::create_dir_all(plugin_dir)?;
    let plugin_path = plugin_dir.join("plugin.json");
    let plugin_json = json!({
        "name": "tokrim",
        "version": env!("CARGO_PKG_VERSION"),
        "description": "Antigravity plugin for transparent compaction of gh, glab, kubectl, docker, git, pytest, ruff, mypy, pip, uv, cargo, go, JS/TS tests/diagnostics/runners/bundlers, curl, and wget using tkr"
    });
    fs::write(
        &plugin_path,
        serde_json::to_string_pretty(&plugin_json)? + "\n",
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

    let already = root
        .get("hooks")
        .and_then(|h| h.get("PreToolUse"))
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter()
                .any(|entry| has_hook_command(&entry.to_string(), "claude"))
        });

    if already {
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
    let pre_arr = hooks_obj
        .entry("PreToolUse")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "PreToolUse must be an array"))?;

    let hook_cmd = resolve_tkr_hook_command("claude");
    pre_arr.push(json!({
        "matcher": "Bash",
        "hooks": [{
            "type": "command",
            "command": hook_cmd
        }]
    }));

    fs::create_dir_all(&claude_dir)?;
    fs::write(&settings_path, serde_json::to_string_pretty(&root)? + "\n")?;
    Ok(if settings_path.exists() {
        InitOutcome::Appended(settings_path)
    } else {
        InitOutcome::Created(settings_path)
    })
}
