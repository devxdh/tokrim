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

/// Lists distinct `tkr` executables found on `$PATH` (deduplicated by canonical path).
fn find_tkr_binaries_in_path() -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let mut seen_canon = Vec::new();
    let Some(path_var) = std::env::var_os("PATH") else {
        return found;
    };
    for dir in std::env::split_paths(&path_var) {
        let candidates = {
            #[cfg(windows)]
            {
                [dir.join("tkr.exe"), dir.join("tkr")]
            }
            #[cfg(not(windows))]
            {
                [dir.join("tkr")]
            }
        };
        for cand in candidates {
            if runner::is_executable(&cand) {
                let canon = fs::canonicalize(&cand).unwrap_or_else(|_| cand.clone());
                if !seen_canon.contains(&canon) {
                    seen_canon.push(canon);
                    found.push(cand);
                }
            }
        }
    }
    found
}

/// Runs `tkr doctor [--fix] [--dry-run] [--json] [--quiet|-q] [--no-color]` to verify upstream binaries,
/// environment, and active agent setups across all supported agents.
pub fn run_doctor_with_args(args: &[String]) -> i32 {
    if args.iter().any(|a| matches!(a.as_str(), "--help" | "-h")) {
        println!(
            "Usage: tkr doctor [--fix] [--dry-run] [--json] [--quiet|-q] [--no-color]\n\n\
             Checks upstream tools, shell PATH, Tab completions, rtk coexistence, and agent setup.\n\n\
             Options:\n  \
               --fix        Auto-repair stale rules/hooks (existing agents only), rtk exclusions, and completions\n  \
               --dry-run    Preview what --fix would do without changing files\n  \
               --json       Print machine-readable JSON output\n  \
               -q, --quiet  Print only warnings and exit non-zero if any exist\n  \
               --no-color   Disable ANSI colors\n  \
               -h, --help   Print help"
        );
        return 0;
    }

    let mut as_json = false;
    let mut quiet = false;
    let mut do_fix = false;
    let mut dry_run = false;
    let mut no_color = false;
    for arg in args {
        match arg.as_str() {
            "--json" => as_json = true,
            "--quiet" | "-q" => quiet = true,
            "--fix" => do_fix = true,
            "--dry-run" => dry_run = true,
            "--no-color" => no_color = true,
            other => {
                let flags = [
                    "--fix",
                    "--dry-run",
                    "--json",
                    "--quiet",
                    "-q",
                    "--no-color",
                    "--help",
                ];
                if let Some(sug) = ui::did_you_mean(other, &flags) {
                    eprintln!("tkr doctor: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr doctor: unknown option '{other}'");
                }
                return 2;
            }
        }
    }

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
    let mut extra_warnings: Vec<String> = Vec::new();
    if !path_ok {
        warnings.push(
            "tkr is not in non-interactive shell PATH (run `tkr init --hook` or add ~/.local/bin to PATH)".to_string(),
        );
    }
    let path_bins = find_tkr_binaries_in_path();
    if path_bins.len() > 1 {
        let joined: Vec<String> = path_bins
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        let msg = format!(
            "multiple tkr binaries found on PATH ({}); remove stale copies so hooks and CLI run the same version",
            joined.join(", ")
        );
        warnings.push(msg.clone());
        extra_warnings.push(msg);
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
            let detected = target.is_detected(h);
            let rules_path = h.join(target.rel_path());
            let (status, fix) = inspect_agent_status(h, target, detected, &rules_path);
            let hook_state = match target {
                AgentTarget::Agy
                | AgentTarget::Claude
                | AgentTarget::Cursor
                | AgentTarget::Codex
                | AgentTarget::GeminiCli
                | AgentTarget::Copilot
                | AgentTarget::OpenClaw
                | AgentTarget::Cline
                | AgentTarget::OpenCode
                | AgentTarget::Pi => match apply_hook(h, target, true) {
                    Ok(_) => match super::hooks::hook_state(h, target) {
                        super::hooks::HookState::InstalledCurrent => Some("ok".to_string()),
                        super::hooks::HookState::InstalledOutdated => {
                            warnings.push(format!(
                                "{}: hook outdated (run `tkr init --upgrade-existing --yes`)",
                                target.name()
                            ));
                            Some("outdated".to_string())
                        }
                        super::hooks::HookState::NotInstalled => Some("off".to_string()),
                    },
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
            let msg = "cursor: both tkr hook and tkr MCP are enabled (duplicate schema token cost; run `tkr mcp init --remove --agent cursor`)"
                .to_string();
            warnings.push(msg.clone());
            extra_warnings.push(msg);
        }
    }

    // Warn locally when any tool's `.raw` recall rate is high (>= 5 spills and >= 20% recalled).
    let stats_path = crate::stats::default_stats_path();
    if let Ok(detailed) = crate::stats::read_detailed_from_path(&stats_path) {
        for t in detailed.by_tool {
            if t.spills >= 5 && t.recalls * 100 >= t.spills * 20 {
                let pct = (t.recalls * 100) / t.spills;
                let msg = format!(
                    "{}: high .raw recall rate ({}%, {}/{} spills recalled; consider loosening its filter)",
                    t.tool, pct, t.recalls, t.spills
                );
                warnings.push(msg.clone());
                extra_warnings.push(msg);
            }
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

    if as_json && !do_fix {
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

    if quiet && !do_fix {
        for w in &warnings {
            println!("[warn] {w}");
        }
        return if warnings.is_empty() { 0 } else { 1 };
    }

    let p = ui::Palette::for_stdout(no_color);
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
                "  {}[info]{}  Remote SSH detected: ensure tkr & rules are installed on this host.",
                p.cyan, p.reset
            );
        } else {
            println!(
                "  {}[info]{}  Container/cloud environment detected: add tkr install + init to your setup script.",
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
                "  {}[ok]{}    {:<14} -> {}",
                p.green,
                p.reset,
                tool,
                bin_path.display()
            ),
            None => println!(
                "  {}[miss]{}  {:<14} not found in PATH",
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
                "  {}[info]{}  could not detect shell (run `tkr completions --install <bash|zsh|fish|powershell>`)",
                p.dim, p.reset
            );
        }
    }

    println!("\n{}Agent configurations:{}", p.bold, p.reset);
    for (name, status, hook_state, fix) in &agent_rows {
        let hook_note = match hook_state.as_deref() {
            Some("off") if status == "not installed" => String::new(),
            Some(h) => format!(", hook: {h}"),
            None => String::new(),
        };
        let status_color = if status.starts_with("configured") && fix.is_none() {
            p.green
        } else if status == "not installed" {
            p.dim
        } else {
            p.yellow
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

    if !extra_warnings.is_empty() {
        println!("\n{}Warnings:{}", p.bold, p.reset);
        for w in &extra_warnings {
            println!("  {}[warn]{}  {w}", p.yellow, p.reset);
        }
    }

    let has_stale_agents = agent_rows.iter().any(|(_, status, hook, _)| {
        status.starts_with("outdated")
            || status.contains("legacy")
            || status.contains("unversioned")
            || hook.as_deref() == Some("outdated")
    });
    let has_missing_rtk = !rtk_missing.is_empty();
    let has_missing_completions = shell_name.is_some() && !completions_installed;
    let has_fixable = has_stale_agents || has_missing_rtk || has_missing_completions;

    if do_fix {
        println!("\n{}Auto-fix:{}", p.bold, p.reset);
        let mut fixed_any = false;
        let mut failed_any = false;

        if has_stale_agents {
            fixed_any = true;
            if dry_run {
                println!(
                    "  {}[dry-run]{} would refresh rules/hooks for already-configured agents",
                    p.cyan, p.reset
                );
            } else {
                let init_args = vec!["--upgrade-existing".to_string(), "--yes".to_string()];
                let rc = super::run_init(&init_args);
                if rc == 0 {
                    println!(
                        "  {}[ok]{}    refreshed rules for already-configured agents",
                        p.green, p.reset
                    );
                } else {
                    println!(
                        "  {}[err]{}   failed to refresh agent rules",
                        p.red, p.reset
                    );
                    failed_any = true;
                }
            }
        }

        if has_missing_rtk {
            fixed_any = true;
            if dry_run {
                println!(
                    "  {}[dry-run]{} would update rtk config to exclude tkr-owned tools",
                    p.cyan, p.reset
                );
            } else if let Some(ref h) = home {
                let cfg_path = rtk::resolve_rtk_config_path(h);
                match rtk::apply_rtk_exclusions_to_path(&cfg_path, false) {
                    Ok(_) => {
                        println!(
                            "  {}[ok]{}    updated rtk exclusions for tkr-owned tools ({})",
                            p.green,
                            p.reset,
                            cfg_path.display()
                        );
                    }
                    Err(e) => {
                        println!(
                            "  {}[err]{}   failed to update rtk exclusions: {e}",
                            p.red, p.reset
                        );
                        failed_any = true;
                    }
                }
            }
        }

        if has_missing_completions && let Some(sh) = shell_name {
            fixed_any = true;
            match completions::install_for_shell(sh, dry_run) {
                Ok(path) if dry_run => {
                    println!(
                        "  {}[dry-run]{} would install {sh} Tab completions to {}",
                        p.cyan,
                        p.reset,
                        path.display()
                    );
                }
                Ok(path) => {
                    println!(
                        "  {}[ok]{}    installed {sh} Tab completions ({})",
                        p.green,
                        p.reset,
                        path.display()
                    );
                }
                Err(msg) => {
                    println!(
                        "  {}[err]{}   could not install {sh} completions: {msg}",
                        p.red, p.reset
                    );
                    failed_any = true;
                }
            }
        }

        if !fixed_any {
            println!(
                "  {}[ok]{}    nothing to fix; everything looks good",
                p.green, p.reset
            );
        }
        return if failed_any { 1 } else { 0 };
    }

    if has_fixable {
        println!(
            "\nTip: run {}tkr doctor --fix{} to repair these automatically (add --dry-run to preview).",
            p.bold, p.reset
        );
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
        AgentTarget::GeminiCli => "--gemini-cli --hook --yes",
        AgentTarget::Copilot => "--copilot --hook --yes",
        AgentTarget::OpenClaw => "--openclaw --hook --yes",
        AgentTarget::Cline => "--cline --hook --yes",
        AgentTarget::OpenCode => "--opencode --hook --yes",
        AgentTarget::Pi => "--pi --hook --yes",
        AgentTarget::Cursor => "--cursor --hook --yes",
        AgentTarget::Windsurf => "--windsurf --yes",
    };
    let fix_cmd = format!("tkr init {init_flag}");

    if target == AgentTarget::Agy {
        if rules_path.exists() {
            let content = fs::read_to_string(rules_path).unwrap_or_default();
            let gemini_cli_installed = AgentTarget::GeminiCli.is_detected(home);
            let has_legacy = [AGY_GEMINI_REL_PATH, AGY_LEGACY_REL_PATH]
                .iter()
                .any(|&rel| {
                    if rel == AGY_GEMINI_REL_PATH && gemini_cli_installed {
                        return false;
                    }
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
