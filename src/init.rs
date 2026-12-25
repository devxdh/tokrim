//! AI agent configuration and diagnostics (`tkr init` and `tkr doctor`).
//!
//! `tkr init` writes idempotent `tkr` rules (and optional `PreToolUse` hooks or Code Mode rules)
//! into supported global agent files (`~/.gemini/config/plugins/tokrim/rules/AGENTS.md`,
//! `~/.claude/CLAUDE.md`, etc.) or project-level `./AGENTS.md`. `tkr doctor` checks `$PATH` for
//! supported upstream binaries and reports which agent configs and hooks are active.

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

mod doctor;
pub(crate) mod hooks;
pub mod rtk;
pub(crate) mod rules;
pub use doctor::{
    detect_environment, is_tkr_in_noninteractive_shell, run_doctor, run_doctor_with_args,
};
pub use hooks::{apply_hook, remove_hook, resolve_tkr_binary_path, resolve_tkr_hook_command};
use rules::{
    AGY_GEMINI_REL_PATH, AGY_LEGACY_REL_PATH, AGY_PLUGIN_REL_DIR, CODE_MODE_BLOCK,
    CODE_MODE_HEADER, HEADER, RULE_BLOCK, SLIM_RULE_BLOCK, apply_agy_plugin_rules,
    apply_to_file_with_block, remove_tagged_rules_from_file,
};
pub use rules::{
    CODEMODE_TAG, InitOutcome, TOKRIM_TAG, apply_section_to_file, apply_tagged_section_to_file,
    apply_to_file, find_tagged_block, remove_tagged_block, wrap_tagged_block,
};

/// Global AI coding agent configuration target supported by `tkr init`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentTarget {
    Agy,
    Claude,
    Codex,
    GeminiCli,
    Copilot,
    OpenClaw,
    OpenCode,
    Pi,
    Cursor,
    Cline,
    Windsurf,
}

impl AgentTarget {
    pub fn all() -> &'static [AgentTarget] {
        &[
            AgentTarget::Agy,
            AgentTarget::Claude,
            AgentTarget::Codex,
            AgentTarget::GeminiCli,
            AgentTarget::Copilot,
            AgentTarget::OpenClaw,
            AgentTarget::OpenCode,
            AgentTarget::Pi,
            AgentTarget::Cursor,
            AgentTarget::Cline,
            AgentTarget::Windsurf,
        ]
    }

    pub fn name(&self) -> &'static str {
        match self {
            AgentTarget::Agy => "antigravity",
            AgentTarget::Claude => "claude-code",
            AgentTarget::Codex => "codex",
            AgentTarget::GeminiCli => "gemini-cli",
            AgentTarget::Copilot => "copilot",
            AgentTarget::OpenClaw => "openclaw",
            AgentTarget::OpenCode => "opencode",
            AgentTarget::Pi => "pi",
            AgentTarget::Cursor => "cursor",
            AgentTarget::Cline => "cline",
            AgentTarget::Windsurf => "windsurf",
        }
    }

    /// Relative path under `$HOME` for each agent's global rules file.
    pub fn rel_path(&self) -> &'static str {
        match self {
            AgentTarget::Agy => ".gemini/config/plugins/tokrim/rules/AGENTS.md",
            AgentTarget::Claude => ".claude/CLAUDE.md",
            AgentTarget::Codex => ".codex/AGENTS.md",
            AgentTarget::GeminiCli => ".gemini/GEMINI.md",
            AgentTarget::Copilot => ".copilot/copilot-instructions.md",
            AgentTarget::OpenClaw => ".openclaw/AGENTS.md",
            AgentTarget::OpenCode => ".config/opencode/AGENTS.md",
            AgentTarget::Pi => ".pi/agent/AGENTS.md",
            AgentTarget::Cursor => ".cursor/rules/tokrim.mdc",
            AgentTarget::Cline => ".cline/AGENTS.md",
            AgentTarget::Windsurf => ".codeium/windsurf/memories/global_rules.md",
        }
    }

    /// Relative marker directory under `$HOME` indicating the agent is installed.
    pub fn detect_dir(&self) -> &'static str {
        match self {
            AgentTarget::Agy => ".gemini",
            AgentTarget::Claude => ".claude",
            AgentTarget::Codex => ".codex",
            AgentTarget::GeminiCli => ".gemini",
            AgentTarget::Copilot => ".copilot",
            AgentTarget::OpenClaw => ".openclaw",
            AgentTarget::OpenCode => ".config/opencode",
            AgentTarget::Pi => ".pi/agent",
            AgentTarget::Cursor => ".cursor",
            AgentTarget::Cline => ".cline",
            AgentTarget::Windsurf => ".codeium/windsurf",
        }
    }

    /// Returns true when the agent looks installed under `home`.
    /// `GeminiCli` checks `~/.gemini/settings.json` so it does not falsely match Antigravity-only installs.
    pub fn is_detected(&self, home: &Path) -> bool {
        if *self == AgentTarget::GeminiCli {
            home.join(".gemini").join("settings.json").exists()
        } else {
            home.join(self.detect_dir()).exists()
        }
    }
}

/// Runs `tkr init [flags]` against `$HOME` (or `%USERPROFILE%` on Windows).
pub fn run_init(args: &[String]) -> i32 {
    let mut dry_run = false;
    let mut auto_yes = false;
    let mut install_hook = false;
    let mut exclude_rtk = false;
    let mut remove_rules = false;
    let mut include_code_mode = false;
    let mut project_only = false;
    let mut upgrade_existing = false;
    let mut explicit: Vec<AgentTarget> = Vec::new();
    let mut select_all = false;

    for arg in args {
        match arg.as_str() {
            "--dry-run" => dry_run = true,
            "--yes" | "-y" => auto_yes = true,
            "--hook" => install_hook = true,
            "--exclude-rtk" => exclude_rtk = true,
            "--remove" => remove_rules = true,
            "--code-mode" => include_code_mode = true,
            "--project" | "--local" => project_only = true,
            "--upgrade-existing" => upgrade_existing = true,
            "--all" => select_all = true,
            "--agy" | "--antigravity" | "--gemini" => explicit.push(AgentTarget::Agy),
            "--claude" => explicit.push(AgentTarget::Claude),
            "--codex" => explicit.push(AgentTarget::Codex),
            "--gemini-cli" => explicit.push(AgentTarget::GeminiCli),
            "--copilot" => explicit.push(AgentTarget::Copilot),
            "--openclaw" => explicit.push(AgentTarget::OpenClaw),
            "--cline" => explicit.push(AgentTarget::Cline),
            "--opencode" => explicit.push(AgentTarget::OpenCode),
            "--pi" => explicit.push(AgentTarget::Pi),
            "--cursor" => explicit.push(AgentTarget::Cursor),
            "--windsurf" => explicit.push(AgentTarget::Windsurf),
            "--help" | "-h" => {
                print_help();
                return 0;
            }
            other => {
                let flags = [
                    "--all",
                    "--agy",
                    "--antigravity",
                    "--claude",
                    "--codex",
                    "--gemini-cli",
                    "--copilot",
                    "--openclaw",
                    "--cline",
                    "--opencode",
                    "--cursor",
                    "--windsurf",
                    "--pi",
                    "--project",
                    "--hook",
                    "--code-mode",
                    "--remove",
                    "--exclude-rtk",
                    "--upgrade-existing",
                    "--yes",
                    "--dry-run",
                    "--help",
                ];
                if let Some(sug) = crate::ui::did_you_mean(other, &flags) {
                    eprintln!("tkr init: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr init: unknown option '{other}'");
                }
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
        if remove_rules {
            return match remove_tagged_rules_from_file(&agents_md, dry_run) {
                Ok(InitOutcome::Removed(p)) => {
                    println!("[removed] project ({})", p.display());
                    0
                }
                Ok(InitOutcome::WouldModify(p)) => {
                    println!("[dry-run] would remove tkr tags from {}", p.display());
                    0
                }
                Ok(_) => {
                    println!("[ok]      no tkr tags found in {}", agents_md.display());
                    0
                }
                Err(e) => {
                    eprintln!(
                        "tkr init: failed to remove from {}: {}",
                        agents_md.display(),
                        e
                    );
                    1
                }
            };
        }
        return run_project_init(&agents_md, dry_run, auto_yes, include_code_mode);
    }

    let Some(home) = home_dir() else {
        eprintln!("tkr init: could not determine home directory");
        return 1;
    };

    let targets: Vec<AgentTarget> = if select_all {
        AgentTarget::all().to_vec()
    } else if !explicit.is_empty() {
        explicit
    } else if upgrade_existing {
        AgentTarget::all()
            .iter()
            .copied()
            .filter(|&t| is_target_tokrim_configured(&home, t))
            .collect()
    } else {
        AgentTarget::all()
            .iter()
            .copied()
            .filter(|t| t.is_detected(&home))
            .collect()
    };

    if targets.is_empty() && !exclude_rtk {
        if upgrade_existing {
            return 0;
        }
        println!(
            "No installed agent config directories found in {}. Run `tkr init --all` or specify e.g. `--agy`, `--claude`, `--codex`.",
            home.display()
        );
        return 0;
    }

    if remove_rules {
        for &target in &targets {
            if target == AgentTarget::Agy {
                let plugin_rules = home.join(target.rel_path());
                if plugin_rules.exists() {
                    if dry_run {
                        println!("[dry-run] would remove {}", plugin_rules.display());
                    } else {
                        if let Err(e) = fs::remove_file(&plugin_rules) {
                            eprintln!(
                                "tkr init: failed to remove {}: {}",
                                plugin_rules.display(),
                                e
                            );
                            return 1;
                        }
                        if let Some(rules_dir) = plugin_rules.parent() {
                            let _ = fs::remove_dir(rules_dir);
                        }
                        println!("[removed] {} ({})", target.name(), plugin_rules.display());
                    }
                }
                for rel in [AGY_GEMINI_REL_PATH, AGY_LEGACY_REL_PATH] {
                    let legacy = home.join(rel);
                    if legacy.exists() {
                        match remove_tagged_rules_from_file(&legacy, dry_run) {
                            Ok(InitOutcome::Removed(path)) => {
                                println!("[removed] {} ({})", target.name(), path.display())
                            }
                            Ok(InitOutcome::WouldModify(path)) => {
                                println!(
                                    "[dry-run] would remove legacy tkr tags from {}",
                                    path.display()
                                )
                            }
                            Ok(_) => {}
                            Err(e) => {
                                eprintln!(
                                    "tkr init: failed to remove from {}: {}",
                                    legacy.display(),
                                    e
                                );
                                return 1;
                            }
                        }
                    }
                }
                match remove_hook(&home, AgentTarget::Agy, dry_run) {
                    Ok(InitOutcome::Removed(p)) => {
                        println!("[removed] {} hook ({})", target.name(), p.display())
                    }
                    Ok(InitOutcome::WouldModify(p)) => {
                        println!(
                            "[dry-run] would remove {} hook ({})",
                            target.name(),
                            p.display()
                        )
                    }
                    Ok(_) => {}
                    Err(e) => {
                        eprintln!("tkr init: failed to remove {} hook: {}", target.name(), e);
                        return 1;
                    }
                }
                let plugin_dir = home
                    .join(".gemini")
                    .join("config")
                    .join("plugins")
                    .join("tokrim");
                let manifest = plugin_dir.join("plugin.json");
                if manifest.exists() {
                    if dry_run {
                        println!("[dry-run] would remove {}", manifest.display());
                    } else {
                        let _ = fs::remove_file(&manifest);
                        let _ = fs::remove_dir(&plugin_dir);
                    }
                }
                continue;
            }
            let p = home.join(target.rel_path());
            match remove_tagged_rules_from_file(&p, dry_run) {
                Ok(InitOutcome::Removed(path)) => {
                    println!("[removed] {} ({})", target.name(), path.display())
                }
                Ok(InitOutcome::WouldModify(path)) => {
                    println!("[dry-run] would remove tkr tags from {}", path.display())
                }
                Ok(_) => {
                    println!(
                        "[ok]      no tagged tkr rules in {} ({})",
                        target.name(),
                        p.display()
                    )
                }
                Err(e) => {
                    eprintln!("tkr init: failed to remove from {}: {}", p.display(), e);
                    return 1;
                }
            }
            if matches!(
                target,
                AgentTarget::Claude
                    | AgentTarget::Cursor
                    | AgentTarget::Codex
                    | AgentTarget::GeminiCli
                    | AgentTarget::Copilot
                    | AgentTarget::OpenClaw
                    | AgentTarget::Cline
                    | AgentTarget::OpenCode
                    | AgentTarget::Pi
            ) {
                match remove_hook(&home, target, dry_run) {
                    Ok(InitOutcome::Removed(hp)) => {
                        println!("[removed] {} hook ({})", target.name(), hp.display())
                    }
                    Ok(InitOutcome::WouldModify(hp)) => {
                        println!(
                            "[dry-run] would remove {} hook ({})",
                            target.name(),
                            hp.display()
                        )
                    }
                    Ok(_) => {}
                    Err(e) => {
                        eprintln!("tkr init: failed to remove {} hook: {}", target.name(), e);
                        return 1;
                    }
                }
            }
        }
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

    let mut declined_rules = false;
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
                    declined_rules = true;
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
                        Ok(InitOutcome::Updated(p)) => {
                            println!(
                                "[upgraded] {} to v{} ({})",
                                target.name(),
                                env!("CARGO_PKG_VERSION"),
                                p.display()
                            )
                        }
                        Ok(InitOutcome::Removed(p)) => {
                            println!("[removed] {} ({})", target.name(), p.display())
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

    if include_code_mode {
        for &target in &targets {
            match apply_code_mode_to_target(&home, target, dry_run) {
                Ok(InitOutcome::Created(p))
                | Ok(InitOutcome::Appended(p))
                | Ok(InitOutcome::Updated(p)) => {
                    println!("[codemode] configured {} ({})", target.name(), p.display())
                }
                Ok(InitOutcome::AlreadyPresent(p)) => {
                    println!(
                        "[ok]       {} Code Mode already present ({})",
                        target.name(),
                        p.display()
                    )
                }
                Ok(InitOutcome::WouldModify(p)) => {
                    println!(
                        "[dry-run]  would add Code Mode to {} ({})",
                        target.name(),
                        p.display()
                    )
                }
                Ok(InitOutcome::Removed(_)) => {}
                Err(e) => {
                    eprintln!("tkr init: failed Code Mode for {}: {}", target.name(), e);
                    return 1;
                }
            }
        }
    }

    let hook_targets: Vec<AgentTarget> = targets
        .iter()
        .copied()
        .filter(|t| {
            matches!(
                t,
                AgentTarget::Agy
                    | AgentTarget::Claude
                    | AgentTarget::Cursor
                    | AgentTarget::Codex
                    | AgentTarget::GeminiCli
                    | AgentTarget::Copilot
                    | AgentTarget::OpenClaw
                    | AgentTarget::Cline
                    | AgentTarget::OpenCode
                    | AgentTarget::Pi
            )
        })
        .collect();

    if install_hook {
        for &target in &targets {
            if target == AgentTarget::Windsurf {
                println!(
                    "[info]    {} uses instruction files only (no command-rewrite hook)",
                    target.name()
                );
            }
        }
    }

    let want_hook = if install_hook {
        true
    } else if !dry_run && !auto_yes && !hook_targets.is_empty() {
        confirm(
            "Also install automatic tkr hooks/plugins (Antigravity/Claude/Cursor/Codex/Gemini CLI/Copilot/OpenClaw/Cline/OpenCode/Pi)? [y/N]: ",
            false,
        )
    } else {
        false
    };

    if want_hook {
        for target in hook_targets {
            match apply_hook(&home, target, dry_run) {
                Ok(InitOutcome::Created(p))
                | Ok(InitOutcome::Appended(p))
                | Ok(InitOutcome::Updated(p)) => {
                    println!("[hook]    configured {} ({})", target.name(), p.display());
                    if target == AgentTarget::Codex && !dry_run {
                        println!(
                            "[info]    open Codex and run `/hooks` once to trust tokrim's hook"
                        );
                    }
                    if !dry_run && !declined_rules {
                        let _ = apply_to_target(&home, target, false);
                    }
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
                Ok(InitOutcome::Removed(_)) => {}
                Err(e) => {
                    eprintln!("tkr init: failed to install {} hook: {}", target.name(), e);
                    return 1;
                }
            }
        }
    }

    if exclude_rtk {
        let rtk_cfg = rtk::resolve_rtk_config_path(&home);
        match rtk::apply_rtk_exclusions_to_path(&rtk_cfg, dry_run) {
            Ok(InitOutcome::Created(p))
            | Ok(InitOutcome::Appended(p))
            | Ok(InitOutcome::Updated(p)) => {
                println!("[rtk]     excluded tkr-owned tools in {}", p.display());
            }
            Ok(InitOutcome::AlreadyPresent(p)) => {
                println!(
                    "[ok]      rtk already excludes all tkr-owned tools ({})",
                    p.display()
                );
            }
            Ok(InitOutcome::WouldModify(p)) => {
                println!(
                    "[dry-run] would add tkr-owned tools to [hooks].exclude_commands in {}",
                    p.display()
                );
            }
            Ok(InitOutcome::Removed(_)) => {}
            Err(e) => {
                eprintln!("tkr init: failed to update rtk config: {}", e);
                return 1;
            }
        }
    }

    if !dry_run && !upgrade_existing {
        if let Some(env_kind) = detect_environment() {
            println!(
                "[info]    detected {env_kind} environment — run `tkr doctor` to verify remote setup"
            );
        }
        if !is_tkr_in_noninteractive_shell() {
            println!(
                "[warn]    tkr is not in non-interactive shell PATH — pass `--hook` so hooks store the full path, or add ~/.local/bin to PATH"
            );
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

/// Returns true only when `target` already contains a `tokrim`-owned file or HTML-tagged block.
/// Used by `tkr init --upgrade-existing` so post-update sync never opts users into new agents.
pub fn is_target_tokrim_configured(home: &Path, target: AgentTarget) -> bool {
    if target == AgentTarget::Agy {
        if home.join(target.rel_path()).exists()
            || home.join(AGY_PLUGIN_REL_DIR).join("hooks.json").exists()
        {
            return true;
        }
        return [AGY_GEMINI_REL_PATH, AGY_LEGACY_REL_PATH]
            .iter()
            .any(|rel| {
                fs::read_to_string(home.join(rel))
                    .map(|c| find_tagged_block(&c, TOKRIM_TAG).is_some())
                    .unwrap_or(false)
            });
    }
    if target == AgentTarget::OpenCode && home.join(hooks::OPENCODE_PLUGIN_REL_PATH).exists() {
        return true;
    }
    if target == AgentTarget::Pi && home.join(hooks::PI_EXTENSION_REL_PATH).exists() {
        return true;
    }
    if hooks::is_hook_installed(home, target) {
        return true;
    }
    fs::read_to_string(home.join(target.rel_path()))
        .map(|c| find_tagged_block(&c, TOKRIM_TAG).is_some())
        .unwrap_or(false)
}

/// Idempotently creates, appends, or upgrades `tkr` rules for `target` under `home`.
///
/// Uses the slim `.raw`-first rule block automatically when a native hook or plugin is
/// already installed for `target`, saving prompt tokens on every turn.
pub fn apply_to_target(home: &Path, target: AgentTarget, dry_run: bool) -> io::Result<InitOutcome> {
    let slim = hooks::is_hook_installed(home, target);
    if target == AgentTarget::Agy {
        return apply_agy_plugin_rules(home, false, slim, dry_run);
    }
    let path = home.join(target.rel_path());
    let block = if slim { SLIM_RULE_BLOCK } else { RULE_BLOCK };
    apply_to_file_with_block(&path, block, target == AgentTarget::Cursor, dry_run)
}

/// Idempotently creates, appends, or upgrades `Code Mode` rules for `target` under `home`.
pub fn apply_code_mode_to_target(
    home: &Path,
    target: AgentTarget,
    dry_run: bool,
) -> io::Result<InitOutcome> {
    if target == AgentTarget::Agy {
        let slim = hooks::is_hook_installed(home, AgentTarget::Agy);
        return apply_agy_plugin_rules(home, true, slim, dry_run);
    }
    let path = home.join(target.rel_path());
    apply_tagged_section_to_file(
        &path,
        CODEMODE_TAG,
        CODE_MODE_HEADER,
        CODE_MODE_BLOCK,
        "Code Mode",
        target == AgentTarget::Cursor,
        dry_run,
    )
}

fn run_project_init(
    agents_md: &Path,
    dry_run: bool,
    auto_yes: bool,
    include_code_mode: bool,
) -> i32 {
    match apply_to_file(agents_md, false, true) {
        Ok(InitOutcome::AlreadyPresent(p)) => {
            println!(
                "[ok]      project AGENTS.md already configured ({})",
                p.display()
            );
            if !include_code_mode {
                return 0;
            }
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
        Ok(InitOutcome::Updated(p)) => {
            println!(
                "[upgraded] project AGENTS.md to v{} ({})",
                env!("CARGO_PKG_VERSION"),
                p.display()
            )
        }
        Ok(InitOutcome::AlreadyPresent(_))
        | Ok(InitOutcome::WouldModify(_))
        | Ok(InitOutcome::Removed(_)) => {}
        Err(e) => {
            eprintln!("tkr init: failed for {}: {}", agents_md.display(), e);
            return 1;
        }
    }

    if include_code_mode {
        match apply_section_to_file(
            agents_md,
            CODE_MODE_HEADER,
            CODE_MODE_BLOCK,
            "Code Mode",
            false,
            dry_run,
        ) {
            Ok(InitOutcome::Created(p))
            | Ok(InitOutcome::Appended(p))
            | Ok(InitOutcome::Updated(p)) => {
                println!("[codemode] added Code Mode to {}", p.display())
            }
            Ok(InitOutcome::AlreadyPresent(p)) => {
                println!("[ok]       Code Mode already present ({})", p.display())
            }
            Ok(InitOutcome::WouldModify(_)) | Ok(InitOutcome::Removed(_)) => {}
            Err(e) => {
                eprintln!(
                    "tkr init: failed Code Mode for {}: {}",
                    agents_md.display(),
                    e
                );
                return 1;
            }
        }
    }

    0
}

pub(crate) fn home_dir() -> Option<PathBuf> {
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
           --agy        Antigravity (~/.gemini/config/plugins/tokrim/rules/AGENTS.md)\n  \
           --claude     Claude Code (~/.claude/CLAUDE.md)\n  \
           --codex      OpenAI Codex CLI (~/.codex/AGENTS.md)\n  \
           --opencode   OpenCode (~/.config/opencode/AGENTS.md)\n  \
           --pi         Pi (~/.pi/agent/AGENTS.md)\n  \
           --cursor     Cursor (~/.cursor/rules/tokrim.mdc)\n  \
           --windsurf   Windsurf (~/.codeium/windsurf/memories/global_rules.md)\n  \
           --project    Append tkr rules to ./AGENTS.md (for Groq CLI, Aider, etc.)\n  \
           --hook         Also install PreToolUse hook (Antigravity & Claude Code)\n  \
           --exclude-rtk  Add tkr-owned tools to rtk's [hooks].exclude_commands\n  \
           --remove       Remove version-tagged tkr rules from agent config files\n  \
           --code-mode    Also add agent-agnostic Code Mode efficiency rules\n  \
           --yes, -y      Skip confirmation prompt\n  \
           --dry-run      Preview changes without writing files"
    );
}
