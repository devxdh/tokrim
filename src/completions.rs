//! Shell completion scripts and user-level installer (`tkr completions`).
//!
//! Tool names are derived from [`crate::router::PRIMARY_BINARIES`] so completions
//! stay permanently in sync with the router allowlist.

use std::fs;
use std::path::{Path, PathBuf};

use crate::init;
use crate::router::PRIMARY_BINARIES;

const BUILTINS: &[&str] = &[
    "audit",
    "discover",
    "outline",
    "map",
    "trust",
    "pipe",
    "recall",
    "init",
    "mcp",
    "doctor",
    "stats",
    "hook",
    "rewrite",
    "update",
    "completions",
];

const AUDIT_FLAGS: &str = "--checks --with-tests --online --sample --share --out --file --rate --timeout --json --no-color --help";
const DISCOVER_FLAGS: &str = "--replay --since --limit --json --help";
const OUTLINE_FLAGS: &str = "--max-lines --help";
const MAP_FLAGS: &str = "--max-bytes --help";
const TRUST_FLAGS: &str = "--revoke --list --help";
const INIT_FLAGS: &str = "--all --agy --antigravity --claude --codex --opencode --cursor --windsurf --pi --project --hook --code-mode --remove --exclude-rtk --upgrade-existing --yes --dry-run --help";
const STATS_FLAGS: &str = "--tool --since --rate --share --markdown --card --svg --png --out --json --no-color --reset --help";
const DOCTOR_FLAGS: &str = "--fix --dry-run --json --quiet -q --help";
const UPDATE_FLAGS: &str = "--dry-run --check --no-init --help";
const MCP_FLAGS: &str = "init --agent --dry-run --remove --print --help";
const PIPE_FLAGS: &str = "--json --html --md --markdown --log --diff --list --help";
const RECALL_FLAGS: &str = "--help";
const COMPLETIONS_ARGS: &str = "bash zsh fish powershell --install --remove --dry-run --help";

fn all_subcommands() -> Vec<&'static str> {
    let mut out = Vec::with_capacity(PRIMARY_BINARIES.len() + BUILTINS.len());
    out.extend_from_slice(PRIMARY_BINARIES);
    out.extend_from_slice(BUILTINS);
    out
}

/// Generates a shell completion script for `bash`, `zsh`, `fish`, or `powershell`.
pub fn generate(shell: &str) -> Option<String> {
    let cmds = all_subcommands();
    match shell.to_ascii_lowercase().as_str() {
        "bash" => {
            let mut words = cmds.join(" ");
            words.push_str(" --help --version");
            Some(format!(
                r#"_tkr_completions() {{
    local cur="${{COMP_WORDS[COMP_CWORD]}}"
    if [[ ${{COMP_CWORD}} -eq 1 ]]; then
        COMPREPLY=( $(compgen -W "{words}" -- "${{cur}}") )
    else
        case "${{COMP_WORDS[1]}}" in
            audit)       COMPREPLY=( $(compgen -W "{AUDIT_FLAGS}" -- "${{cur}}") ) ;;
            discover)    COMPREPLY=( $(compgen -W "{DISCOVER_FLAGS}" -- "${{cur}}") ) ;;
            outline)     COMPREPLY=( $(compgen -W "{OUTLINE_FLAGS}" -- "${{cur}}") ) ;;
            map)         COMPREPLY=( $(compgen -W "{MAP_FLAGS}" -- "${{cur}}") ) ;;
            trust)       COMPREPLY=( $(compgen -W "{TRUST_FLAGS}" -- "${{cur}}") ) ;;
            pipe)        COMPREPLY=( $(compgen -W "{PIPE_FLAGS}" -- "${{cur}}") ) ;;
            init)        COMPREPLY=( $(compgen -W "{INIT_FLAGS}" -- "${{cur}}") ) ;;
            stats)       COMPREPLY=( $(compgen -W "{STATS_FLAGS}" -- "${{cur}}") ) ;;
            doctor)      COMPREPLY=( $(compgen -W "{DOCTOR_FLAGS}" -- "${{cur}}") ) ;;
            update)      COMPREPLY=( $(compgen -W "{UPDATE_FLAGS}" -- "${{cur}}") ) ;;
            mcp)         COMPREPLY=( $(compgen -W "{MCP_FLAGS}" -- "${{cur}}") ) ;;
            recall)      COMPREPLY=( $(compgen -W "{RECALL_FLAGS}" -- "${{cur}}") ) ;;
            completions) COMPREPLY=( $(compgen -W "{COMPLETIONS_ARGS}" -- "${{cur}}") ) ;;
        esac
    fi
}}
complete -F _tkr_completions tkr
"#
            ))
        }
        "zsh" => {
            let mut lines = String::new();
            for c in PRIMARY_BINARIES {
                lines.push_str(&format!("    '{c}:Wrap {c} output'\n"));
            }
            lines.push_str(
                "    'audit:Test tkr on your local repo'\n\
                 'discover:Scan and replay agent transcripts for missed savings'\n\
                 'outline:Extract structural symbol signatures from a source file'\n\
                 'map:Print a compact repo symbol map'\n\
                 'trust:Trust or revoke repo-local .tokrim/filters.toml'\n\
                 'pipe:Auto-compact stdin from scripts'\n\
                 'recall:Search or slice spilled .raw recovery files'\n\
                 'init:Configure AI agent rules and hooks'\n\
                 'mcp:Run MCP server or configure hook-less clients'\n\
                 'doctor:Check upstream binaries, hooks, and agent setup'\n\
                 'stats:Show cumulative bytes and tokens saved'\n\
                 'hook:PreToolUse command rewrite hook'\n\
                 'rewrite:Print rewritten tkr command'\n\
                 'update:Update tkr to the latest release'\n\
                 'completions:Generate or install shell completions'\n",
            );
            Some(format!(
                "#compdef tkr\n_tkr() {{\n  local -a subcommands\n  subcommands=(\n{lines}  )\n  if (( CURRENT == 2 )); then\n    _describe 'command' subcommands\n    return\n  fi\n  case $words[2] in\n    audit) _arguments '*:option:({AUDIT_FLAGS})' ;;\n    pipe) _arguments '*:option:({PIPE_FLAGS})' ;;\n    init) _arguments '*:option:({INIT_FLAGS})' ;;\n    stats) _arguments '*:option:({STATS_FLAGS})' ;;\n    doctor) _arguments '*:option:({DOCTOR_FLAGS})' ;;\n    update) _arguments '*:option:({UPDATE_FLAGS})' ;;\n    mcp) _arguments '*:option:({MCP_FLAGS})' ;;\n    completions) _arguments '*:option:({COMPLETIONS_ARGS})' ;;\n  esac\n}}\ncompdef _tkr tkr\n"
            ))
        }
        "fish" => {
            let words = cmds.join(" ");
            let fish_flags = |sub: &str, flags: &str| -> String {
                let mut line = format!("complete -c tkr -n '__fish_seen_subcommand_from {sub}'");
                for f in flags.split_whitespace() {
                    if let Some(long) = f.strip_prefix("--") {
                        line.push_str(&format!(" -l {long}"));
                    } else if let Some(short) = f.strip_prefix('-') {
                        line.push_str(&format!(" -s {short}"));
                    } else {
                        line.push_str(&format!(" -a '{f}'"));
                    }
                }
                line.push('\n');
                line
            };
            let mut out = format!(
                "complete -c tkr -f\ncomplete -c tkr -n '__fish_use_subcommand' -a '{words}'\n"
            );
            out.push_str(&fish_flags("audit", AUDIT_FLAGS));
            out.push_str(&fish_flags("discover", DISCOVER_FLAGS));
            out.push_str(&fish_flags("outline", OUTLINE_FLAGS));
            out.push_str(&fish_flags("map", MAP_FLAGS));
            out.push_str(&fish_flags("trust", TRUST_FLAGS));
            out.push_str(&fish_flags("pipe", PIPE_FLAGS));
            out.push_str(&fish_flags("init", INIT_FLAGS));
            out.push_str(&fish_flags("stats", STATS_FLAGS));
            out.push_str(&fish_flags("doctor", DOCTOR_FLAGS));
            out.push_str(&fish_flags("update", UPDATE_FLAGS));
            out.push_str(&fish_flags("mcp", MCP_FLAGS));
            out.push_str(&fish_flags("completions", COMPLETIONS_ARGS));
            Some(out)
        }
        "powershell" | "pwsh" => {
            let mut quoted: Vec<String> = cmds.iter().map(|c| format!("'{c}'")).collect();
            quoted.push("'--help'".to_string());
            quoted.push("'--version'".to_string());
            Some(format!(
                "Register-ArgumentCompleter -Native -CommandName tkr -ScriptBlock {{\n\
                     param($wordToComplete, $commandAst, $cursorPosition)\n\
                     @({}) |\n\
                         Where-Object {{ $_ -like \"$wordToComplete*\" }} |\n\
                         ForEach-Object {{ [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_) }}\n\
                 }}\n",
                quoted.join(", ")
            ))
        }
        _ => None,
    }
}

/// Detects the current user's shell name from `$SHELL` (or `pwsh` on Windows).
pub fn detect_shell() -> Option<&'static str> {
    if let Ok(sh) = std::env::var("SHELL") {
        let base = sh.rsplit('/').next().unwrap_or(&sh).to_ascii_lowercase();
        return match base.as_str() {
            "bash" => Some("bash"),
            "zsh" => Some("zsh"),
            "fish" => Some("fish"),
            "pwsh" | "powershell" => Some("powershell"),
            _ => None,
        };
    }
    #[cfg(windows)]
    {
        return Some("powershell");
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Resolves the standard user-level completion file path for `shell`.
pub fn completion_path(shell: &str, home: &Path) -> Option<PathBuf> {
    match shell.to_ascii_lowercase().as_str() {
        "bash" => {
            let base = std::env::var_os("XDG_DATA_HOME")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".local").join("share"));
            Some(base.join("bash-completion").join("completions").join("tkr"))
        }
        "zsh" => Some(home.join(".zfunc").join("_tkr")),
        "fish" => {
            let base = std::env::var_os("XDG_CONFIG_HOME")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".config"));
            Some(base.join("fish").join("completions").join("tkr.fish"))
        }
        "powershell" | "pwsh" => {
            if let Some(prof) = std::env::var_os("PROFILE").filter(|v| !v.is_empty()) {
                return Some(PathBuf::from(prof));
            }
            if cfg!(windows) {
                Some(
                    home.join("Documents")
                        .join("PowerShell")
                        .join("Microsoft.PowerShell_profile.ps1"),
                )
            } else {
                Some(
                    home.join(".config")
                        .join("powershell")
                        .join("Microsoft.PowerShell_profile.ps1"),
                )
            }
        }
        _ => None,
    }
}

/// Returns true if a completion file (or tagged PowerShell block) is already installed.
pub fn is_installed_for_shell(shell: &str) -> bool {
    let Some(home) = init::home_dir() else {
        return false;
    };
    let Some(path) = completion_path(shell, &home) else {
        return false;
    };
    if matches!(shell.to_ascii_lowercase().as_str(), "powershell" | "pwsh") {
        return fs::read_to_string(&path)
            .map(|text| text.contains(ZSH_BLOCK_START))
            .unwrap_or(false);
    }
    path.exists()
}

const ZSH_BLOCK_START: &str = "# >>> tokrim completions >>>";
const ZSH_BLOCK_END: &str = "# <<< tokrim completions <<<";
const ZSH_RC_SNIPPET: &str = "# >>> tokrim completions >>>\nfpath=(~/.zfunc $fpath)\nautoload -Uz compinit && compinit -C\n# <<< tokrim completions <<<\n";

/// Adds a small tagged block to `~/.zshrc` so zsh finds `~/.zfunc/_tkr` automatically.
/// Skips if `~/.zshrc` already includes `.zfunc` or the tokrim block.
fn ensure_zshrc_snippet(home: &Path, dry_run: bool) -> Result<bool, String> {
    let rc_path = home.join(".zshrc");
    let existing = fs::read_to_string(&rc_path).unwrap_or_default();
    if existing.contains(ZSH_BLOCK_START) || existing.contains(".zfunc") {
        return Ok(false);
    }
    if dry_run {
        return Ok(true);
    }
    let mut updated = existing;
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    if !updated.is_empty() {
        updated.push('\n');
    }
    updated.push_str(ZSH_RC_SNIPPET);
    init::rules::write_file_atomic(&rc_path, updated.as_bytes())
        .map_err(|e| format!("failed to update {}: {e}", rc_path.display()))?;
    Ok(true)
}

fn remove_tagged_block(path: &Path, dry_run: bool) -> Result<bool, String> {
    let Ok(existing) = fs::read_to_string(path) else {
        return Ok(false);
    };
    let Some(start) = existing.find(ZSH_BLOCK_START) else {
        return Ok(false);
    };
    let Some(end_rel) = existing[start..].find(ZSH_BLOCK_END) else {
        return Ok(false);
    };
    let mut end = start + end_rel + ZSH_BLOCK_END.len();
    if existing[end..].starts_with("\r\n") {
        end += 2;
    } else if existing[end..].starts_with('\n') {
        end += 1;
    }
    if dry_run {
        return Ok(true);
    }
    let mut updated = String::with_capacity(existing.len());
    updated.push_str(existing[..start].trim_end_matches(['\r', '\n']));
    let rest = existing[end..].trim_start_matches(['\r', '\n']);
    if !updated.is_empty() && !rest.is_empty() {
        let sep = if existing.contains("\r\n") {
            "\r\n\r\n"
        } else {
            "\n\n"
        };
        updated.push_str(sep);
    }
    updated.push_str(rest);
    if !updated.is_empty() && !updated.ends_with('\n') {
        if existing.contains("\r\n") {
            updated.push('\r');
        }
        updated.push('\n');
    }
    init::rules::write_file_atomic(path, updated.as_bytes())
        .map_err(|e| format!("failed to update {}: {e}", path.display()))?;
    Ok(true)
}

/// Replaces or appends the tagged tokrim block in `path`.
fn upsert_tagged_block(path: &Path, body: &str, dry_run: bool) -> Result<(), String> {
    let block = format!("{ZSH_BLOCK_START}\n{}\n{ZSH_BLOCK_END}\n", body.trim_end());
    let existing = fs::read_to_string(path).unwrap_or_default();
    let updated = if let Some(start) = existing.find(ZSH_BLOCK_START)
        && let Some(end_rel) = existing[start..].find(ZSH_BLOCK_END)
    {
        let mut end = start + end_rel + ZSH_BLOCK_END.len();
        if existing[end..].starts_with('\n') {
            end += 1;
        }
        format!("{}{}{}", &existing[..start], block, &existing[end..])
    } else {
        let mut out = existing;
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&block);
        out
    };
    if dry_run {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    init::rules::write_file_atomic(path, updated.as_bytes())
        .map_err(|e| format!("failed to write {}: {e}", path.display()))
}

/// Removes the tagged tokrim block from `~/.zshrc` if present.
fn remove_zshrc_snippet(home: &Path, dry_run: bool) -> Result<bool, String> {
    remove_tagged_block(&home.join(".zshrc"), dry_run)
}

/// Outcome of installing shell completions for a shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompletionInstallOutcome {
    Installed(PathBuf),
    AlreadyUpToDate(PathBuf),
}

/// Installs the completion script for `shell` into the user's standard completion directory,
/// distinguishing fresh/updated writes from already-up-to-date files.
pub fn install_for_shell_detailed(
    shell: &str,
    dry_run: bool,
) -> Result<CompletionInstallOutcome, String> {
    let Some(script) = generate(shell) else {
        return Err(format!(
            "unsupported shell '{shell}' (expected bash, zsh, fish, powershell)"
        ));
    };
    let Some(home) = init::home_dir() else {
        return Err("could not determine home directory".to_string());
    };
    let Some(path) = completion_path(shell, &home) else {
        return Err(format!(
            "auto-install is not supported for '{shell}'; run `tkr completions {shell}` to print it"
        ));
    };
    if matches!(shell.to_ascii_lowercase().as_str(), "powershell" | "pwsh") {
        let block = format!("{ZSH_BLOCK_START}\n{script}\n{ZSH_BLOCK_END}\n");
        let existing = fs::read_to_string(&path).unwrap_or_default();
        if existing.contains(&block) {
            return Ok(CompletionInstallOutcome::AlreadyUpToDate(path));
        }
        upsert_tagged_block(&path, &script, dry_run)?;
        return Ok(CompletionInstallOutcome::Installed(path));
    }

    let script_matches = fs::read_to_string(&path)
        .map(|existing| existing == script)
        .unwrap_or(false);
    let zsh_ready = !shell.eq_ignore_ascii_case("zsh")
        || fs::read_to_string(home.join(".zshrc"))
            .map(|c| c.contains(ZSH_BLOCK_START))
            .unwrap_or(false);
    if script_matches && zsh_ready {
        return Ok(CompletionInstallOutcome::AlreadyUpToDate(path));
    }

    if dry_run {
        return Ok(CompletionInstallOutcome::Installed(path));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    init::rules::write_file_atomic(&path, script.as_bytes())
        .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
    if shell.eq_ignore_ascii_case("zsh") {
        let _ = ensure_zshrc_snippet(&home, false)?;
    }
    Ok(CompletionInstallOutcome::Installed(path))
}

/// Installs the completion script for `shell` into the user's standard completion directory.
/// For `zsh`, also enables `~/.zfunc` in `~/.zshrc` automatically with a removable block.
/// For `powershell`, adds a removable tagged block to `$PROFILE`.
/// Never requires sudo and never modifies AI agent config files.
pub fn install_for_shell(shell: &str, dry_run: bool) -> Result<PathBuf, String> {
    match install_for_shell_detailed(shell, dry_run)? {
        CompletionInstallOutcome::Installed(p) | CompletionInstallOutcome::AlreadyUpToDate(p) => {
            Ok(p)
        }
    }
}

fn powershell_profile_candidates(home: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(p) = completion_path("powershell", home) {
        paths.push(p);
    }
    if cfg!(windows) {
        for dir in ["PowerShell", "WindowsPowerShell"] {
            let candidate = home
                .join("Documents")
                .join(dir)
                .join("Microsoft.PowerShell_profile.ps1");
            if !paths.contains(&candidate) {
                paths.push(candidate);
            }
        }
    } else {
        let candidate = home
            .join(".config")
            .join("powershell")
            .join("Microsoft.PowerShell_profile.ps1");
        if !paths.contains(&candidate) {
            paths.push(candidate);
        }
    }
    paths
}

/// Removes the user-level completion file (or tagged profile block) for `shell` if present.
pub fn remove_for_shell(shell: &str, dry_run: bool) -> Result<Option<PathBuf>, String> {
    let Some(home) = init::home_dir() else {
        return Err("could not determine home directory".to_string());
    };
    let Some(path) = completion_path(shell, &home) else {
        return Ok(None);
    };
    if matches!(shell.to_ascii_lowercase().as_str(), "powershell" | "pwsh") {
        let mut first_removed: Option<PathBuf> = None;
        for candidate in powershell_profile_candidates(&home) {
            if remove_tagged_block(&candidate, dry_run)? && first_removed.is_none() {
                first_removed = Some(candidate);
            }
        }
        return Ok(first_removed);
    }
    let mut removed = false;
    if path.exists() {
        if !dry_run {
            fs::remove_file(&path)
                .map_err(|e| format!("failed to remove {}: {e}", path.display()))?;
        }
        removed = true;
    }
    if shell.eq_ignore_ascii_case("zsh") && remove_zshrc_snippet(&home, dry_run)? {
        removed = true;
    }
    if removed { Ok(Some(path)) } else { Ok(None) }
}

/// Runs `tkr completions [bash|zsh|fish|powershell] [--install|--remove] [--dry-run]`.
pub fn run_completions(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Usage:\n  \
               tkr completions <bash|zsh|fish|powershell>   Print completion script to stdout\n  \
               tkr completions --install [shell]            Install completions for your shell (no sudo)\n  \
               tkr completions --remove [shell]             Remove installed completions\n\n\
             Options:\n  \
               --install   Write completion file to standard user directory\n  \
               --remove    Remove installed completion file\n  \
               --dry-run   Preview the file path without changing anything\n  \
               -h, --help  Print help"
        );
        return 0;
    }

    let mut install = false;
    let mut remove = false;
    let mut dry_run = false;
    let mut explicit_shell: Option<&str> = None;

    for arg in args {
        match arg.as_str() {
            "--install" => install = true,
            "--remove" => remove = true,
            "--dry-run" => dry_run = true,
            other if other.starts_with('-') => {
                let flags = ["--install", "--remove", "--dry-run", "--help"];
                if let Some(sug) = crate::ui::did_you_mean(other, &flags) {
                    eprintln!("tkr completions: unknown option '{other}'. Did you mean '{sug}'?");
                } else {
                    eprintln!("tkr completions: unknown option '{other}'");
                }
                return 2;
            }
            shell if explicit_shell.is_none() => explicit_shell = Some(shell),
            extra => {
                eprintln!("tkr completions: unexpected argument '{extra}'");
                return 2;
            }
        }
    }

    if install && remove {
        eprintln!("tkr completions: cannot combine --install and --remove");
        return 2;
    }

    let detected = detect_shell();
    if install {
        let Some(shell) = explicit_shell.or(detected) else {
            eprintln!(
                "tkr completions: could not detect shell. Pass one explicitly: tkr completions --install <bash|zsh|fish>"
            );
            return 2;
        };
        match install_for_shell_detailed(shell, dry_run) {
            Ok(CompletionInstallOutcome::AlreadyUpToDate(path)) => {
                println!(
                    "[ok]      {shell} completions already up to date ({})",
                    path.display()
                );
                return 0;
            }
            Ok(CompletionInstallOutcome::Installed(path)) => {
                if dry_run {
                    println!(
                        "[dry-run] would install {shell} Tab completions to {}",
                        path.display()
                    );
                } else {
                    println!(
                        "Done. Tab completions set up for {shell} ({}).",
                        path.display()
                    );
                    println!(
                        "Open a new terminal tab (or run `exec {shell}`) to start using them."
                    );
                }
                return 0;
            }
            Err(msg) => {
                eprintln!("tkr completions: {msg}");
                return 1;
            }
        }
    }

    if remove {
        let Some(shell) = explicit_shell.or(detected) else {
            eprintln!(
                "tkr completions: could not detect shell. Pass one explicitly: tkr completions --remove <bash|zsh|fish>"
            );
            return 2;
        };
        match remove_for_shell(shell, dry_run) {
            Ok(Some(path)) => {
                if dry_run {
                    println!("[dry-run] would remove {}", path.display());
                } else {
                    println!("Removed {shell} completions ({})", path.display());
                }
                return 0;
            }
            Ok(None) => {
                println!("No {shell} completions file found to remove.");
                return 0;
            }
            Err(msg) => {
                eprintln!("tkr completions: {msg}");
                return 1;
            }
        }
    }

    let Some(shell) = explicit_shell else {
        eprintln!(
            "Usage: tkr completions <bash|zsh|fish|powershell> (or `tkr completions --install`)"
        );
        return 2;
    };
    match generate(shell) {
        Some(script) => {
            print!("{}", script);
            0
        }
        None => {
            eprintln!(
                "tkr completions: unsupported shell '{}' (expected bash, zsh, fish, powershell)",
                shell
            );
            2
        }
    }
}
