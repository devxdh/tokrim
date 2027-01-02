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
    let parsed = if agent == McpAgent::Zed {
        let cleaned = strip_jsonc_comments_and_trailing_commas(&raw);
        serde_json::from_str::<Value>(&cleaned)
    } else {
        serde_json::from_str::<Value>(&raw)
    };
    let Ok(val) = parsed else {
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
        let cleaned = if agent == McpAgent::Zed {
            strip_jsonc_comments_and_trailing_commas(&raw)
        } else {
            raw
        };
        let val: Value = serde_json::from_str(&cleaned).map_err(|e| {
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
    let cleaned = if agent == McpAgent::Zed {
        strip_jsonc_comments_and_trailing_commas(&raw)
    } else {
        raw
    };
    let mut root: Value = serde_json::from_str(&cleaned).map_err(|e| {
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
        let target_agent = agent_arg
            .as_deref()
            .and_then(McpAgent::parse)
            .unwrap_or(McpAgent::ClaudeDesktop);
        let snippet = json!({
            target_agent.servers_key(): {
                "tokrim": server_entry(target_agent, &bin)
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
        Some(raw) if raw.eq_ignore_ascii_case("all") => McpAgent::all().to_vec(),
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
        None if remove => McpAgent::all()
            .iter()
            .copied()
            .filter(|a| a.config_path(&home).exists())
            .collect(),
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
            AgentTarget::GeminiCli,
            AgentTarget::Copilot,
            AgentTarget::OpenClaw,
            AgentTarget::OpenCode,
            AgentTarget::Pi,
            AgentTarget::Cursor,
        ] {
            if target.is_detected(&home) {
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

/// Strips JSONC `//` line comments, `/* ... */` block comments, and trailing commas
/// before `}` / `]` (outside string literals) so Zed's default `settings.json` parses cleanly.
fn strip_jsonc_comments_and_trailing_commas(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut no_comments = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    let mut in_str = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            no_comments.push(b);
            if b == b'\\' && i + 1 < bytes.len() {
                no_comments.push(bytes[i + 1]);
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            in_str = true;
            no_comments.push(b);
            i += 1;
            continue;
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        no_comments.push(b);
        i += 1;
    }

    // Remove trailing commas immediately before `}` or `]`.
    let mut out = Vec::with_capacity(no_comments.len());
    let mut j = 0usize;
    in_str = false;
    while j < no_comments.len() {
        let b = no_comments[j];
        if in_str {
            out.push(b);
            if b == b'\\' && j + 1 < no_comments.len() {
                out.push(no_comments[j + 1]);
                j += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
            j += 1;
            continue;
        }
        if b == b'"' {
            in_str = true;
            out.push(b);
            j += 1;
            continue;
        }
        if b == b',' {
            let mut k = j + 1;
            while k < no_comments.len() && no_comments[k].is_ascii_whitespace() {
                k += 1;
            }
            if matches!(no_comments.get(k), Some(b'}' | b']')) {
                j += 1;
                continue;
            }
        }
        out.push(b);
        j += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
