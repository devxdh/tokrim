const BASH_COMPLETION: &str = r#"_tkr_completions() {
    local cur="${COMP_WORDS[COMP_CWORD]}"
    if [[ ${COMP_CWORD} -eq 1 ]]; then
        COMPREPLY=( $(compgen -W "gh curl wget pipe init doctor stats hook completions --help --version" -- "${cur}") )
    elif [[ ${COMP_WORDS[1]} == "pipe" ]]; then
        COMPREPLY=( $(compgen -W "--json --html --md --markdown --log --diff --list --help" -- "${cur}") )
    elif [[ ${COMP_WORDS[1]} == "init" ]]; then
        COMPREPLY=( $(compgen -W "--all --agy --antigravity --claude --codex --opencode --cursor --windsurf --project --hook --yes --dry-run --help" -- "${cur}") )
    elif [[ ${COMP_WORDS[1]} == "completions" ]]; then
        COMPREPLY=( $(compgen -W "bash zsh fish powershell" -- "${cur}") )
    fi
}
complete -F _tkr_completions tkr
"#;

const ZSH_COMPLETION: &str = r#"#compdef tkr
_tkr() {
  local -a subcommands
  subcommands=(
    'gh:Wrap GitHub CLI commands'
    'curl:Wrap curl HTTP requests'
    'wget:Wrap wget HTTP requests'
    'pipe:Auto-compact stdin from scripts'
    'init:Configure AI agent rules'
    'doctor:Verify upstream binaries and agent configs'
    'stats:Show cumulative token savings'
    'completions:Generate shell completions'
  )
  _describe 'command' subcommands
}
compdef _tkr tkr
"#;

const FISH_COMPLETION: &str = r#"complete -c tkr -f
complete -c tkr -n '__fish_use_subcommand' -a 'gh curl wget pipe init doctor stats hook completions'
complete -c tkr -n '__fish_seen_subcommand_from pipe' -l json -l html -l md -l log -l diff -l list
complete -c tkr -n '__fish_seen_subcommand_from init' -l all -l agy -l claude -l codex -l opencode -l cursor -l windsurf -l project -l hook -l yes -l dry-run
complete -c tkr -n '__fish_seen_subcommand_from completions' -a 'bash zsh fish powershell'
"#;

const POWERSHELL_COMPLETION: &str = r#"Register-ArgumentCompleter -Native -CommandName tkr -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)
    @('gh', 'curl', 'wget', 'init', 'stats', 'completions', '--help', '--version') |
        Where-Object { $_ -like "$wordToComplete*" } |
        ForEach-Object { [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_) }
}
"#;

/// Returns static shell completion script for `bash`, `zsh`, `fish`, or `powershell`.
pub fn generate(shell: &str) -> Option<&'static str> {
    match shell.to_ascii_lowercase().as_str() {
        "bash" => Some(BASH_COMPLETION),
        "zsh" => Some(ZSH_COMPLETION),
        "fish" => Some(FISH_COMPLETION),
        "powershell" | "pwsh" => Some(POWERSHELL_COMPLETION),
        _ => None,
    }
}

/// Runs `tkr completions <bash|zsh|fish|powershell>`.
pub fn run_completions(args: &[String]) -> i32 {
    let Some(shell) = args.first() else {
        eprintln!("Usage: tkr completions <bash|zsh|fish|powershell>");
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
