//! AI agent configuration and diagnostics (`tkr init` and `tkr doctor`).
//!
//! `tkr init` writes idempotent `tkr` rules (and optional `PreToolUse` hooks or Code Mode rules)
//! into supported global agent files (`~/.gemini/GEMINI.md`, `~/.claude/CLAUDE.md`, etc.) or
//! project-level `./AGENTS.md`. `tkr doctor` checks `$PATH` for `gh`/`curl`/`wget` and reports
//! which agent configs and hooks are active.

use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use crate::runner;

mod hooks;
pub mod rtk;
pub use hooks::{apply_hook, resolve_tkr_hook_command};

const RULE_BLOCK: &str = "\
- **TKR for GitHub, GitLab, Kubernetes, Docker, Git, Pytest, Cargo, JS/TS Tools & HTTP:** Prefix `gh` (`pr`, `issue`, `run`, `workflow`, `release`, `repo`, `search`, `cache`, `label`, `status`, `gist list`, `api`), `glab` (`mr`, `issue`, `ci`, `release`, `repo`, `label`, `api`), `kubectl` (`get`, `describe`, `logs`, `events`, `top`, `explain`, `rollout`, `api-resources`), `docker` (`ps`, `images`, `logs`, `inspect`, `compose logs/ps`, `info`, `stats --no-stream`), `git` (`diff`, `show`, `log`, `status`, `branch`, `stash list/show`), `pytest`, `cargo` (`test`, `build`, `check`, `clippy`, `doc`, `bench`, `fmt --check`), `vitest`, `jest`, `bun` (`test`, `run`, `build`, `audit`, `outdated`, `install`), `node --test`, `tsc`, `eslint`, `biome`, `prettier --check`, `npm`/`pnpm`/`yarn` (`test`, `run`, `audit`, `outdated`, `install`), `npx`, `vite build`, `esbuild`, `next` (`build`, `lint`, `info`), `curl`, and `wget` with `tkr` instead of `rtk` or bare commands (`tkr gh ...`, `tkr cargo ...`, `tkr npm test`, `tkr npx tsc --noEmit`, `tkr vite build`, `tkr curl ...`). Skip `tkr` when you already filter with `--jq`, `--template`, `-o jsonpath`, or pipes (`| jq`, `| grep`), and never chain `rtk` and `tkr` together.\n\
- **Read Web & API Output via `stdout`:** When fetching a web page or JSON API to read it, run `tkr curl -sL <url>` or `tkr wget -qO- <url>` directly to `stdout` — do **not** redirect `> file.html` (which bypasses `tkr` compaction and forces extra `grep` turns).\n\
- **TKR Pipe for Scripts:** When a Python/Node script or command prints large raw JSON, HTML, diffs, or logs, pipe it through `| tkr pipe`.\n\
- **TKR Raw-First Recovery (Mandatory):** Never re-run a command to get uncompacted output. When `tkr` prints `[tkr: compacted ... | raw: /path/to/file.raw]` and a needed detail is missing from the compacted output, **always `grep` or read that `.raw` file first**. Only run a new or follow-up command if the information is confirmed absent from the `.raw` file.\n";

const HEADER: &str = "## Token-Saving CLI & Web Rules\n";

const CODE_MODE_HEADER: &str = "\n## Code Mode (Max Token Efficiency)\n";

const CODE_MODE_BLOCK: &str = "\
- **Scripted Batching Over Multi-Turn Loops:** When inspecting, transforming, or aggregating data across multiple files, endpoints, or PRs, write a single short script (piped through `| tkr pipe` if large) that filters and prints only the distilled summary—avoid sequential round-trip tool calls.\n\
- **Targeted Reads Only:** Search for symbols first (e.g. `rg -n`), then read only the needed line range instead of dumping entire large files.\n\
- **Batch Independent Calls:** Issue independent file reads and shell commands in parallel in a single turn.\n\
- **Targeted Tests:** Run single test files or filtered test flags (`cargo test <name>`, `go test -run <name>`) so passing test logs don't flood context.\n";

/// Global AI coding agent configuration target supported by `tkr init`.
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
            AgentTarget::Agy => "antigravity",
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
            AgentTarget::Agy => ".gemini/config/plugins/tokrim/rules/AGENTS.md",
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

/// HTML comment tag wrapping `tkr` rules for safe in-place updates and removal.
pub const TOKRIM_TAG: &str = "tokrim";

/// HTML comment tag wrapping optional `Code Mode` rules for safe in-place updates and removal.
pub const CODEMODE_TAG: &str = "tokrim-codemode";

/// Antigravity native plugin directory under `$HOME`.
const AGY_PLUGIN_REL_DIR: &str = ".gemini/config/plugins/tokrim";

/// Legacy shared `GEMINI.md` path (cleaned up on Antigravity migration, never overwritten).
const AGY_GEMINI_REL_PATH: &str = ".gemini/GEMINI.md";

/// Legacy Antigravity nested `GEMINI.md` path (cleaned up on migration, never overwritten).
const AGY_LEGACY_REL_PATH: &str = ".gemini/antigravity/GEMINI.md";

/// Result of applying `tkr` rules or hooks to a config file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitOutcome {
    Created(PathBuf),
    Appended(PathBuf),
    Updated(PathBuf),
    Removed(PathBuf),
    AlreadyPresent(PathBuf),
    WouldModify(PathBuf),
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
            .filter(|t| home.join(t.detect_dir()).exists())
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
            "Also install PreToolUse hook for automatic tkr rewriting (Antigravity/Claude)? [y/N]: ",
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
    fs::read_to_string(home.join(target.rel_path()))
        .map(|c| find_tagged_block(&c, TOKRIM_TAG).is_some())
        .unwrap_or(false)
}

/// Idempotently creates, appends, or upgrades `tkr` rules for `target` under `home`.
///
/// For Antigravity (`AgentTarget::Agy`), writes plain Markdown to the native plugin location
/// `~/.gemini/config/plugins/tokrim/rules/AGENTS.md` (alongside `plugin.json`) and cleans up
/// any legacy HTML-tagged `tokrim` blocks from `~/.gemini/GEMINI.md` and
/// `~/.gemini/antigravity/GEMINI.md`.
pub fn apply_to_target(home: &Path, target: AgentTarget, dry_run: bool) -> io::Result<InitOutcome> {
    if target == AgentTarget::Agy {
        return apply_agy_plugin_rules(home, false, dry_run);
    }
    let path = home.join(target.rel_path());
    apply_to_file(&path, target == AgentTarget::Cursor, dry_run)
}

/// Idempotently creates, appends, or upgrades `Code Mode` rules for `target` under `home`.
pub fn apply_code_mode_to_target(
    home: &Path,
    target: AgentTarget,
    dry_run: bool,
) -> io::Result<InitOutcome> {
    if target == AgentTarget::Agy {
        return apply_agy_plugin_rules(home, true, dry_run);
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

/// Writes Antigravity's native plugin `rules/AGENTS.md` (plain Markdown, no HTML tags needed)
/// and ensures `plugin.json` exists with the current version and tool description.
/// Cleans up legacy tagged `tokrim` blocks from `~/.gemini/GEMINI.md` and
/// `~/.gemini/antigravity/GEMINI.md` when not in `dry_run`.
fn apply_agy_plugin_rules(
    home: &Path,
    add_code_mode: bool,
    dry_run: bool,
) -> io::Result<InitOutcome> {
    let plugin_dir = home.join(AGY_PLUGIN_REL_DIR);
    let rules_path = plugin_dir.join("rules").join("AGENTS.md");
    let existing = fs::read_to_string(&rules_path).unwrap_or_default();

    let keep_code_mode = add_code_mode || existing.contains(CODE_MODE_HEADER.trim());
    let mut desired = format!("{HEADER}{RULE_BLOCK}");
    if keep_code_mode {
        desired.push_str(CODE_MODE_HEADER);
        desired.push_str(CODE_MODE_BLOCK);
    }

    let legacy_has_tags = [AGY_GEMINI_REL_PATH, AGY_LEGACY_REL_PATH]
        .iter()
        .any(|rel| {
            let p = home.join(rel);
            fs::read_to_string(&p)
                .map(|c| {
                    find_tagged_block(&c, TOKRIM_TAG).is_some()
                        || (add_code_mode && find_tagged_block(&c, CODEMODE_TAG).is_some())
                })
                .unwrap_or(false)
        });

    let rules_up_to_date = rules_path.exists() && existing == desired;
    let manifest_up_to_date = fs::read_to_string(plugin_dir.join("plugin.json"))
        .map(|c| {
            c.contains(&format!("\"version\": \"{}\"", env!("CARGO_PKG_VERSION")))
                && c.contains("cargo")
        })
        .unwrap_or(false);

    if rules_up_to_date && manifest_up_to_date && !legacy_has_tags {
        return Ok(InitOutcome::AlreadyPresent(rules_path));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(rules_path));
    }

    let outcome = if !rules_path.exists() {
        InitOutcome::Created(rules_path.clone())
    } else if rules_up_to_date {
        InitOutcome::AlreadyPresent(rules_path.clone())
    } else {
        InitOutcome::Updated(rules_path.clone())
    };

    hooks::write_agy_plugin_manifest(&plugin_dir)?;
    if let Some(parent) = rules_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&rules_path, desired)?;

    // Migrate away from legacy HTML-tagged blocks in shared GEMINI.md files.
    for rel in [AGY_GEMINI_REL_PATH, AGY_LEGACY_REL_PATH] {
        let legacy = home.join(rel);
        if legacy.exists() {
            let _ = remove_tagged_rules_from_file(&legacy, false);
        }
    }

    Ok(outcome)
}

/// Idempotently creates, appends, or upgrades tagged `tkr` rules in any Markdown file (e.g. `./AGENTS.md`).
/// Never overwrites unrelated content or untagged legacy user edits.
pub fn apply_to_file(path: &Path, is_cursor_mdc: bool, dry_run: bool) -> io::Result<InitOutcome> {
    apply_tagged_section_to_file(
        path,
        TOKRIM_TAG,
        HEADER,
        RULE_BLOCK,
        "tkr gh",
        is_cursor_mdc,
        dry_run,
    )
}

/// Wraps a Markdown header + rule block in versioned HTML comment delimiters.
pub fn wrap_tagged_block(tag: &str, header: &str, block: &str) -> String {
    let body = header.trim_start_matches('\n');
    format!(
        "<!-- {tag}:start version={ver} -->\n{body}{block}<!-- {tag}:end -->\n",
        ver = env!("CARGO_PKG_VERSION")
    )
}

/// Finds `<!-- <tag>:start ... -->` through `<!-- <tag>:end -->` in `content`.
/// Returns `(start_byte, end_byte_exclusive, optional_version)`.
pub fn find_tagged_block(content: &str, tag: &str) -> Option<(usize, usize, Option<String>)> {
    let start_prefix = format!("<!-- {tag}:start");
    let end_marker = format!("<!-- {tag}:end -->");

    let start_idx = content.find(&start_prefix)?;
    let after_prefix = &content[start_idx + start_prefix.len()..];
    let open_end_rel = after_prefix.find("-->")?;
    let header_attrs = after_prefix[..open_end_rel].trim();
    let version = header_attrs
        .split_whitespace()
        .find_map(|tok| tok.strip_prefix("version="))
        .map(str::to_string);

    let search_from = start_idx + start_prefix.len() + open_end_rel + 3;
    let end_rel = content[search_from..].find(&end_marker)?;
    let mut end_idx = search_from + end_rel + end_marker.len();
    if content[end_idx..].starts_with('\r') {
        end_idx += 1;
    }
    if content[end_idx..].starts_with('\n') {
        end_idx += 1;
    }
    Some((start_idx, end_idx, version))
}

/// Removes a tagged HTML block from `content`, returning `None` if the tag is absent.
pub fn remove_tagged_block(content: &str, tag: &str) -> Option<String> {
    let (start, end, _) = find_tagged_block(content, tag)?;
    let before = content[..start].trim_end_matches(['\r', '\n']);
    let after = content[end..].trim_start_matches(['\r', '\n']);
    let out = match (before.is_empty(), after.is_empty()) {
        (true, true) => String::new(),
        (true, false) => after.to_string(),
        (false, true) => format!("{before}\n"),
        (false, false) => format!("{before}\n\n{after}"),
    };
    Some(out)
}

fn remove_tagged_rules_from_file(path: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    if !path.exists() {
        return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
    }
    let content = fs::read_to_string(path)?;
    let mut updated = content.clone();
    let mut changed = false;
    for tag in [TOKRIM_TAG, CODEMODE_TAG] {
        if let Some(next) = remove_tagged_block(&updated, tag) {
            updated = next;
            changed = true;
        }
    }
    if !changed {
        return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(path.to_path_buf()));
    }
    fs::write(path, updated)?;
    Ok(InitOutcome::Removed(path.to_path_buf()))
}

/// Applies a version-tagged Markdown section to `path`, updating in place if the tag exists
/// with outdated content/version and leaving legacy untagged sections untouched.
pub fn apply_tagged_section_to_file(
    path: &Path,
    tag: &str,
    header: &str,
    block: &str,
    legacy_marker: &str,
    is_cursor_mdc: bool,
    dry_run: bool,
) -> io::Result<InitOutcome> {
    let wrapped = wrap_tagged_block(tag, header, block);

    if path.exists() {
        let content = fs::read_to_string(path)?;
        if let Some((start, end, _)) = find_tagged_block(&content, tag) {
            if &content[start..end] == wrapped.as_str() {
                return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
            }
            if dry_run {
                return Ok(InitOutcome::WouldModify(path.to_path_buf()));
            }
            let mut next = String::with_capacity(content.len() + wrapped.len());
            next.push_str(&content[..start]);
            next.push_str(&wrapped);
            next.push_str(&content[end..]);
            fs::write(path, next)?;
            return Ok(InitOutcome::Updated(path.to_path_buf()));
        }
        if content.contains(legacy_marker) {
            return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
        }
        if dry_run {
            return Ok(InitOutcome::WouldModify(path.to_path_buf()));
        }
        let mut file = OpenOptions::new().append(true).open(path)?;
        if !content.is_empty() && !content.ends_with('\n') {
            file.write_all(b"\n")?;
        }
        if !content.is_empty() && !content.ends_with("\n\n") {
            file.write_all(b"\n")?;
        }
        file.write_all(wrapped.as_bytes())?;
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
            b"---\ndescription: Use tkr to compact gh, glab, kubectl, docker, git, pytest, cargo, and curl output\nalwaysApply: true\n---\n\n",
        )?;
    }
    file.write_all(wrapped.as_bytes())?;
    Ok(InitOutcome::Created(path.to_path_buf()))
}

/// Shared idempotent Markdown section appender used by both `tkr` rules and `--code-mode`.
pub fn apply_section_to_file(
    path: &Path,
    header: &str,
    block: &str,
    marker: &str,
    is_cursor_mdc: bool,
    dry_run: bool,
) -> io::Result<InitOutcome> {
    let tag = if marker == "Code Mode" {
        CODEMODE_TAG
    } else {
        TOKRIM_TAG
    };
    apply_tagged_section_to_file(path, tag, header, block, marker, is_cursor_mdc, dry_run)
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

/// Runs `tkr doctor` to verify upstream binaries (`gh`, `curl`, `wget`) and active agent setups.
pub fn run_doctor() -> i32 {
    println!("tkr {} doctor\n", env!("CARGO_PKG_VERSION"));
    println!("Upstream binaries in PATH:");
    for tool in [
        "gh", "glab", "kubectl", "docker", "git", "pytest", "cargo", "vitest", "jest", "bun",
        "node", "tsc", "eslint", "biome", "prettier", "npm", "npx", "pnpm", "yarn", "vite",
        "esbuild", "next", "curl", "wget",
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
           --agy        Antigravity (~/.gemini/config/plugins/tokrim/rules/AGENTS.md)\n  \
           --claude     Claude Code (~/.claude/CLAUDE.md)\n  \
           --codex      OpenAI Codex CLI (~/.codex/AGENTS.md)\n  \
           --opencode   OpenCode (~/.config/opencode/AGENTS.md)\n  \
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
