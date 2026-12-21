//! `PreToolUse` hook handler (`tkr hook <antigravity|claude|cursor|codex>`) and
//! plugin command rewriter (`tkr rewrite <cmd>`).
//!
//! Reads the agent's JSON hook payload from `stdin`, checks whether the command is a
//! single allowlisted tool call (with no shell pipes or redirects), and emits the
//! agent-specific JSON decision to rewrite it to `tkr <cmd>`.

use std::io::{self, Read};

use serde_json::{Value, json};

use crate::router::{self, TargetTool};

/// Runs `tkr hook <antigravity|claude|cursor|codex>`, reading a `PreToolUse` /
/// `beforeShellExecution` JSON payload from `stdin` and emitting a rewrite JSON
/// decision on `stdout` when applicable.
pub fn run_hook(args: &[String]) -> i32 {
    let Some(target) = args.first().map(String::as_str) else {
        eprintln!("Usage: tkr hook <antigravity|claude|cursor|codex>");
        return 2;
    };

    let mut input = String::new();
    if io::stdin().read_to_string(&mut input).is_err() {
        return 0;
    }

    let Ok(val) = serde_json::from_str::<Value>(&input) else {
        match target {
            "antigravity" => println!("{{\"decision\":\"allow\"}}"),
            "cursor" => println!("{{\"permission\":\"allow\"}}"),
            _ => {}
        }
        return 0;
    };

    match target {
        "antigravity" => handle_antigravity(&val),
        "claude" => handle_claude(&val),
        "cursor" => handle_cursor(&val),
        "codex" => handle_codex(&val),
        other => {
            eprintln!(
                "tkr hook: unknown target '{}' (expected antigravity, claude, cursor, or codex)",
                other
            );
            return 2;
        }
    }
    0
}

/// Runs `tkr rewrite <cmd...>`, printing the rewritten `tkr ...` command to `stdout`
/// and exiting `0` when a rewrite applies, or printing nothing and exiting `1` otherwise.
/// Used by thin plugin shims (such as OpenCode's TypeScript plugin).
pub fn run_rewrite(args: &[String]) -> i32 {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        if args.is_empty() {
            eprintln!("Usage: tkr rewrite <command>");
            return 2;
        }
        println!(
            "Usage: tkr rewrite <command>\n\n\
             Prints the rewritten `tkr <command>` on stdout (exit 0) if eligible,\n\
             or prints nothing (exit 1) if the command should pass through untouched."
        );
        return 0;
    }

    let cmd = args.join(" ");
    match rewrite_command(&cmd) {
        Some(rewritten) => {
            println!("{}", rewritten);
            0
        }
        None => 1,
    }
}

/// Handles Antigravity `PreToolUse` JSON (`toolCall.args.CommandLine`) and prints
/// an `allow` decision with an optional `overwrite.CommandLine`.
fn handle_antigravity(val: &Value) {
    let cmd = val
        .get("toolCall")
        .and_then(|tc| tc.get("args"))
        .and_then(|a| a.get("CommandLine"))
        .and_then(Value::as_str);

    if let Some(original) = cmd
        && let Some(rewritten) = rewrite_command(original)
    {
        let out = json!({
            "decision": "allow",
            "overwrite": {
                "CommandLine": rewritten
            }
        });
        println!("{}", out);
        return;
    }
    println!("{{\"decision\":\"allow\"}}");
}

/// Handles Claude Code `PreToolUse` JSON (`tool_input.command`) and prints
/// `hookSpecificOutput.updatedInput.command` when a rewrite applies.
fn handle_claude(val: &Value) {
    let cmd = val
        .get("tool_input")
        .and_then(|ti| ti.get("command"))
        .and_then(Value::as_str);

    if let Some(original) = cmd
        && let Some(rewritten) = rewrite_command(original)
    {
        let out = json!({
            "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "allow",
                "updatedInput": {
                    "command": rewritten
                }
            }
        });
        println!("{}", out);
    }
}

/// Handles Cursor `beforeShellExecution` JSON (`command`) and prints
/// `permission: "allow"` with snake_case `updated_input.command` when a rewrite applies.
fn handle_cursor(val: &Value) {
    let cmd = val.get("command").and_then(Value::as_str);

    if let Some(original) = cmd
        && let Some(rewritten) = rewrite_command(original)
    {
        let out = json!({
            "permission": "allow",
            "updated_input": {
                "command": rewritten
            }
        });
        println!("{}", out);
        return;
    }
    println!("{{\"permission\":\"allow\"}}");
}

/// Handles OpenAI Codex CLI `PreToolUse` JSON (`tool_input.command`) and prints
/// root-level `permissionDecision: "allow"` with `updatedInput.command` when a rewrite applies.
fn handle_codex(val: &Value) {
    let cmd = val
        .get("tool_input")
        .and_then(|ti| ti.get("command"))
        .and_then(Value::as_str);

    if let Some(original) = cmd
        && let Some(rewritten) = rewrite_command(original)
    {
        let out = json!({
            "permissionDecision": "allow",
            "updatedInput": {
                "command": rewritten
            }
        });
        println!("{}", out);
        return;
    }
    println!("{{}}");
}

/// Rewrites a bare (or `rtk`-prefixed) `gh`, `curl`, or `wget` command to `tkr ...`
/// only when it is safe and allowlisted. Leaves pipes, redirects, and other tools untouched.
pub fn rewrite_command(cmd: &str) -> Option<String> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() || contains_shell_operators(trimmed) {
        return None;
    }

    let tokens: Vec<String> = split_shell_words(trimmed)?;
    let first = tokens.first()?.as_str();

    // Never touch commands already prefixed with `tkr` (including path/Windows `.exe` forms).
    let first_base = first.rsplit(['/', '\\']).next().unwrap_or(first);
    let first_name = first_base.strip_suffix(".exe").unwrap_or(first_base);
    if first_name.eq_ignore_ascii_case("tkr") {
        return None;
    }

    // If `rtk`'s hook ran first and turned `gh`/`curl`/`wget` into `rtk gh ...`,
    // strip `rtk ` so `tkr` handles GitHub & HTTP regardless of hook execution order.
    let (tool_str, tool_args) = if first_name.eq_ignore_ascii_case("rtk") && tokens.len() >= 2 {
        (tokens[1].as_str(), &tokens[2..])
    } else {
        (first, &tokens[1..])
    };

    let tool_base = tool_str
        .strip_suffix(".exe")
        .unwrap_or(tool_str)
        .to_ascii_lowercase();
    let tool = match tool_base.as_str() {
        "gh" => TargetTool::Gh,
        "glab" => TargetTool::Glab,
        "kubectl" => TargetTool::Kubectl,
        "docker" => TargetTool::Docker,
        "git" => TargetTool::Git,
        "pytest" => TargetTool::Pytest,
        "ruff" => TargetTool::Ruff,
        "mypy" => TargetTool::Mypy,
        "pip" | "pip3" => TargetTool::Pip,
        "uv" => TargetTool::Uv,
        "cargo" => TargetTool::Cargo,
        "go" => TargetTool::Go,
        "golangci-lint" => TargetTool::GolangciLint,
        "terraform" => TargetTool::Terraform,
        "tofu" => TargetTool::Tofu,
        "aws" => TargetTool::Aws,
        "gcloud" => TargetTool::Gcloud,
        "az" => TargetTool::Az,
        "mvn" | "mvnw" => TargetTool::Mvn,
        "gradle" | "gradlew" => TargetTool::Gradle,
        "ctest" => TargetTool::Ctest,
        "make" => TargetTool::Make,
        "ninja" => TargetTool::Ninja,
        "vitest" => TargetTool::Vitest,
        "jest" => TargetTool::Jest,
        "bun" => TargetTool::Bun,
        "node" => TargetTool::Node,
        "tsc" => TargetTool::Tsc,
        "eslint" => TargetTool::Eslint,
        "biome" => TargetTool::Biome,
        "prettier" => TargetTool::Prettier,
        "npm" => TargetTool::Npm,
        "npx" => TargetTool::Npx,
        "pnpm" => TargetTool::Pnpm,
        "yarn" => TargetTool::Yarn,
        "vite" => TargetTool::Vite,
        "esbuild" => TargetTool::Esbuild,
        "next" => TargetTool::Next,
        "curl" => TargetTool::Curl,
        "wget" => TargetTool::Wget,
        _ => return None,
    };

    if router::should_bypass(tool, tool_args) {
        return None;
    }

    let rest = if first_name.eq_ignore_ascii_case("rtk") {
        trimmed.strip_prefix(first)?.trim_start()
    } else {
        trimmed
    };
    Some(format!("tkr {}", rest))
}

/// Detects unquoted shell operators (`|`, `>`, `<`, `;`, `&`, newline) so piped or
/// redirected commands pass through untouched.
fn contains_shell_operators(cmd: &str) -> bool {
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    for ch in cmd.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if !in_single => escaped = true,
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '|' | '>' | '<' | ';' | '&' | '\n' if !in_single && !in_double => return true,
            _ => {}
        }
    }
    false
}

/// Splits a shell command into words while respecting single quotes, double quotes,
/// and backslash escapes. Returns `None` on unclosed quotes.
fn split_shell_words(cmd: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut has_token = false;

    for ch in cmd.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            has_token = true;
            continue;
        }
        match ch {
            '\\' if !in_single => {
                escaped = true;
                has_token = true;
            }
            '\'' if !in_double => {
                in_single = !in_single;
                has_token = true;
            }
            '"' if !in_single => {
                in_double = !in_double;
                has_token = true;
            }
            c if c.is_whitespace() && !in_single && !in_double => {
                if has_token {
                    words.push(std::mem::take(&mut current));
                    has_token = false;
                }
            }
            _ => {
                current.push(ch);
                has_token = true;
            }
        }
    }

    if in_single || in_double {
        return None;
    }
    if has_token {
        words.push(current);
    }
    Some(words)
}
