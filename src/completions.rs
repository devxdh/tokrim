//! Shell completion scripts for `tkr completions <shell>`.
//!
//! Tool names are derived from [`crate::router::PRIMARY_BINARIES`] so completions
//! stay permanently in sync with the router allowlist.

use crate::router::PRIMARY_BINARIES;

const BUILTINS: &[&str] = &[
    "pipe",
    "recall",
    "init",
    "doctor",
    "stats",
    "hook",
    "rewrite",
    "update",
    "completions",
];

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
    elif [[ ${{COMP_WORDS[1]}} == "pipe" ]]; then
        COMPREPLY=( $(compgen -W "--json --html --md --markdown --log --diff --list --help" -- "${{cur}}") )
    elif [[ ${{COMP_WORDS[1]}} == "init" ]]; then
        COMPREPLY=( $(compgen -W "--all --agy --antigravity --claude --codex --opencode --cursor --windsurf --project --hook --code-mode --remove --exclude-rtk --yes --dry-run --help" -- "${{cur}}") )
    elif [[ ${{COMP_WORDS[1]}} == "completions" ]]; then
        COMPREPLY=( $(compgen -W "bash zsh fish powershell" -- "${{cur}}") )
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
                "    'pipe:Auto-compact stdin from scripts'\n\
                 'recall:Search or slice spilled .raw recovery files'\n\
                 'init:Configure AI agent rules'\n\
                 'doctor:Verify upstream binaries and agent configs'\n\
                 'stats:Show cumulative token savings'\n\
                 'hook:PreToolUse command rewrite hook'\n\
                 'rewrite:Print rewritten tkr command'\n\
                 'update:Update tkr to the latest release'\n\
                 'completions:Generate shell completions'\n",
            );
            Some(format!(
                "#compdef tkr\n_tkr() {{\n  local -a subcommands\n  subcommands=(\n{lines}  )\n  _describe 'command' subcommands\n}}\ncompdef _tkr tkr\n"
            ))
        }
        "fish" => {
            let words = cmds.join(" ");
            Some(format!(
                "complete -c tkr -f\n\
                 complete -c tkr -n '__fish_use_subcommand' -a '{words}'\n\
                 complete -c tkr -n '__fish_seen_subcommand_from pipe' -l json -l html -l md -l log -l diff -l list\n\
                 complete -c tkr -n '__fish_seen_subcommand_from init' -l all -l agy -l claude -l codex -l opencode -l cursor -l windsurf -l project -l hook -l code-mode -l remove -l exclude-rtk -l yes -l dry-run\n\
                 complete -c tkr -n '__fish_seen_subcommand_from completions' -a 'bash zsh fish powershell'\n"
            ))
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

/// Runs `tkr completions <bash|zsh|fish|powershell>`.
pub fn run_completions(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("Usage: tkr completions <bash|zsh|fish|powershell>");
        return 0;
    }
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
