use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

const RULE_BLOCK: &str = "\
- **TKR for GitHub & HTTP:** Always prefix `gh` (`pr view/comment/diff/list`, `issue view/comment/list`, `run view/list`, `api`), `curl`, and `wget` with `tkr` instead of `rtk` or bare commands (`tkr gh ...`, `tkr curl ...`, `tkr wget ...`). Never chain `rtk` and `tkr` together.\n\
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
    let mut explicit: Vec<AgentTarget> = Vec::new();
    let mut select_all = false;

    for arg in args {
        match arg.as_str() {
            "--dry-run" => dry_run = true,
            "--yes" | "-y" => auto_yes = true,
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

    if pending.is_empty() {
        return 0;
    }

    if dry_run {
        for (target, p) in &pending {
            println!("[dry-run] would update {} ({})", target.name(), p.display());
        }
        return 0;
    }

    if !auto_yes {
        println!("The following config files will be updated:");
        for (target, p) in &pending {
            println!("  - {} ({})", target.name(), p.display());
        }
        if !confirm_yes("Proceed? [Y/n]: ") {
            println!("\nSkipped editing files. Paste these lines into your agent config:\n");
            println!("{}{}", HEADER, RULE_BLOCK);
            return 0;
        }
    }

    for (target, _) in pending {
        match apply_to_target(&home, target, false) {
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

    0
}

fn confirm_yes(prompt: &str) -> bool {
    print!("{}", prompt);
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().lock().read_line(&mut line).is_err() {
        return false;
    }
    let ans = line.trim().to_ascii_lowercase();
    ans.is_empty() || ans == "y" || ans == "yes"
}

/// Idempotently creates or appends `tkr` rules for `target` under `home`.
pub fn apply_to_target(home: &Path, target: AgentTarget, dry_run: bool) -> io::Result<InitOutcome> {
    let path = home.join(target.rel_path());

    if path.exists() {
        let content = fs::read_to_string(&path)?;
        if content.contains("tkr gh") {
            return Ok(InitOutcome::AlreadyPresent(path));
        }
        if dry_run {
            return Ok(InitOutcome::WouldModify(path));
        }
        let mut file = OpenOptions::new().append(true).open(&path)?;
        if !content.is_empty() && !content.ends_with('\n') {
            file.write_all(b"\n")?;
        }
        file.write_all(RULE_BLOCK.as_bytes())?;
        return Ok(InitOutcome::Appended(path));
    }

    if dry_run {
        return Ok(InitOutcome::WouldModify(path));
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    if target == AgentTarget::Cursor {
        // Cursor `.mdc` rules use YAML frontmatter so they apply globally.
        file.write_all(
            b"---\ndescription: Use tkr to compact gh and curl output\nalwaysApply: true\n---\n\n",
        )?;
    }
    file.write_all(HEADER.as_bytes())?;
    file.write_all(RULE_BLOCK.as_bytes())?;
    Ok(InitOutcome::Created(path))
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
           --yes, -y    Skip confirmation prompt\n  \
           --dry-run    Preview changes without writing files"
    );
}
