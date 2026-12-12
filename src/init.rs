use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::runner;

const RULE_BLOCK: &str = "\
- **TKR for GitHub & HTTP:** Always prefix `gh` (`pr view/comment/diff/list`, `issue view/comment/list`, `run view/list`, `api`), `curl`, and `wget` with `tkr` instead of `rtk` or bare commands (`tkr gh ...`, `tkr curl ...`, `tkr wget ...`). Never chain `rtk` and `tkr` together.\n\
- **TKR Pipe for Scripts:** When a Python/Node script or command prints large raw JSON, HTML, diffs, or logs, pipe it through `| tkr pipe`.\n\
- **TKR Raw Recovery:** When `tkr` prints `[tkr: compacted ... | raw: /path/to/file.raw]`, inspect that `.raw` file locally with `grep` or `head` instead of re-running the command.\n";

const HEADER: &str = "## Token-Saving CLI & Web Rules\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentTarget {
    Agy,
    Claude,
    Codex,
    OpenCode,
    Cursor,
    Windsurf,
}

impl AgentTarget {
    pub fn all() -> &'static [AgentTarget] {
        &[
            AgentTarget::Agy,
            AgentTarget::Claude,
            AgentTarget::Codex,
            AgentTarget::OpenCode,
            AgentTarget::Cursor,
            AgentTarget::Windsurf,
        ]
    }

    pub fn name(&self) -> &'static str {
        match self {
            AgentTarget::Agy => "agy/gemini",
            AgentTarget::Claude => "claude-code",
            AgentTarget::Codex => "codex",
            AgentTarget::OpenCode => "opencode",
            AgentTarget::Cursor => "cursor",
            AgentTarget::Windsurf => "windsurf",
        }
    }

    /// Relative path under `$HOME` for each agent's global rules file.
    pub fn rel_path(&self) -> &'static str {
        match self {
            AgentTarget::Agy => ".gemini/GEMINI.md",
            AgentTarget::Claude => ".claude/CLAUDE.md",
            AgentTarget::Codex => ".codex/AGENTS.md",
            AgentTarget::OpenCode => ".config/opencode/AGENTS.md",
            AgentTarget::Cursor => ".cursor/rules/tokrim.mdc",
            AgentTarget::Windsurf => ".codeium/windsurf/memories/global_rules.md",
        }
    }

    /// Relative marker directory under `$HOME` indicating the agent is installed.
    pub fn detect_dir(&self) -> &'static str {
        match self {
            AgentTarget::Agy => ".gemini",
            AgentTarget::Claude => ".claude",
            AgentTarget::Codex => ".codex",
            AgentTarget::OpenCode => ".config/opencode",
            AgentTarget::Cursor => ".cursor",
            AgentTarget::Windsurf => ".codeium/windsurf",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitOutcome {
    Created(PathBuf),
    Appended(PathBuf),
    AlreadyPresent(PathBuf),
    WouldModify(PathBuf),
}

/// Runs `tkr init [flags]` against `$HOME` (or `%USERPROFILE%` on Windows).
pub fn run_init(args: &[String]) -> i32 {
    let mut dry_run = false;
    let mut auto_yes = false;
    let mut install_hook = false;
    let mut project_only = false;
    let mut explicit: Vec<AgentTarget> = Vec::new();
    let mut select_all = false;

    for arg in args {
        match arg.as_str() {
            "--dry-run" => dry_run = true,
            "--yes" | "-y" => auto_yes = true,
            "--hook" => install_hook = true,
            "--project" | "--local" => project_only = true,
            "--all" => select_all = true,
            "--agy" | "--antigravity" | "--gemini" => explicit.push(AgentTarget::Agy),
            "--claude" => explicit.push(AgentTarget::Claude),
            "--codex" => explicit.push(AgentTarget::Codex),
            "--opencode" => explicit.push(AgentTarget::OpenCode),
            "--cursor" => explicit.push(AgentTarget::Cursor),
            "--windsurf" => explicit.push(AgentTarget::Windsurf),
            "--help" | "-h" => {
                print_help();
                return 0;
            }
            other => {
                eprintln!("tkr init: unknown option '{}'", other);
                print_help();
                return 2;
            }
        }
    }

    if project_only {
        let Ok(cwd) = std::env::current_dir() else {
            eprintln!("tkr init: could not determine current directory");
            return 1;
        };
        let agents_md = cwd.join("AGENTS.md");
        return run_project_init(&agents_md, dry_run, auto_yes);
    }

    let Some(home) = home_dir() else {
        eprintln!("tkr init: could not determine home directory");
        return 1;
    };

    let targets: Vec<AgentTarget> = if select_all {
        AgentTarget::all().to_vec()
    } else if !explicit.is_empty() {
        explicit
    } else {
        AgentTarget::all()
            .iter()
            .copied()
            .filter(|t| home.join(t.detect_dir()).exists())
            .collect()
    };

    if targets.is_empty() {
        println!(
            "No installed agent config directories found in {}. Run `tkr init --all` or specify e.g. `--agy`, `--claude`, `--codex`.",
            home.display()
        );
        return 0;
    }

    // Preview which targets actually need changes before asking for confirmation.
    let mut pending: Vec<(AgentTarget, PathBuf)> = Vec::new();
    for &target in &targets {
        match apply_to_target(&home, target, true) {
            Ok(InitOutcome::WouldModify(p)) => pending.push((target, p)),
            Ok(InitOutcome::AlreadyPresent(p)) => {
                println!(
                    "[ok]      {} already configured ({})",
                    target.name(),
                    p.display()
                );
            }
            Ok(_) => {}
            Err(e) => {
                eprintln!("tkr init: failed for {}: {}", target.name(), e);
                return 1;
            }
        }
    }

    if !pending.is_empty() {
        if dry_run {
            for (target, p) in &pending {
                println!("[dry-run] would update {} ({})", target.name(), p.display());
            }
        } else {
            let mut proceed = auto_yes;
            if !auto_yes {
                println!("The following config files will be updated:");
                for (target, p) in &pending {
                    println!("  - {} ({})", target.name(), p.display());
                }
                proceed = confirm("Proceed? [Y/n]: ", true);
                if !proceed {
                    println!(
                        "\nSkipped editing files. Paste these lines into your agent config:\n"
                    );
                    println!("{}{}", HEADER, RULE_BLOCK);
                }
            }

            if proceed {
                for (target, _) in &pending {
                    match apply_to_target(&home, *target, false) {
                        Ok(InitOutcome::Created(p)) => {
                            println!("[created] {} ({})", target.name(), p.display())
                        }
                        Ok(InitOutcome::Appended(p)) => {
                            println!("[updated] {} ({})", target.name(), p.display())
                        }
                        Ok(InitOutcome::AlreadyPresent(p)) => {
                            println!(
                                "[ok]      {} already configured ({})",
                                target.name(),
                                p.display()
                            )
                        }
                        Ok(InitOutcome::WouldModify(_)) => {}
                        Err(e) => {
                            eprintln!("tkr init: failed for {}: {}", target.name(), e);
                            return 1;
                        }
                    }
                }
            }
        }
    }

    let hook_targets: Vec<AgentTarget> = targets
        .iter()
        .copied()
        .filter(|t| matches!(t, AgentTarget::Agy | AgentTarget::Claude))
        .collect();

    if install_hook {
        for &target in &targets {
            if !matches!(target, AgentTarget::Agy | AgentTarget::Claude) {
                println!(
                    "[info]    {} uses instruction files only (no PreToolUse hook)",
                    target.name()
                );
            }
        }
    }

    let want_hook = if install_hook {
        true
    } else if !dry_run && !auto_yes && !hook_targets.is_empty() {
        confirm(
            "Also install PreToolUse hook for automatic gh/curl/wget rewriting? [y/N]: ",
            false,
        )
    } else {
        false
    };

    if want_hook {
        for target in hook_targets {
            match apply_hook(&home, target, dry_run) {
                Ok(InitOutcome::Created(p)) | Ok(InitOutcome::Appended(p)) => {
                    println!("[hook]    configured {} ({})", target.name(), p.display())
                }
                Ok(InitOutcome::AlreadyPresent(p)) => {
                    println!(
                        "[ok]      {} hook already configured ({})",
                        target.name(),
                        p.display()
                    )
                }
                Ok(InitOutcome::WouldModify(p)) => {
                    println!(
                        "[dry-run] would install {} hook ({})",
                        target.name(),
                        p.display()
                    )
                }
                Err(e) => {
                    eprintln!("tkr init: failed to install {} hook: {}", target.name(), e);
                    return 1;
                }
            }
        }
    }

    0
}

fn confirm(prompt: &str, default_yes: bool) -> bool {
    print!("{}", prompt);
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().lock().read_line(&mut line).is_err() {
        return false;
    }
    let ans = line.trim().to_ascii_lowercase();
    if ans.is_empty() {
        default_yes
    } else {
        ans == "y" || ans == "yes"
    }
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

fn apply_hook_agy(home: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    let plugin_dir = home
        .join(".gemini")
        .join("config")
        .join("plugins")
        .join("tokrim");
    let hooks_path = plugin_dir.join("hooks.json");
    let plugin_path = plugin_dir.join("plugin.json");

    if hooks_path.exists()
        && fs::read_to_string(&hooks_path)
            .map(|c| c.contains("tkr hook antigravity"))
            .unwrap_or(false)
    {
        return Ok(InitOutcome::AlreadyPresent(hooks_path));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(hooks_path));
    }

    fs::create_dir_all(&plugin_dir)?;
    let plugin_json = json!({
        "name": "tokrim",
        "version": env!("CARGO_PKG_VERSION"),
        "description": "Antigravity plugin for transparent gh, curl, and wget compaction using tkr"
    });
    let hooks_json = json!({
        "tokrim-rewrite": {
            "enabled": true,
            "PreToolUse": [{
                "matcher": "run_command",
                "hooks": [{
                    "type": "command",
                    "command": "tkr hook antigravity",
                    "timeout": 5
                }]
            }]
        }
    });
    fs::write(
        &plugin_path,
        serde_json::to_string_pretty(&plugin_json)? + "\n",
    )?;
    fs::write(
        &hooks_path,
        serde_json::to_string_pretty(&hooks_json)? + "\n",
    )?;
    Ok(InitOutcome::Created(hooks_path))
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
                .any(|entry| entry.to_string().contains("tkr hook claude"))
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

    pre_arr.push(json!({
        "matcher": "Bash",
        "hooks": [{
            "type": "command",
            "command": "tkr hook claude"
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

/// Idempotently creates or appends `tkr` rules for `target` under `home`.
pub fn apply_to_target(home: &Path, target: AgentTarget, dry_run: bool) -> io::Result<InitOutcome> {
    let path = home.join(target.rel_path());
    apply_to_file(&path, target == AgentTarget::Cursor, dry_run)
}

/// Idempotently creates or appends `tkr` rules to any Markdown file (e.g. `./AGENTS.md`).
/// Never overwrites existing content.
pub fn apply_to_file(path: &Path, is_cursor_mdc: bool, dry_run: bool) -> io::Result<InitOutcome> {
    if path.exists() {
        let content = fs::read_to_string(path)?;
        if content.contains("tkr gh") {
            return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
        }
        if dry_run {
            return Ok(InitOutcome::WouldModify(path.to_path_buf()));
        }
        let mut file = OpenOptions::new().append(true).open(path)?;
        if !content.is_empty() && !content.ends_with('\n') {
            file.write_all(b"\n")?;
        }
        file.write_all(RULE_BLOCK.as_bytes())?;
        return Ok(InitOutcome::Appended(path.to_path_buf()));
    }

    if dry_run {
        return Ok(InitOutcome::WouldModify(path.to_path_buf()));
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    if is_cursor_mdc {
        // Cursor `.mdc` rules use YAML frontmatter so they apply globally.
        file.write_all(
            b"---\ndescription: Use tkr to compact gh and curl output\nalwaysApply: true\n---\n\n",
        )?;
    }
    file.write_all(HEADER.as_bytes())?;
    file.write_all(RULE_BLOCK.as_bytes())?;
    Ok(InitOutcome::Created(path.to_path_buf()))
}

fn run_project_init(agents_md: &Path, dry_run: bool, auto_yes: bool) -> i32 {
    match apply_to_file(agents_md, false, true) {
        Ok(InitOutcome::AlreadyPresent(p)) => {
            println!(
                "[ok]      project AGENTS.md already configured ({})",
                p.display()
            );
            return 0;
        }
        Ok(InitOutcome::WouldModify(p)) => {
            if dry_run {
                println!("[dry-run] would update project AGENTS.md ({})", p.display());
                return 0;
            }
            if !auto_yes {
                println!("The following project file will be updated:");
                println!("  - {}", p.display());
                if !confirm("Proceed? [Y/n]: ", true) {
                    println!(
                        "\nSkipped editing file. Paste these lines into {}:\n",
                        p.display()
                    );
                    println!("{}{}", HEADER, RULE_BLOCK);
                    return 0;
                }
            }
        }
        Ok(_) => {}
        Err(e) => {
            eprintln!("tkr init: failed for {}: {}", agents_md.display(), e);
            return 1;
        }
    }

    match apply_to_file(agents_md, false, false) {
        Ok(InitOutcome::Created(p)) => println!("[created] project AGENTS.md ({})", p.display()),
        Ok(InitOutcome::Appended(p)) => println!("[updated] project AGENTS.md ({})", p.display()),
        Ok(InitOutcome::AlreadyPresent(p)) => {
            println!(
                "[ok]      project AGENTS.md already configured ({})",
                p.display()
            )
        }
        Ok(InitOutcome::WouldModify(_)) => {}
        Err(e) => {
            eprintln!("tkr init: failed for {}: {}", agents_md.display(), e);
            return 1;
        }
    }
    0
}

/// Runs `tkr doctor` to verify upstream binaries (`gh`, `curl`, `wget`) and active agent setups.
pub fn run_doctor() -> i32 {
    println!("tkr {} doctor\n", env!("CARGO_PKG_VERSION"));
    println!("Upstream binaries in PATH:");
    for tool in ["gh", "curl", "wget"] {
        match runner::find_upstream_binary(tool) {
            Some(p) => println!("  [ok]    {:<5} -> {}", tool, p.display()),
            None => println!("  [miss]  {:<5} not found in PATH", tool),
        }
    }

    println!("\nAgent configurations:");
    if let Some(home) = home_dir() {
        for &target in AgentTarget::all() {
            let detected = home.join(target.detect_dir()).exists();
            let rules_ok = apply_to_target(&home, target, true)
                .map(|o| matches!(o, InitOutcome::AlreadyPresent(_)))
                .unwrap_or(false);
            let hook_note = match target {
                AgentTarget::Agy | AgentTarget::Claude => {
                    let hook_ok = apply_hook(&home, target, true)
                        .map(|o| matches!(o, InitOutcome::AlreadyPresent(_)))
                        .unwrap_or(false);
                    if hook_ok { ", hook: ok" } else { ", hook: off" }
                }
                _ => "",
            };
            let status = if rules_ok {
                "configured"
            } else if detected {
                "detected (run `tkr init`)"
            } else {
                "not installed"
            };
            println!("  {:<12} {}{}", target.name(), status, hook_note);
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

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

fn print_help() {
    println!(
        "Usage: tkr init [OPTIONS]\n\n\
         Adds tkr rules to AI coding agent global config files.\n\
         Without flags, updates only agents whose config directory already exists.\n\n\
         Options:\n  \
           --all        Configure all supported agents\n  \
           --agy        Antigravity / Gemini CLI (~/.gemini/GEMINI.md)\n  \
           --claude     Claude Code (~/.claude/CLAUDE.md)\n  \
           --codex      OpenAI Codex CLI (~/.codex/AGENTS.md)\n  \
           --opencode   OpenCode (~/.config/opencode/AGENTS.md)\n  \
           --cursor     Cursor (~/.cursor/rules/tokrim.mdc)\n  \
           --windsurf   Windsurf (~/.codeium/windsurf/memories/global_rules.md)\n  \
           --project    Append tkr rules to ./AGENTS.md (for Groq CLI, Aider, etc.)\n  \
           --hook       Also install PreToolUse hook (Antigravity & Claude Code)\n  \
           --yes, -y    Skip confirmation prompt\n  \
           --dry-run    Preview changes without writing files"
    );
}
