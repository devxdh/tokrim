//! Shell completion scripts and user-level installer (`tkr completions`).
//!
//! Tool names are derived from [`crate::router::PRIMARY_BINARIES`] so completions
//! stay permanently in sync with the router allowlist.

use std::fs;
use std::path::{Path, PathBuf};

use crate::init;
use crate::router::PRIMARY_BINARIES;
use crate::sessions;
use crate::spill;
use crate::stats;
use crate::transformer::redact;

const BUILTINS: &[(&str, &str)] = &[
    ("session", "List, resume, or hand off local agent sessions"),
    ("sessions", "Alias for session"),
    (
        "handoff",
        "Build/copy a redacted git-anchored handoff brief",
    ),
    (
        "undo",
        "Restore files from shadow snapshots before agent commands",
    ),
    (
        "learn",
        "Mine recurring agent mistakes into AGENTS.md rules",
    ),
    (
        "autopsy",
        "Inspect a session waterfall (--worst, --html, --svg)",
    ),
    (
        "xray",
        "Show token, truncation, retry, and secret waste signals",
    ),
    (
        "review",
        "Check diffs before committing (secrets, deps, tests, API)",
    ),
    ("audit", "Test tkr on your local repo"),
    (
        "discover",
        "Scan and replay agent transcripts for missed savings",
    ),
    ("outline", "Extract symbol declarations with line numbers"),
    ("map", "Print a compact repo symbol map"),
    ("pack", "Pack code into a budgeted, secret-redacted bundle"),
    ("redact", "Scrub secrets/API keys from stdin or files"),
    ("filter", "Inspect and test TOML filters"),
    ("trust", "Trust or revoke repo-local .tokrim/filters.toml"),
    ("pipe", "Auto-compact stdin from scripts"),
    ("recall", "Search or slice spilled .raw recovery files"),
    ("init", "Configure AI agent rules and hooks"),
    ("mcp", "Run MCP server or configure hook-less clients"),
    ("doctor", "Check upstream binaries, hooks, and agent setup"),
    ("stats", "Show cumulative bytes and tokens saved"),
    ("hook", "PreToolUse command rewrite hook"),
    ("rewrite", "Print rewritten tkr command"),
    ("update", "Update tkr to the latest release"),
    ("upgrade", "Alias for update"),
    ("completions", "Generate or install shell completions"),
];

const SESSION_LIST_FLAGS: &str =
    "--agent -a --here --no-tmp --search -s -n --limit --all --json --no-color --help";
const SESSION_RESUME_FLAGS: &str = "--exec -x --help";
const HANDOFF_FLAGS: &str =
    "--agent -a --to -t --budget -b --copy -c --write -o --launch --last --json --help";
const XRAY_FLAGS: &str = "--days -d --agent -a --svg --out -o --json --no-color --help";
const UNDO_FLAGS: &str = "--list -l --diff --path --dry-run --session --all --prune --days -d --status --check --json --no-color --help";
const LEARN_FLAGS: &str = "--days -d --agent -a --repo --all --min-count --limit -n --apply --dry-run --all-rules --copy -c --prompt -p --target --svg --out -o --json --no-color --help";
const AUTOPSY_FLAGS: &str = "--worst -w --days -d --agent -a --html --open --copy -c --svg --out -o --json --no-color --help";
const REVIEW_FLAGS: &str = "--staged --cached --last --branch --base --strict --fail-on --max-findings --json --no-color --help";
const AUDIT_FLAGS: &str = "--checks --with-tests --online --sample --share --out --file --rate --timeout --json --no-color --help";
const DISCOVER_FLAGS: &str = "--days --replay --json --no-color --help";
const OUTLINE_FLAGS: &str = "--max-symbols --json --help";
const MAP_FLAGS: &str = "--depth --max-files --max-bytes --json --help";
const PACK_FLAGS: &str =
    "--budget -b --full --ext --exclude --no-redact --copy -c --write -o --json --help";
const REDACT_FLAGS: &str = "--check --stats --json --help";
const FILTER_FLAGS: &str = "list test --help";
const TRUST_FLAGS: &str = "--revoke --list --help";
const INIT_FLAGS: &str = "--all --agy --antigravity --claude --codex --gemini-cli --gemini --copilot --openclaw --cline --opencode --cursor --windsurf --pi --project --local --hook --code-mode --remove --exclude-rtk --upgrade-existing --yes -y --dry-run --help";
const STATS_FLAGS: &str = "--tool --since --rate --share --markdown --card --svg --png --out --json --no-color --reset --help";
const DOCTOR_FLAGS: &str = "--fix --dry-run --json --quiet -q --no-color --help";
const UPDATE_FLAGS: &str = "--dry-run --check --no-init --help";
const MCP_FLAGS: &str = "init --agent --dry-run --remove --print --help";
const PIPE_FLAGS: &str = "--json --html --md --markdown --log --logs --diff --list --help";
const RECALL_FLAGS: &str = "list --list -e --errors -C --context -L --lines -n --tail --around --json-path --max-bytes --help";
const COMPLETIONS_ARGS: &str = "bash zsh fish powershell pwsh --install --remove --dry-run --help";

const GIT_SUBCOMMANDS: &[&str] = &[
    "status",
    "diff",
    "show",
    "log",
    "branch",
    "switch",
    "checkout",
    "merge",
    "rebase",
    "stash",
    "add",
    "commit",
    "push",
    "pull",
    "fetch",
    "restore",
    "reset",
    "cherry-pick",
    "tag",
    "worktree",
];

fn is_builtin(word: &str) -> bool {
    BUILTINS.iter().any(|(name, _)| *name == word)
}

fn is_wrapped_tool(word: &str) -> bool {
    PRIMARY_BINARIES.contains(&word)
}

fn emit_filtered(candidates: Vec<(String, String)>, cur: &str) {
    let cur_low = cur.to_ascii_lowercase();
    let mut exact = Vec::new();
    let mut ci = Vec::new();
    for (val, desc) in candidates {
        if val.starts_with(cur) {
            exact.push((val, desc));
        } else if !cur.is_empty() && val.to_ascii_lowercase().starts_with(&cur_low) {
            ci.push((val, desc));
        }
    }
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    for (val, desc) in exact.into_iter().chain(ci) {
        let res = if desc.is_empty() {
            writeln!(out, "{val}")
        } else {
            writeln!(out, "{val}\t{desc}")
        };
        if res.is_err() {
            break;
        }
    }
}

fn complete_flag_list(flags: &str, cur: &str) {
    let items = flags
        .split_whitespace()
        .map(|f| (f.to_string(), String::new()))
        .collect();
    emit_filtered(items, cur);
}

fn complete_session_ids(cur: &str) {
    let Some(home) = init::home_dir() else {
        return;
    };
    let mut all = sessions::discover_all_sessions(&home, None);
    // Prioritize real project directories over `/tmp` scratch runs when completing.
    let tmp_dir = std::env::temp_dir()
        .to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase();
    all.sort_by_key(|s| {
        let low = s.directory.replace('\\', "/").to_ascii_lowercase();
        let is_tmp = low.starts_with("/tmp/")
            || low == "/tmp"
            || low.starts_with("/var/tmp/")
            || (!tmp_dir.is_empty() && (low == tmp_dir || low.starts_with(&format!("{tmp_dir}/"))));
        (is_tmp, std::cmp::Reverse(s.updated_unix_s))
    });
    all.truncate(30);
    let ids = sessions::unique_short_ids(&all);
    let now_s = sessions::now_unix_s();
    let items: Vec<(String, String)> = all
        .iter()
        .zip(ids.iter())
        .map(|(s, sid)| {
            let when = sessions::format_human_time(s.updated_unix_s, now_s);
            let title = redact::redact_secrets(&s.title);
            let short_title = title
                .chars()
                .take(48)
                .collect::<String>()
                .replace(['\t', '\n', '\r'], " ");
            let desc = if short_title.is_empty() {
                format!("{} · {}", s.agent, when)
            } else {
                format!("{} · {} · {}", s.agent, when, short_title)
            };
            (sid.clone(), desc)
        })
        .collect();
    emit_filtered(items, cur);
}

fn complete_git_args(sub: &str, cur: &str) {
    if cur.starts_with('-') {
        return;
    }
    if sub.is_empty() {
        let items = GIT_SUBCOMMANDS
            .iter()
            .map(|c| ((*c).to_string(), "git subcommand".to_string()))
            .collect();
        emit_filtered(items, cur);
        return;
    }
    let mut items: Vec<(String, String)> = Vec::new();
    if let Ok(out) = std::process::Command::new("git")
        .args([
            "--no-optional-locks",
            "for-each-ref",
            "--format=%(refname:short)\t%(refname:lstrip=1)",
            "refs/heads",
            "refs/tags",
            "refs/remotes",
        ])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        && out.status.success()
    {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            if let Some((name, kind)) = line.split_once('\t') {
                let label = if kind.starts_with("heads/") {
                    "branch"
                } else if kind.starts_with("tags/") {
                    "tag"
                } else {
                    "remote"
                };
                items.push((name.to_string(), label.to_string()));
            }
        }
    }
    emit_filtered(items, cur);
}

fn complete_recall_files(cur: &str) {
    let dir = spill::resolve_spill_dir();
    let mut items: Vec<(String, String)> = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        let mut files: Vec<_> = entries
            .flatten()
            .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("raw"))
            .collect();
        files.sort_by_key(|e| std::cmp::Reverse(e.metadata().and_then(|m| m.modified()).ok()));
        for e in files.into_iter().take(25) {
            if let Some(name) = e.file_name().to_str() {
                items.push((name.to_string(), ".raw backup".to_string()));
            }
        }
    }
    if items.is_empty() {
        println!("__FILES__");
    } else {
        emit_filtered(items, cur);
    }
}

/// Hidden dynamic completion engine invoked by Bash, Zsh, Fish, and PowerShell scripts.
/// Outputs `value\tdescription` lines (or `__FILES__` when native path completion should run).
pub fn run_complete(args: &[String]) -> i32 {
    let words: Vec<&str> = args
        .iter()
        .skip_while(|a| a.as_str() == "--")
        .map(String::as_str)
        .collect();
    if words.is_empty() || words.len() == 1 {
        let cur = words.first().copied().unwrap_or("");
        let mut items: Vec<(String, String)> =
            Vec::with_capacity(PRIMARY_BINARIES.len() + BUILTINS.len() + 2);
        for &(name, desc) in BUILTINS {
            items.push((name.to_string(), desc.to_string()));
        }
        for &bin in PRIMARY_BINARIES {
            items.push((bin.to_string(), format!("Wrap {bin} output")));
        }
        items.push(("--help".to_string(), "Print help".to_string()));
        items.push(("--version".to_string(), "Print version".to_string()));
        emit_filtered(items, cur);
        return 0;
    }

    let cmd = words[0];
    let cur = *words.last().unwrap_or(&"");
    let prev = words.get(words.len() - 2).copied().unwrap_or("");

    // Value completion for common flags across subcommands.
    match prev {
        "--agent" | "-a" if cmd == "mcp" => {
            let items = [
                ("claude-desktop", "Claude Desktop MCP"),
                ("windsurf", "Windsurf MCP"),
                ("cline", "Cline MCP"),
                ("zed", "Zed MCP"),
                ("cursor", "Cursor MCP"),
                ("all", "All MCP clients"),
            ]
            .iter()
            .map(|(v, d)| ((*v).to_string(), (*d).to_string()))
            .collect();
            emit_filtered(items, cur);
            return 0;
        }
        "--agent" | "-a" | "--to" | "-t" => {
            let items = sessions::SUPPORTED_SESSION_AGENTS
                .iter()
                .map(|a| ((*a).to_string(), "coding agent".to_string()))
                .collect();
            emit_filtered(items, cur);
            return 0;
        }
        "--rate" => {
            let items = stats::MODEL_RATES
                .iter()
                .map(|(name, price)| ((*name).to_string(), format!("${price:.2}/1M input")))
                .collect();
            emit_filtered(items, cur);
            return 0;
        }
        "--tool" => {
            let mut items: Vec<(String, String)> = PRIMARY_BINARIES
                .iter()
                .map(|b| ((*b).to_string(), "wrapped tool".to_string()))
                .collect();
            items.push(("pipe".to_string(), "stdin pipe".to_string()));
            emit_filtered(items, cur);
            return 0;
        }
        "--budget" | "-b" => {
            let items = ["2k", "4k", "8k", "16k"]
                .iter()
                .map(|b| ((*b).to_string(), "approx tokens".to_string()))
                .collect();
            emit_filtered(items, cur);
            return 0;
        }
        "--since" => {
            let items = ["1h", "24h", "7d", "30d"]
                .iter()
                .map(|v| ((*v).to_string(), "time window".to_string()))
                .collect();
            emit_filtered(items, cur);
            return 0;
        }
        "--days" | "-d" => {
            let items = ["1", "7", "14", "30"]
                .iter()
                .map(|v| ((*v).to_string(), "days".to_string()))
                .collect();
            emit_filtered(items, cur);
            return 0;
        }
        "--fail-on" => {
            let items = [
                ("critical", "fail on critical only"),
                ("high", "fail on high or critical"),
                ("warn", "fail on any warning"),
                ("none", "never fail (default)"),
            ]
            .iter()
            .map(|(v, d)| ((*v).to_string(), (*d).to_string()))
            .collect();
            emit_filtered(items, cur);
            return 0;
        }
        "--write" | "-o" | "--out" | "--file" | "--path" | "--target" => {
            println!("__FILES__");
            return 0;
        }
        _ => {}
    }

    match cmd {
        "session" | "sessions" => {
            if words.len() == 2 {
                emit_filtered(
                    vec![
                        ("list".to_string(), "List local agent sessions".to_string()),
                        ("ls".to_string(), "Alias for list".to_string()),
                        (
                            "resume".to_string(),
                            "Resume session in native CLI".to_string(),
                        ),
                        (
                            "handoff".to_string(),
                            "Build/copy redacted handoff brief".to_string(),
                        ),
                    ],
                    cur,
                );
            } else {
                match words[1] {
                    "list" | "ls" => complete_flag_list(SESSION_LIST_FLAGS, cur),
                    "resume" if cur.starts_with('-') => {
                        complete_flag_list(SESSION_RESUME_FLAGS, cur)
                    }
                    "resume" => complete_session_ids(cur),
                    "handoff" if cur.starts_with('-') => complete_flag_list(HANDOFF_FLAGS, cur),
                    "handoff" => complete_session_ids(cur),
                    _ => {}
                }
            }
        }
        "handoff" => {
            if cur.starts_with('-') {
                complete_flag_list(HANDOFF_FLAGS, cur);
            } else {
                complete_session_ids(cur);
            }
        }
        "autopsy" => {
            if cur.starts_with('-') {
                complete_flag_list(AUTOPSY_FLAGS, cur);
            } else {
                complete_session_ids(cur);
            }
        }
        "learn" => {
            if cur.starts_with('-') {
                complete_flag_list(LEARN_FLAGS, cur);
            } else {
                println!("__FILES__");
            }
        }
        "undo" => {
            if cur.starts_with('-') {
                complete_flag_list(UNDO_FLAGS, cur);
            } else {
                println!("__FILES__");
            }
        }
        "xray" => complete_flag_list(XRAY_FLAGS, cur),
        "review" => complete_flag_list(REVIEW_FLAGS, cur),
        "audit" => complete_flag_list(AUDIT_FLAGS, cur),
        "discover" => complete_flag_list(DISCOVER_FLAGS, cur),
        "outline" | "map" => {
            if cur.starts_with('-') {
                complete_flag_list(
                    if cmd == "outline" {
                        OUTLINE_FLAGS
                    } else {
                        MAP_FLAGS
                    },
                    cur,
                );
            } else {
                println!("__FILES__");
            }
        }
        "pack" => {
            if cur.starts_with('-') {
                complete_flag_list(PACK_FLAGS, cur);
            } else {
                println!("__FILES__");
            }
        }
        "redact" => {
            if cur.starts_with('-') {
                complete_flag_list(REDACT_FLAGS, cur);
            } else {
                println!("__FILES__");
            }
        }
        "filter" => complete_flag_list(FILTER_FLAGS, cur),
        "trust" => complete_flag_list(TRUST_FLAGS, cur),
        "pipe" => complete_flag_list(PIPE_FLAGS, cur),
        "init" => complete_flag_list(INIT_FLAGS, cur),
        "stats" => complete_flag_list(STATS_FLAGS, cur),
        "doctor" => complete_flag_list(DOCTOR_FLAGS, cur),
        "update" | "upgrade" => complete_flag_list(UPDATE_FLAGS, cur),
        "mcp" => complete_flag_list(MCP_FLAGS, cur),
        "recall" if cur.starts_with('-') => complete_flag_list(RECALL_FLAGS, cur),
        "recall" => complete_recall_files(cur),
        "completions" => complete_flag_list(COMPLETIONS_ARGS, cur),
        "git" => complete_git_args(if words.len() >= 3 { words[1] } else { "" }, cur),
        other if is_wrapped_tool(other) && !is_builtin(other) => {
            println!("__FILES__");
        }
        _ => {}
    }
    0
}

/// Generates a dynamic shell completion script for `bash`, `zsh`, `fish`, or `powershell`.
/// Delegates wrapped CLI tools (`git`, `gh`, `cargo`, `ls`, etc.) directly to each shell's
/// native completer so `tkr git checkout f<TAB>` works identically to `git checkout f<TAB>`.
pub fn generate(shell: &str) -> Option<String> {
    let wrapped = PRIMARY_BINARIES.join(" ");
    match shell.to_ascii_lowercase().as_str() {
        "bash" => Some(format!(
            r#"_tkr_completions() {{
    local cur="${{COMP_WORDS[COMP_CWORD]}}"
    if [[ ${{COMP_CWORD}} -eq 1 ]]; then
        local out
        out="$(tkr __complete -- "${{cur}}" 2>/dev/null | cut -f1)"
        COMPREPLY=( $(compgen -W "${{out}}" -- "${{cur}}") )
        return
    fi
    local first="${{COMP_WORDS[1]}}"
    case " {wrapped} " in
        *" ${{first}} "*)
            if declare -F _command_offset >/dev/null 2>&1; then
                _command_offset 1
                return
            fi
            ;;
    esac
    local out
    out="$(tkr __complete -- "${{COMP_WORDS[@]:1:COMP_CWORD}}" 2>/dev/null)"
    if [[ "${{out}}" == "__FILES__" ]]; then
        compopt -o default 2>/dev/null
        COMPREPLY=()
        return
    fi
    local vals
    vals="$(printf '%s\n' "${{out}}" | cut -f1)"
    COMPREPLY=( $(compgen -W "${{vals}}" -- "${{cur}}") )
}}
complete -o default -F _tkr_completions tkr
"#
        )),
        "zsh" => Some(format!(
            r#"#compdef tkr
_tkr() {{
  if (( CURRENT == 2 )); then
    local -a items
    local line val desc
    while IFS=$'\t' read -r val desc; do
      [[ -z "$val" ]] && continue
      items+=("${{val}}:${{desc//:/\\:}}")
    done < <(tkr __complete -- "${{words[2]}}" 2>/dev/null)
    _describe -t commands 'tkr command' items
    return
  fi
  local first="${{words[2]}}"
  case " {wrapped} " in
    *" ${{first}} "*)
      shift words
      (( CURRENT-- ))
      _normal -P
      return
      ;;
  esac
  local -a args items
  args=("${{words[@]:1:$((CURRENT-1))}}")
  local out line val desc
  out="$(tkr __complete -- "${{args[@]}}" 2>/dev/null)"
  if [[ "$out" == "__FILES__" ]]; then
    _files
    return
  fi
  while IFS=$'\t' read -r val desc; do
    [[ -z "$val" ]] && continue
    if [[ -n "$desc" ]]; then
      items+=("${{val}}:${{desc//:/\\:}}")
    else
      items+=("${{val}}")
    fi
  done <<< "$out"
  _describe -t values 'option' items
}}
if [[ "${{funcstack[1]:-}}" == "_tkr" ]]; then
  _tkr "$@"
else
  compdef _tkr tkr
fi
"#
        )),
        "fish" => Some(format!(
            r#"complete -c tkr -e
function __tkr_wrapped_cmd
    set -l tokens (commandline -opc)
    test (count $tokens) -ge 2; or return 1
    contains -- $tokens[2] {wrapped}
end
function __tkr_complete_dynamic
    set -l tokens (commandline -opc)
    set -e tokens[1]
    set -l cur (commandline -ct)
    set -l out (tkr __complete -- $tokens $cur 2>/dev/null)
    if contains -- "__FILES__" $out
        __fish_complete_path $cur
        return
    end
    printf '%s\n' $out
end
function __tkr_delegate_wrapped
    set -l tokens (commandline -opc)
    set -e tokens[1]
    set -l cur (commandline -ct)
    complete -C (string join ' ' -- (string escape -- $tokens) (string escape -- $cur))
end
complete -c tkr -f -n 'not __tkr_wrapped_cmd' -a '(__tkr_complete_dynamic)'
complete -c tkr -f -n '__tkr_wrapped_cmd' -a '(__tkr_delegate_wrapped)'
"#
        )),
        "powershell" | "pwsh" => Some(
            r#"Register-ArgumentCompleter -Native -CommandName tkr -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)
    $tokens = @($commandAst.CommandElements | Select-Object -Skip 1 | ForEach-Object { $_.Extent.Text })
    if ([string]::IsNullOrEmpty($wordToComplete)) {
        $tokens += ''
    }
    $lines = & tkr __complete -- @tokens 2>$null
    if ($lines -contains '__FILES__') {
        $dirPrefix = ''
        $sepIdx = $wordToComplete.LastIndexOfAny([char[]]@('\', '/'))
        if ($sepIdx -ge 0) { $dirPrefix = $wordToComplete.Substring(0, $sepIdx + 1) }
        Get-ChildItem -Path "$wordToComplete*" -ErrorAction SilentlyContinue | ForEach-Object {
            $base = if ($_.PSIsContainer) { "$($_.Name)\" } else { $_.Name }
            $name = "$dirPrefix$base"
            [System.Management.Automation.CompletionResult]::new($name, $name, 'ProviderItem', $name)
        }
        return
    }
    foreach ($line in $lines) {
        if (-not $line -or $line -eq '__FILES__') { continue }
        $parts = $line -split "`t", 2
        $val = $parts[0]
        $desc = if ($parts.Length -gt 1 -and $parts[1]) { $parts[1] } else { $val }
        [System.Management.Automation.CompletionResult]::new($val, $val, 'ParameterValue', $desc)
    }
}
"#
            .to_string(),
        ),
        _ => None,
    }
}

/// Detects the current user's shell name from `$SHELL` (or `pwsh` on Windows).
pub fn detect_shell() -> Option<&'static str> {
    if let Ok(sh) = std::env::var("SHELL") {
        let base = sh
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&sh)
            .to_ascii_lowercase();
        let base = base.strip_suffix(".exe").unwrap_or(&base);
        return match base {
            "bash" => Some("bash"),
            "zsh" => Some("zsh"),
            "fish" => Some("fish"),
            "pwsh" | "powershell" => Some("powershell"),
            _ => None,
        };
    }
    #[cfg(windows)]
    {
        Some("powershell")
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
        if existing[end..].starts_with("\r\n") {
            end += 2;
        } else if existing[end..].starts_with('\n') {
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
        let block = format!(
            "{ZSH_BLOCK_START}\n{}\n{ZSH_BLOCK_END}\n",
            script.trim_end()
        );
        let existing = fs::read_to_string(&path).unwrap_or_default();
        if existing.replace("\r\n", "\n").contains(&block) {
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
            .map(|c| c.contains(ZSH_BLOCK_START) || c.contains(".zfunc"))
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
                "tkr completions: could not detect shell. Pass one explicitly: tkr completions --install <bash|zsh|fish|powershell>"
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
                "tkr completions: could not detect shell. Pass one explicitly: tkr completions --remove <bash|zsh|fish|powershell>"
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
