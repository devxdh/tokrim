//! Capability-based installer for `tkr mcp init`.
//!
//! Automatically targets **Tier 2 (hook-less / GUI)** MCP clients:
//! - Claude Desktop (`claude-desktop`)
//! - Windsurf (`windsurf`)
//! - Cline (`cline`)
//! - Zed (`zed`)
//!
//! **Tier 1 (hook-capable)** clients (`claude-code`, `antigravity`, `codex`, `opencode`, `cursor`)
//! are NOT configured by default because `tkr init` hooks give deterministic interception with
//! zero per-turn schema token overhead. Users can still opt in explicitly with `--agent cursor`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::init::{self, AgentTarget, hooks, rules};

/// MCP client targets supported by `tkr mcp init`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpAgent {
    ClaudeDesktop,
    Windsurf,
    Cline,
    Zed,
    Cursor,
}

impl McpAgent {
    /// All MCP client targets in stable display order.
    pub fn all() -> &'static [McpAgent] {
        &[
            McpAgent::ClaudeDesktop,
            McpAgent::Windsurf,
            McpAgent::Cline,
            McpAgent::Zed,
            McpAgent::Cursor,
        ]
    }

    /// Canonical CLI name used with `--agent`.
    pub fn name(self) -> &'static str {
        match self {
            McpAgent::ClaudeDesktop => "claude-desktop",
            McpAgent::Windsurf => "windsurf",
            McpAgent::Cline => "cline",
            McpAgent::Zed => "zed",
            McpAgent::Cursor => "cursor",
        }
    }

    /// True for Tier 2 (hook-less) clients that `tkr mcp init` auto-targets by default.
    pub fn is_tier2_default(self) -> bool {
        !matches!(self, McpAgent::Cursor)
    }

    /// Top-level JSON key holding MCP server definitions for this client.
    pub fn servers_key(self) -> &'static str {
        match self {
            McpAgent::Zed => "context_servers",
            _ => "mcpServers",
        }
    }

    /// Resolves the client's MCP config file path under `home`.
    pub fn config_path(self, home: &Path) -> PathBuf {
        let windows_roaming = || match init::home_dir() {
            Some(real_home) if real_home == home => std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join("AppData").join("Roaming")),
            _ => home.join("AppData").join("Roaming"),
        };

        match self {
            McpAgent::ClaudeDesktop => {
                if cfg!(target_os = "macos") {
                    home.join("Library")
                        .join("Application Support")
                        .join("Claude")
                        .join("claude_desktop_config.json")
                } else if cfg!(target_os = "windows") {
                    windows_roaming()
                        .join("Claude")
                        .join("claude_desktop_config.json")
                } else {
                    home.join(".config")
                        .join("Claude")
                        .join("claude_desktop_config.json")
                }
            }
            McpAgent::Windsurf => home
                .join(".codeium")
                .join("windsurf")
                .join("mcp_config.json"),
            McpAgent::Cline => {
                let base = if cfg!(target_os = "macos") {
                    home.join("Library")
                        .join("Application Support")
                        .join("Code")
                } else if cfg!(target_os = "windows") {
                    windows_roaming().join("Code")
                } else {
                    home.join(".config").join("Code")
                };
                base.join("User")
                    .join("globalStorage")
                    .join("saoudrizwan.claude-dev")
                    .join("settings")
                    .join("cline_mcp_settings.json")
            }
            McpAgent::Zed => {
                if cfg!(target_os = "windows") {
                    windows_roaming().join("Zed").join("settings.json")
                } else {
                    home.join(".config").join("zed").join("settings.json")
                }
            }
            McpAgent::Cursor => home.join(".cursor").join("mcp.json"),
        }
    }

    /// True when this client appears to be installed on the machine.
    pub fn is_detected(self, home: &Path) -> bool {
        let cfg = self.config_path(home);
        if cfg.exists() {
            return true;
        }
        match self {
            McpAgent::ClaudeDesktop | McpAgent::Windsurf | McpAgent::Cline | McpAgent::Zed => {
                cfg.parent().is_some_and(Path::exists)
            }
            McpAgent::Cursor => home.join(".cursor").exists(),
        }
    }

    fn parse(raw: &str) -> Option<McpAgent> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "claude-desktop" | "claudedesktop" => Some(McpAgent::ClaudeDesktop),
            "windsurf" => Some(McpAgent::Windsurf),
            "cline" => Some(McpAgent::Cline),
            "zed" => Some(McpAgent::Zed),
            "cursor" => Some(McpAgent::Cursor),
            _ => None,
        }
    }
}

/// Returns true when the given client config already contains a `tokrim` MCP entry.
pub fn is_mcp_configured(home: &Path, agent: McpAgent) -> bool {
    let path = agent.config_path(home);
    let Ok(raw) = fs::read_to_string(&path) else {
        return false;
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return false;
    };
    val.get(agent.servers_key())
        .and_then(Value::as_object)
        .is_some_and(|m| m.contains_key("tokrim"))
}

/// Outcome of applying or removing `tokrim` in a single client MCP config file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpInitOutcome {
    Created(PathBuf),
    Updated(PathBuf),
    AlreadyPresent(PathBuf),
    Removed(PathBuf),
    WouldModify(PathBuf),
}

/// Builds the JSON entry written under `mcpServers.tokrim` / `context_servers.tokrim`.
fn server_entry(agent: McpAgent, bin: &str) -> Value {
    match agent {
        McpAgent::Zed => json!({
            "command": {
                "path": bin,
                "args": ["mcp"],
                "env": {}
            }
        }),
        _ => json!({
            "command": bin,
            "args": ["mcp"]
        }),
    }
}

/// Merges `tokrim` into `agent`'s MCP JSON config without disturbing unrelated servers.
pub fn apply_mcp_config(home: &Path, agent: McpAgent, dry_run: bool) -> io::Result<McpInitOutcome> {
    let path = agent.config_path(home);
    let bin = hooks::resolve_tkr_binary_path();
    let key = agent.servers_key();
    let entry = server_entry(agent, &bin);

    let (mut root, existed) = if path.exists() {
        let raw = fs::read_to_string(&path)?;
        let val: Value = serde_json::from_str(&raw).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("invalid JSON in {}: {e}", path.display()),
            )
        })?;
        if !val.is_object() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{} must contain a top-level JSON object", path.display()),
            ));
        }
        (val, true)
    } else {
        (json!({}), false)
    };

    let obj = root.as_object_mut().expect("checked object");
    let servers = obj.entry(key.to_string()).or_insert_with(|| json!({}));
    let Some(servers_map) = servers.as_object_mut() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("`{key}` in {} must be a JSON object", path.display()),
        ));
    };

    if servers_map.get("tokrim") == Some(&entry) {
        return Ok(McpInitOutcome::AlreadyPresent(path));
    }

    if dry_run {
        return Ok(McpInitOutcome::WouldModify(path));
    }

    servers_map.insert("tokrim".to_string(), entry);
    let mut rendered = serde_json::to_string_pretty(&root)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    rendered.push('\n');
    rules::write_file_atomic(&path, rendered.as_bytes())?;

    Ok(if existed {
        McpInitOutcome::Updated(path)
    } else {
        McpInitOutcome::Created(path)
    })
}

/// Removes only the `tokrim` entry from `agent`'s MCP JSON config.
pub fn remove_mcp_config(
    home: &Path,
    agent: McpAgent,
    dry_run: bool,
) -> io::Result<McpInitOutcome> {
    let path = agent.config_path(home);
    if !path.exists() {
        return Ok(McpInitOutcome::AlreadyPresent(path));
    }
    let raw = fs::read_to_string(&path)?;
    let mut root: Value = serde_json::from_str(&raw).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid JSON in {}: {e}", path.display()),
        )
    })?;

    let key = agent.servers_key();
    let Some(servers_map) = root.get_mut(key).and_then(Value::as_object_mut) else {
        return Ok(McpInitOutcome::AlreadyPresent(path));
    };
    if !servers_map.contains_key("tokrim") {
        return Ok(McpInitOutcome::AlreadyPresent(path));
    }
    if dry_run {
        return Ok(McpInitOutcome::WouldModify(path));
    }

    servers_map.remove("tokrim");
    let mut rendered = serde_json::to_string_pretty(&root)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    rendered.push('\n');
    rules::write_file_atomic(&path, rendered.as_bytes())?;
    Ok(McpInitOutcome::Removed(path))
}

/// Runs `tkr mcp init [--agent <name|all>] [--dry-run] [--remove] [--print]`.
pub fn run_mcp_init(args: &[String]) -> i32 {
    if args.iter().any(|a| matches!(a.as_str(), "--help" | "-h")) {
        println!(
            "Usage: tkr mcp init [OPTIONS]\n\n\
             Auto-detects and configures hook-less (Tier 2) MCP clients:\n  \
               claude-desktop, windsurf, cline, zed\n\n\
             Hook-capable (Tier 1) clients (claude-code, antigravity, codex, opencode, cursor)\n\
             are skipped by default because `tkr init` hooks have zero schema token overhead.\n\n\
             Options:\n  \
               --agent <name>   Configure a specific client (claude-desktop, windsurf, cline, zed, cursor, all)\n  \
               --dry-run        Show what would change without writing files\n  \
               --remove         Remove only the `tokrim` MCP entry from detected/selected clients\n  \
               --print          Print a ready-to-paste JSON snippet and exit"
        );
        return 0;
    }

    let mut dry_run = false;
    let mut remove = false;
    let mut print_only = false;
    let mut agent_arg: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--dry-run" => dry_run = true,
            "--remove" => remove = true,
            "--print" => print_only = true,
            "--agent" => {
                let Some(val) = args.get(i + 1).filter(|v| !v.starts_with('-')) else {
                    eprintln!("tkr mcp init: missing value for --agent");
                    return 2;
                };
                agent_arg = Some(val.clone());
                i += 1;
            }
            _ if arg.starts_with("--agent=") => {
                let val = &arg["--agent=".len()..];
                if val.is_empty() {
                    eprintln!("tkr mcp init: missing value for --agent");
                    return 2;
                }
                agent_arg = Some(val.to_string());
            }
            other => {
                let flags = ["--agent", "--dry-run", "--remove", "--print", "--help"];
                if let Some(sug) = crate::ui::did_you_mean(other, &flags) {
                    eprintln!("tkr mcp init: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr mcp init: unknown option '{other}'");
                }
                return 2;
            }
        }
        i += 1;
    }

    if print_only {
        let bin = hooks::resolve_tkr_binary_path();
        let snippet = json!({
            "mcpServers": {
                "tokrim": {
                    "command": bin,
                    "args": ["mcp"]
                }
            }
        });
        println!("{}", serde_json::to_string_pretty(&snippet).unwrap());
        return 0;
    }
    let Some(home) = init::home_dir() else {
        eprintln!("tkr mcp init: could not determine home directory");
        return 1;
    };

    let targets: Vec<McpAgent> = match agent_arg.as_deref() {
        Some("all") => McpAgent::all().to_vec(),
        Some(raw) => match McpAgent::parse(raw) {
            Some(a) => vec![a],
            None => {
                let candidates = [
                    "claude-desktop",
                    "windsurf",
                    "cline",
                    "zed",
                    "cursor",
                    "all",
                ];
                if let Some(sug) = crate::ui::did_you_mean(raw, &candidates) {
                    eprintln!("tkr mcp init: unknown agent '{raw}'. Did you mean '{sug}'?");
                } else {
                    eprintln!(
                        "tkr mcp init: unknown agent '{}' (expected claude-desktop, windsurf, cline, zed, cursor, or all)",
                        raw
                    );
                }
                return 2;
            }
        },
        None => McpAgent::all()
            .iter()
            .copied()
            .filter(|a| a.is_tier2_default() && a.is_detected(&home))
            .collect(),
    };

    let explicit = agent_arg.is_some();
    let mut exit_code = 0;

    if targets.is_empty() && !remove {
        println!(
            "No supported hook-less MCP clients detected (claude-desktop, windsurf, cline, zed)."
        );
        println!(
            "Run `tkr mcp init --print` for a manual snippet or `--agent <name>` to configure explicitly."
        );
    }

    for agent in targets {
        if !remove
            && agent == McpAgent::Cursor
            && hooks::is_hook_installed(&home, AgentTarget::Cursor)
        {
            eprintln!(
                "Warning: cursor already has a `tkr` hook installed; enabling MCP too adds duplicate per-turn schema overhead."
            );
        }

        let res = if remove {
            remove_mcp_config(&home, agent, dry_run)
        } else {
            apply_mcp_config(&home, agent, dry_run)
        };

        match res {
            Ok(McpInitOutcome::Created(p)) => {
                println!("Configured {} MCP ({})", agent.name(), p.display())
            }
            Ok(McpInitOutcome::Updated(p)) => {
                println!("Updated {} MCP ({})", agent.name(), p.display())
            }
            Ok(McpInitOutcome::AlreadyPresent(p)) => {
                if remove {
                    println!("{}: no tokrim MCP entry ({})", agent.name(), p.display());
                } else {
                    println!("{}: already configured ({})", agent.name(), p.display());
                }
            }
            Ok(McpInitOutcome::Removed(p)) => {
                println!("Removed tokrim MCP from {} ({})", agent.name(), p.display())
            }
            Ok(McpInitOutcome::WouldModify(p)) => {
                println!(
                    "[dry-run] Would {} {} MCP ({})",
                    if remove { "remove" } else { "update" },
                    agent.name(),
                    p.display()
                )
            }
            Err(e) => {
                eprintln!("tkr mcp init: {}: {}", agent.name(), e);
                exit_code = 1;
            }
        }
    }

    // Gentle per-agent nudge for detected Tier 1 clients when running auto-detect.
    if !explicit && !remove {
        for &target in &[
            AgentTarget::Agy,
            AgentTarget::Claude,
            AgentTarget::Codex,
            AgentTarget::OpenCode,
            AgentTarget::Pi,
            AgentTarget::Cursor,
        ] {
            if home.join(target.detect_dir()).exists() {
                let hooked = hooks::is_hook_installed(&home, target);
                if !hooked {
                    println!(
                        "Note: {} detected; skipped MCP (hooks are faster and add no tool-schema overhead). Run `tkr init` instead.",
                        target.name()
                    );
                }
            }
        }
    }

    exit_code
}
