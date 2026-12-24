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
/// (`sh -c ...` on Unix, `cmd /C ...` on Windows), avoiding versioned Cellar symlinks.
pub fn resolve_tkr_hook_command(hook_target: &str) -> String {
    let bin = resolve_tkr_binary_path();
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

fn find_stable_tkr_path() -> Option<PathBuf> {
    // Prefer `$PATH` first so versioned Homebrew Cellar `argv[0]` paths don't break on upgrade.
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

/// Relative path to OpenCode's native plugin file under `$HOME`.
pub(super) const OPENCODE_PLUGIN_REL_PATH: &str = ".config/opencode/plugins/tokrim.ts";

/// Relative path to Pi's native global extension file under `$HOME`.
pub(super) const PI_EXTENSION_REL_PATH: &str = ".pi/agent/extensions/tokrim.ts";

/// Installs the command-rewriting hook or plugin for supported agents
/// (`antigravity`, `claude-code`, `cursor`, `codex`, `opencode`, `pi`).
pub fn apply_hook(home: &Path, target: AgentTarget, dry_run: bool) -> io::Result<InitOutcome> {
    match target {
        AgentTarget::Agy => apply_hook_agy(home, dry_run),
        AgentTarget::Claude => apply_hook_claude(home, dry_run),
        AgentTarget::Cursor => apply_hook_cursor(home, dry_run),
        AgentTarget::Codex => apply_hook_codex(home, dry_run),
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
            if matches!(pre, InitOutcome::Removed(_) | InitOutcome::WouldModify(_)) {
                Ok(pre)
            } else {
                Ok(post)
            }
        }
        AgentTarget::Cursor => remove_hook_from_array(
            &home.join(".cursor").join("hooks.json"),
            &["hooks", "beforeShellExecution"],
            "cursor",
            dry_run,
        ),
        AgentTarget::Codex => remove_hook_from_array(
            &home.join(".codex").join("hooks.json"),
            &["PreToolUse"],
            "codex",
            dry_run,
        ),
        AgentTarget::OpenCode => {
            remove_file_if_present(&home.join(OPENCODE_PLUGIN_REL_PATH), dry_run)
        }
        AgentTarget::Pi => remove_file_if_present(&home.join(PI_EXTENSION_REL_PATH), dry_run),
        _ => Ok(InitOutcome::AlreadyPresent(home.join(target.rel_path()))),
    }
}

/// Returns true when the given agent already has a `tokrim` hook or plugin installed.
pub(crate) fn is_hook_installed(home: &Path, target: AgentTarget) -> bool {
    matches!(
        target,
        AgentTarget::Agy
            | AgentTarget::Claude
            | AgentTarget::Cursor
            | AgentTarget::Codex
            | AgentTarget::OpenCode
            | AgentTarget::Pi
    ) && apply_hook(home, target, true)
        .map(|o| matches!(o, InitOutcome::AlreadyPresent(_)))
        .unwrap_or(false)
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
            inner.retain(|h| !has_hook_command(&h.to_string(), hook_target));
            if inner.len() != inner_before {
                changed = true;
            }
            !inner.is_empty()
        } else {
            let remove = has_hook_command(&entry.to_string(), hook_target);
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
    let tools = crate::router::PRIMARY_BINARIES.join(", ");
    let plugin_json = json!({
        "name": "tokrim",
        "version": env!("CARGO_PKG_VERSION"),
        "description": format!("Antigravity plugin for transparent compaction of {tools} using tkr"),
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

    let has_pre = root
        .get("hooks")
        .and_then(|h| h.get("PreToolUse"))
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter()
                .any(|entry| has_hook_command(&entry.to_string(), "claude"))
        });
    let has_post = root
        .get("hooks")
        .and_then(|h| h.get("PostToolUse"))
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter()
                .any(|entry| has_hook_command(&entry.to_string(), "post"))
        });

    if has_pre && has_post {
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

    if !has_pre {
        let pre_arr = hooks_obj
            .entry("PreToolUse")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "PreToolUse must be an array")
            })?;
        let hook_cmd = resolve_tkr_hook_command("claude");
        pre_arr.push(json!({
            "matcher": "Bash",
            "hooks": [{
                "type": "command",
                "command": hook_cmd
            }]
        }));
    }

    if !has_post {
        let post_arr = hooks_obj
            .entry("PostToolUse")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "PostToolUse must be an array")
            })?;
        let post_cmd = resolve_tkr_hook_command("post");
        post_arr.push(json!({
            "matcher": "mcp__.*|WebFetch",
            "hooks": [{
                "type": "command",
                "command": post_cmd
            }]
        }));
    }

    let existed = settings_path.exists();
    fs::create_dir_all(&claude_dir)?;
    fs::write(&settings_path, serde_json::to_string_pretty(&root)? + "\n")?;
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

    let already = root
        .get("hooks")
        .and_then(|h| h.get("beforeShellExecution"))
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter()
                .any(|entry| has_hook_command(&entry.to_string(), "cursor"))
        });

    if already {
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

    arr.push(json!({
        "command": resolve_tkr_hook_command("cursor"),
        "timeout": 5
    }));

    fs::create_dir_all(&cursor_dir)?;
    fs::write(&hooks_path, serde_json::to_string_pretty(&root)? + "\n")?;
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

    // Why: Codex CLI expects lifecycle events like `PreToolUse` at the root of `hooks.json`.
    let already = root
        .get("PreToolUse")
        .and_then(Value::as_array)
        .is_some_and(|arr| {
            arr.iter()
                .any(|entry| has_hook_command(&entry.to_string(), "codex"))
        });

    if already {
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
    let pre_arr = obj
        .entry("PreToolUse")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "PreToolUse must be an array"))?;

    pre_arr.push(json!({
        "matcher": "Bash",
        "hooks": [{
            "type": "command",
            "command": resolve_tkr_hook_command("codex")
        }]
    }));

    fs::create_dir_all(&codex_dir)?;
    fs::write(&hooks_path, serde_json::to_string_pretty(&root)? + "\n")?;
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
// Delegates bash command rewriting to `tkr rewrite` and fails open on any error.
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

export const TokrimPlugin = async () => ({{
  "tool.execute.before": async (input: any, output: any) => {{
    if (input?.tool !== "bash" || typeof output?.args?.command !== "string") {{
      return;
    }}
    const rewritten = rewriteCommand(output.args.command);
    if (rewritten) {{
      output.args.command = rewritten;
    }}
  }},
}});

export default TokrimPlugin;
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
    if let Some(parent) = plugin_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&plugin_path, desired)?;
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
// Delegates bash command rewriting to `tkr rewrite` and fails open on any error.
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
    if let Some(parent) = ext_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&ext_path, desired)?;
    Ok(if existed {
        InitOutcome::Updated(ext_path)
    } else {
        InitOutcome::Created(ext_path)
    })
}
