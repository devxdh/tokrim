//! Diagnostics for `tkr doctor` (upstream binaries, RTK coexistence, PATH, environment, and agent configs).

use std::fs;
use std::path::Path;

use serde_json::json;

use crate::completions;
use crate::router::PRIMARY_BINARIES as SUPPORTED_BINARIES;
use crate::runner;
use crate::ui;

use super::rules::{
    AGY_GEMINI_REL_PATH, AGY_LEGACY_REL_PATH, InitOutcome, TOKRIM_TAG, apply_to_file,
    find_tagged_block,
};
use super::{AgentTarget, apply_hook, home_dir, rtk};

/// Runs `tkr doctor` with default flags.
pub fn run_doctor() -> i32 {
    run_doctor_with_args(&[])
}

/// Runs `tkr doctor [--json] [--quiet|-q]` to verify upstream binaries, environment, and active
/// agent setups across all 6 supported agents (`antigravity`, `claude-code`, `codex`, `opencode`,
/// `cursor`, `windsurf`).
pub fn run_doctor_with_args(args: &[String]) -> i32 {
    let as_json = args.iter().any(|a| a == "--json");
    let quiet = args.iter().any(|a| matches!(a.as_str(), "--quiet" | "-q"));

    let env_kind = detect_environment();
    let path_ok = is_tkr_in_noninteractive_shell();
    let home = home_dir();

    let mut binaries_json = Vec::new();
    let mut binaries_found = 0usize;
    for &tool in SUPPORTED_BINARIES {
        let found = runner::find_upstream_binary(tool);
        if found.is_some() {
            binaries_found += 1;
        }
        binaries_json.push(json!({
            "tool": tool,
            "path": found.as_ref().map(|p| p.to_string_lossy().into_owned()),
        }));
    }

    let rtk_bin = runner::find_upstream_binary("rtk");
    let rtk_missing = match (&rtk_bin, &home) {
        (Some(_), Some(h)) => rtk::missing_rtk_exclusions(&rtk::resolve_rtk_config_path(h)),
        _ => Vec::new(),
    };
    let rtk_cfg_path = home.as_ref().map(|h| {
        rtk::resolve_rtk_config_path(h)
            .to_string_lossy()
            .into_owned()
    });

    let mut warnings: Vec<String> = Vec::new();
    if !path_ok {
        warnings.push(
            "tkr is not in non-interactive shell PATH (run `tkr init --hook` or add ~/.local/bin to PATH)".to_string(),
        );
    }
    if !rtk_missing.is_empty() {
        warnings.push(format!(
            "rtk still intercepts {} tool(s): {} (run `tkr init --exclude-rtk`)",
            rtk_missing.len(),
            rtk_missing.join(", ")
        ));
    }

    let mut agents_json = Vec::new();
    let mut agent_rows: Vec<(String, String, Option<String>, Option<String>)> = Vec::new();
    if let Some(ref h) = home {
        for &target in AgentTarget::all() {
            let detected = h.join(target.detect_dir()).exists();
            let rules_path = h.join(target.rel_path());
            let (status, fix) = inspect_agent_status(h, target, detected, &rules_path);
            let hook_state = match target {
                AgentTarget::Agy
                | AgentTarget::Claude
                | AgentTarget::Cursor
                | AgentTarget::Codex
                | AgentTarget::OpenCode
                | AgentTarget::Pi => match apply_hook(h, target, true) {
                    Ok(InitOutcome::AlreadyPresent(_)) => Some("ok".to_string()),
                    Ok(_) => Some("off".to_string()),
                    Err(e) => {
                        warnings.push(format!("{}: hook config error ({})", target.name(), e));
                        Some("error".to_string())
                    }
                },
                _ => None,
            };
            if let Some(ref fix_cmd) = fix {
                warnings.push(format!("{}: {} ({})", target.name(), status, fix_cmd));
            }
            agents_json.push(json!({
                "agent": target.name(),
                "detected": detected,
                "status": status,
                "hook": hook_state,
                "fix": fix,
            }));
            agent_rows.push((target.name().to_string(), status, hook_state, fix));
        }

        // Warn when Cursor has both a `tkr` hook and `tkr` MCP enabled (duplicate schema tax).
        if super::hooks::is_hook_installed(h, AgentTarget::Cursor)
            && crate::mcp::init::is_mcp_configured(h, crate::mcp::init::McpAgent::Cursor)
        {
            warnings.push(
                "cursor: both tkr hook and tkr MCP are enabled (duplicate schema token cost; run `tkr mcp init --remove --agent cursor`)"
                    .to_string(),
            );
        }
    }

    let project_agents_status = std::env::current_dir()
        .ok()
        .map(|cwd| cwd.join("AGENTS.md"))
        .filter(|p| p.exists())
        .map(|p| {
            let ok = apply_to_file(&p, false, true)
                .map(|o| matches!(o, InitOutcome::AlreadyPresent(_)))
                .unwrap_or(false);
            if ok {
                "configured"
            } else {
                "present (run `tkr init --project` to append)"
            }
        });

    let shell_name = completions::detect_shell();
    let completions_installed = shell_name.is_some_and(completions::is_installed_for_shell);

    if as_json {
        let payload = json!({
            "version": env!("CARGO_PKG_VERSION"),
            "environment": env_kind,
            "noninteractive_path_ok": path_ok,
            "completions": {
                "shell": shell_name,
                "installed": completions_installed,
            },
            "binaries_found": binaries_found,
            "binaries_total": SUPPORTED_BINARIES.len(),
            "binaries": binaries_json,
            "rtk": rtk_bin.as_ref().map(|p| json!({
                "path": p.to_string_lossy(),
                "config_path": rtk_cfg_path,
                "missing_exclusions": rtk_missing,
            })),
            "agents": agents_json,
            "project_agents_md": project_agents_status,
            "warnings": warnings,
        });
        println!("{}", serde_json::to_string_pretty(&payload).unwrap());
        return if quiet && !warnings.is_empty() { 1 } else { 0 };
    }

    if quiet {
        for w in &warnings {
            println!("[warn] {w}");
        }
        return if warnings.is_empty() { 0 } else { 1 };
    }

    let p = ui::Palette::for_stdout(false);
    println!(
        "{}tkr {} doctor{}\n",
        p.bold,
        env!("CARGO_PKG_VERSION"),
        p.reset
    );
    if let Some(env_name) = env_kind {
        println!("{}Environment:{} {env_name}", p.bold, p.reset);
        if env_name == "ssh" {
            println!(
                "  {}[info]{}  Remote SSH detected — ensure tkr & rules are installed on this host.",
                p.cyan, p.reset
            );
        } else {
            println!(
                "  {}[info]{}  Container/cloud environment detected — add tkr install + init to your setup script.",
                p.cyan, p.reset
            );
        }
        println!();
    }

    println!(
        "{}Upstream binaries in PATH ({}/{} found):{}",
        p.bold,
        binaries_found,
        SUPPORTED_BINARIES.len(),
        p.reset
    );
    for &tool in SUPPORTED_BINARIES {
        match runner::find_upstream_binary(tool) {
            Some(bin_path) => println!(
                "  {}[ok]{}    {:<8} -> {}",
                p.green,
                p.reset,
                tool,
                bin_path.display()
            ),
            None => println!(
                "  {}[miss]{}  {:<8} not found in PATH",
                p.dim, p.reset, tool
            ),
        }
    }

    if let Some(rtk_p) = rtk_bin {
        println!(
            "\n{}RTK coexistence ({}):{}",
            p.bold,
            rtk_p.display(),
            p.reset
        );
        if let Some(cfg) = rtk_cfg_path {
            if rtk_missing.is_empty() {
                println!(
                    "  {}[ok]{}    rtk excludes all {} tkr-owned tools ({})",
                    p.green,
                    p.reset,
                    rtk::TKR_OWNED_TOOLS.len(),
                    cfg
                );
            } else {
                println!(
                    "  {}[warn]{}  rtk still intercepts: {}",
                    p.yellow,
                    p.reset,
                    rtk_missing.join(", ")
                );
                println!("          Fix: tkr init --exclude-rtk");
            }
        }
    }

    println!("\n{}Non-interactive shell visibility:{}", p.bold, p.reset);
    if path_ok {
        println!(
            "  {}[ok]{}    tkr is reachable in non-interactive shell PATH",
            p.green, p.reset
        );
    } else {
        println!(
            "  {}[warn]{}  tkr is NOT in non-interactive shell PATH (e.g. .bashrc brew shellenv)",
            p.yellow, p.reset
        );
        println!("          Fix: tkr init --hook --yes  (or symlink tkr into /usr/local/bin)");
    }

    println!("\n{}Shell completions:{}", p.bold, p.reset);
    match shell_name {
        Some(sh) if completions_installed => {
            println!("  {}[ok]{}    {sh} completions installed", p.green, p.reset);
        }
        Some(sh) => {
            println!(
                "  {}[miss]{}  {sh} completions not installed (optional)",
                p.dim, p.reset
            );
            println!("          Fix: tkr completions --install {sh}");
        }
        None => {
            println!(
                "  {}[info]{}  could not detect shell (run `tkr completions --install <bash|zsh|fish>`)",
                p.dim, p.reset
            );
        }
    }

    println!("\n{}Agent configurations:{}", p.bold, p.reset);
    for (name, status, hook_state, fix) in &agent_rows {
        let hook_note = match hook_state.as_deref() {
            Some(h) => format!(", hook: {h}"),
            None => String::new(),
        };
        let status_color = match status.as_str() {
            "configured" => p.green,
            "not detected" => p.dim,
            _ => p.yellow,
        };
        println!(
            "  {:<12} {}{}{}{}",
            name, status_color, status, p.reset, hook_note
        );
        if name == "codex" && hook_state.as_deref() == Some("ok") {
            println!("               Note: run `/hooks` once in Codex to trust tokrim's hook");
        }
        if let Some(fix_cmd) = fix {
            println!("               Fix: {fix_cmd}");
        }
    }

    if let Some(proj) = project_agents_status {
        println!("\n{}Project AGENTS.md:{} {proj}", p.bold, p.reset);
    }

    0
}

fn inspect_agent_status(
    home: &Path,
    target: AgentTarget,
    detected: bool,
    rules_path: &Path,
) -> (String, Option<String>) {
    let init_flag = match target {
        AgentTarget::Agy => "--agy --hook --yes",
        AgentTarget::Claude => "--claude --hook --yes",
        AgentTarget::Codex => "--codex --hook --yes",
        AgentTarget::OpenCode => "--opencode --hook --yes",
        AgentTarget::Pi => "--pi --hook --yes",
        AgentTarget::Cursor => "--cursor --hook --yes",
        AgentTarget::Windsurf => "--windsurf --yes",
    };
    let fix_cmd = format!("tkr init {init_flag}");

    if target == AgentTarget::Agy {
        if rules_path.exists() {
            let content = fs::read_to_string(rules_path).unwrap_or_default();
            let has_legacy = [AGY_GEMINI_REL_PATH, AGY_LEGACY_REL_PATH]
                .iter()
                .any(|rel| {
                    fs::read_to_string(home.join(rel))
                        .map(|c| find_tagged_block(&c, TOKRIM_TAG).is_some())
                        .unwrap_or(false)
                });
            let is_current = (content.contains("tkr cargo") && content.contains("tkr gh"))
                || content.contains("TKR Auto-Hook Active");
            if is_current {
                if has_legacy {
                    return (
                        "configured (plugin; legacy GEMINI.md tags found)".to_string(),
                        Some(fix_cmd),
                    );
                }
                return ("configured (plugin rules/AGENTS.md)".to_string(), None);
            }
            return ("outdated".to_string(), Some(fix_cmd));
        }
        if detected {
            return ("detected (not configured)".to_string(), Some(fix_cmd));
        }
        return ("not installed".to_string(), None);
    }

    if rules_path.exists() {
        let content = fs::read_to_string(rules_path).unwrap_or_default();
        if let Some((_, _, ver)) = find_tagged_block(&content, TOKRIM_TAG) {
            let cur = env!("CARGO_PKG_VERSION");
            return match ver.as_deref() {
                Some(v) if v == cur => (format!("configured (v{v})"), None),
                Some(v) => (format!("outdated (v{v} -> v{cur})"), Some(fix_cmd)),
                None => ("configured (unversioned tag)".to_string(), Some(fix_cmd)),
            };
        }
        if content.contains("tkr gh") {
            return ("configured (legacy untagged)".to_string(), Some(fix_cmd));
        }
    }
    if detected {
        return ("detected (not configured)".to_string(), Some(fix_cmd));
    }
    ("not installed".to_string(), None)
}

/// Detects whether `tkr` is running inside SSH, a container, or a cloud dev environment.
pub fn detect_environment() -> Option<&'static str> {
    if std::env::var_os("CODESPACES").is_some() {
        return Some("codespaces");
    }
    if std::env::var_os("REMOTE_CONTAINERS").is_some() {
        return Some("devcontainer");
    }
    if std::env::var_os("container").is_some() || Path::new("/.dockerenv").exists() {
        return Some("container");
    }
    if std::env::var_os("SSH_CONNECTION").is_some()
        || std::env::var_os("SSH_CLIENT").is_some()
        || std::env::var_os("SSH_TTY").is_some()
    {
        return Some("ssh");
    }
    None
}

/// Checks whether `tkr` is reachable from a non-interactive shell (`sh -c` on Unix,
/// `cmd /C` on Windows), matching how agent `PreToolUse` hooks invoke commands.
pub fn is_tkr_in_noninteractive_shell() -> bool {
    #[cfg(unix)]
    {
        std::process::Command::new("sh")
            .args(["-c", "command -v tkr"])
            .output()
            .is_ok_and(|o| o.status.success())
    }
    #[cfg(not(unix))]
    {
        std::process::Command::new("cmd")
            .args(["/C", "where tkr"])
            .output()
            .is_ok_and(|o| o.status.success())
    }
}
