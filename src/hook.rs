use std::io::{self, Read};

use serde_json::{Value, json};

use crate::router::{self, TargetTool};

/// Runs `tkr hook <antigravity|claude>`, reading a `PreToolUse` JSON payload
/// from `stdin` and emitting a rewrite JSON decision on `stdout` when applicable.
pub fn run_hook(args: &[String]) -> i32 {
    let Some(target) = args.first().map(String::as_str) else {
        eprintln!("Usage: tkr hook <antigravity|claude>");
        return 2;
    };

    let mut input = String::new();
    if io::stdin().read_to_string(&mut input).is_err() {
        return 0;
    }

    let Ok(val) = serde_json::from_str::<Value>(&input) else {
        if target == "antigravity" {
            println!("{{\"decision\":\"allow\"}}");
        }
        return 0;
    };

    match target {
        "antigravity" => handle_antigravity(&val),
        "claude" => handle_claude(&val),
        other => {
            eprintln!(
                "tkr hook: unknown target '{}' (expected antigravity or claude)",
                other
            );
            return 2;
        }
    }
    0
}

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

/// Rewrites a bare (or `rtk`-prefixed) `gh`, `curl`, or `wget` command to `tkr ...`
/// only when it is safe and allowlisted. Leaves pipes, redirects, and other tools untouched.
pub fn rewrite_command(cmd: &str) -> Option<String> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() || contains_shell_operators(trimmed) {
        return None;
    }

    let tokens: Vec<String> = split_shell_words(trimmed)?;
    let first = tokens.first()?.as_str();

    // Never touch commands already prefixed with `tkr` or explicit bypasses.
    if first == "tkr" || first.ends_with("/tkr") {
        return None;
    }

    // If `rtk`'s hook ran first and turned `gh`/`curl`/`wget` into `rtk gh ...`,
    // strip `rtk ` so `tkr` handles GitHub & HTTP regardless of hook execution order.
    let (tool_str, tool_args) = if first == "rtk" && tokens.len() >= 2 {
        (tokens[1].as_str(), &tokens[2..])
    } else {
        (first, &tokens[1..])
    };

    let tool = match tool_str {
        "gh" => TargetTool::Gh,
        "curl" => TargetTool::Curl,
        "wget" => TargetTool::Wget,
        _ => return None,
    };

    if router::should_bypass(tool, tool_args) {
        return None;
    }

    let rest = if first == "rtk" {
        trimmed.strip_prefix("rtk")?.trim_start()
    } else {
        trimmed
    };
    Some(format!("tkr {}", rest))
}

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
