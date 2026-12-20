//! Diagnostics for `tkr doctor` (upstream binaries, RTK coexistence, PATH, and agent configs).

use std::fs;

use crate::runner;

use super::rules::{
    AGY_GEMINI_REL_PATH, AGY_LEGACY_REL_PATH, InitOutcome, TOKRIM_TAG, apply_to_file,
    find_tagged_block,
};
use super::{AgentTarget, apply_hook, home_dir, rtk};

/// Runs `tkr doctor` to verify upstream binaries (`gh`, `curl`, `wget`) and active agent setups.
pub fn run_doctor() -> i32 {
    println!("tkr {} doctor\n", env!("CARGO_PKG_VERSION"));
    println!("Upstream binaries in PATH:");
    for tool in [
        "gh", "glab", "kubectl", "docker", "git", "pytest", "ruff", "mypy", "pip", "uv", "cargo",
        "go", "vitest", "jest", "bun", "node", "tsc", "eslint", "biome", "prettier", "npm", "npx",
        "pnpm", "yarn", "vite", "esbuild", "next", "curl", "wget",
    ] {
        match runner::find_upstream_binary(tool) {
            Some(p) => println!("  [ok]    {:<7} -> {}", tool, p.display()),
            None => println!("  [miss]  {:<7} not found in PATH", tool),
        }
    }

    if let Some(rtk_bin) = runner::find_upstream_binary("rtk") {
        println!("\nRTK coexistence ({}):", rtk_bin.display());
        if let Some(home) = home_dir() {
            let rtk_cfg = rtk::resolve_rtk_config_path(&home);
            let missing = rtk::missing_rtk_exclusions(&rtk_cfg);
            if missing.is_empty() {
                println!(
                    "  [ok]    rtk excludes all {} tkr-owned tools ({})",
                    rtk::TKR_OWNED_TOOLS.len(),
                    rtk_cfg.display()
                );
            } else {
                println!("  [warn]  rtk still intercepts: {}", missing.join(", "));
                println!(
                    "          Run `tkr init --exclude-rtk` to add them to {}",
                    rtk_cfg.display()
                );
            }
        }
    }

    println!("\nNon-interactive shell visibility:");
    if is_tkr_in_noninteractive_shell() {
        println!("  [ok]    tkr is reachable in non-interactive shell PATH");
    } else {
        println!("  [warn]  tkr is NOT in non-interactive shell PATH (e.g. .bashrc brew shellenv)");
        println!(
            "          Re-run `tkr init --hook` to write the full path, or symlink into /usr/local/bin"
        );
    }

    println!("\nAgent configurations:");
    if let Some(home) = home_dir() {
        for &target in AgentTarget::all() {
            let detected = home.join(target.detect_dir()).exists();
            let rules_path = home.join(target.rel_path());
            let rule_status = if target == AgentTarget::Agy {
                if rules_path.exists() {
                    let content = fs::read_to_string(&rules_path).unwrap_or_default();
                    let has_legacy = [AGY_GEMINI_REL_PATH, AGY_LEGACY_REL_PATH]
                        .iter()
                        .any(|rel| {
                            fs::read_to_string(home.join(rel))
                                .map(|c| find_tagged_block(&c, TOKRIM_TAG).is_some())
                                .unwrap_or(false)
                        });
                    if content.contains("tkr cargo") && content.contains("tkr gh") {
                        if has_legacy {
                            "configured (plugin; legacy GEMINI.md tags found, run `tkr init`)"
                                .to_string()
                        } else {
                            "configured (plugin rules/AGENTS.md)".to_string()
                        }
                    } else {
                        "outdated (run `tkr init`)".to_string()
                    }
                } else if detected {
                    "detected (run `tkr init` to install plugin rules)".to_string()
                } else {
                    "not installed".to_string()
                }
            } else if rules_path.exists() {
                let content = fs::read_to_string(&rules_path).unwrap_or_default();
                if let Some((_, _, ver)) = find_tagged_block(&content, TOKRIM_TAG) {
                    let cur = env!("CARGO_PKG_VERSION");
                    match ver.as_deref() {
                        Some(v) if v == cur => format!("configured (v{v})"),
                        Some(v) => format!("outdated (v{v} -> v{cur}, run `tkr init`)"),
                        None => "configured (unversioned tag)".to_string(),
                    }
                } else if content.contains("tkr gh") {
                    "configured (legacy untagged)".to_string()
                } else if detected {
                    "detected (run `tkr init`)".to_string()
                } else {
                    "not installed".to_string()
                }
            } else if detected {
                "detected (run `tkr init`)".to_string()
            } else {
                "not installed".to_string()
            };
            let hook_note = match target {
                AgentTarget::Agy | AgentTarget::Claude => {
                    let hook_ok = apply_hook(&home, target, true)
                        .map(|o| matches!(o, InitOutcome::AlreadyPresent(_)))
                        .unwrap_or(false);
                    if hook_ok { ", hook: ok" } else { ", hook: off" }
                }
                _ => "",
            };
            println!("  {:<12} {}{}", target.name(), rule_status, hook_note);
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        let local_agents = cwd.join("AGENTS.md");
        if local_agents.exists() {
            let ok = apply_to_file(&local_agents, false, true)
                .map(|o| matches!(o, InitOutcome::AlreadyPresent(_)))
                .unwrap_or(false);
            println!(
                "\nProject AGENTS.md: {}",
                if ok {
                    "configured"
                } else {
                    "present (run `tkr init --project` to append)"
                }
            );
        }
    }

    0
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
