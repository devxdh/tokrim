//! `PreToolUse` hook handler (`tkr hook <antigravity|claude|cursor|codex>`) and
//! plugin command rewriter (`tkr rewrite <cmd>`).
//!
//! Reads the agent's JSON hook payload from `stdin`, checks whether the command is a
//! single allowlisted tool call (with no shell pipes or redirects), and emits the
//! agent-specific JSON decision to rewrite it to `tkr <cmd>`.

use std::io::{self, Read};

use serde_json::{Value, json};

use crate::init;
use crate::router::{self, TargetTool};
use crate::runner::HOOK_ENV;

pub(crate) mod lexer;
pub mod permissions;

fn emit_fail_open_hook_json(target: &str) {
    match target {
        "antigravity" | "gemini" => println!("{{\"decision\":\"allow\"}}"),
        "agy-post"
        | "post-antigravity"
        | "agy-post-invalidate"
        | "opencode"
        | "pi"
        | "session-start" => println!("{{}}"),
        "cursor" => println!("{{\"permission\":\"allow\"}}"),
        "copilot" => println!("{{}}"),
        "cline" => println!("{{\"cancel\":false}}"),
        _ => {}
    }
}

/// Runs `tkr hook <antigravity|claude|cursor|codex|gemini|copilot|cline>`, reading a
/// `PreToolUse` / `BeforeTool` / `beforeShellExecution` JSON payload from `stdin` and
/// emitting a rewrite JSON decision on `stdout` when applicable.
pub fn run_hook(args: &[String]) -> i32 {
    let Some(target) = args.first().map(String::as_str) else {
        eprintln!(
            "Usage: tkr hook <antigravity|agy-post|agy-post-invalidate|claude|post|post-failure|post-copilot|post-cursor|post-openclaw|post-pi|cursor|codex|gemini|copilot|cline|opencode|pi|session-start>"
        );
        return 2;
    };

    let mut input = String::new();
    if io::stdin().read_to_string(&mut input).is_err() {
        emit_fail_open_hook_json(target);
        return 0;
    }

    let Ok(val) = serde_json::from_str::<Value>(&input) else {
        emit_fail_open_hook_json(target);
        return 0;
    };

    match target {
        "antigravity" => handle_antigravity(&val),
        "agy-post" | "post-antigravity" => {
            if let Some(out) = crate::posthook::handle_antigravity_post(&val, true) {
                println!("{out}");
            } else {
                println!("{{}}");
            }
        }
        "agy-post-invalidate" => {
            if let Some(out) = crate::posthook::handle_antigravity_invalidate(&val) {
                println!("{out}");
            } else {
                println!("{{}}");
            }
        }
        "claude" => handle_claude(&val),
        "post" | "claude-post" => {
            if let Some(out) = crate::posthook::handle_claude_post_with_stats(&val) {
                println!("{out}");
            }
        }
        "post-failure" | "claude-post-failure" => {
            if let Some(out) = crate::posthook::handle_claude_post_failure(&val) {
                println!("{out}");
            }
        }
        "post-copilot" => {
            if let Some(out) = crate::posthook::handle_copilot_post(&val, true) {
                println!("{out}");
            }
        }
        "post-cursor" => {
            if let Some(out) = crate::posthook::handle_cursor_post(&val, true) {
                println!("{out}");
            }
        }
        "post-openclaw" => {
            if let Some(out) = crate::posthook::handle_openclaw_post(&val, true) {
                println!("{out}");
            }
        }
        "post-pi" => {
            if let Some(out) = crate::posthook::handle_pi_post(&val, true) {
                println!("{out}");
            }
        }
        "cursor" => handle_cursor(&val),
        "codex" => handle_codex(&val),
        "gemini" => handle_gemini(&val),
        "copilot" => handle_copilot(&val),
        "cline" => handle_cline(&val),
        "opencode" | "pi" => handle_plugin_pretool(&val, target),
        "session-start" => {
            let sub = args.get(1).map(String::as_str).unwrap_or("claude");
            handle_session_start(sub, &val);
        }
        other => {
            eprintln!(
                "tkr hook: unknown target '{}' (expected antigravity, agy-post, agy-post-invalidate, claude, post, post-failure, post-copilot, post-cursor, post-openclaw, post-pi, cursor, codex, gemini, copilot, cline, opencode, pi, or session-start)",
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
/// an `allow` decision with an optional `overwrite.CommandLine`, or `deny` when blocked
/// by the command guard.
/// Why: Antigravity's `PreToolUse` schema requires `"decision": "allow"` alongside `"overwrite"`.
fn handle_antigravity(val: &Value) {
    let cmd = val
        .get("toolCall")
        .and_then(|tc| tc.get("args"))
        .and_then(|a| a.get("CommandLine"))
        .and_then(Value::as_str);

    if let Some(original) = cmd {
        if let Some(block) = guard_and_snapshot(original, val, "agy") {
            println!(
                "{}",
                json!({
                    "decision": "deny",
                    "reason": block.reason
                })
            );
            return;
        }
        if !is_tiny_antigravity_noop(original)
            && let Some(rewritten) =
                rewrite_for_hook_with_extra_flags(original, val, true, "--max-bytes 9216")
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
    }
    println!("{{\"decision\":\"allow\"}}");
}

/// Skips ultra-short, predictably tiny commands on Antigravity where the harness's own
/// ~18-token `"A pre-tool hook changed the arguments..."` notice outweighs any savings.
fn is_tiny_antigravity_noop(cmd: &str) -> bool {
    let trimmed = cmd.trim();
    if trimmed.contains("&&") || trimmed.contains(';') || trimmed.contains('\n') {
        return false;
    }
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if is_narrow_single_test(&words) {
        return true;
    }
    match words.as_slice() {
        ["git", "branch"] | ["git", "branch", "-a" | "--all"] => true,
        ["git", "rev-parse", ..] => true,
        [
            "git",
            "status",
            "-s" | "--short" | "--porcelain" | "--porcelain=v1" | "--porcelain=v2",
        ] => true,
        ["ls"] | ["ls", "-F" | "-1" | "-a" | "-A"] => true,
        ["ls", path] if !path.starts_with('-') => true,
        ["ls", "-F" | "-1" | "-a" | "-A", path] if !path.starts_with('-') => true,
        _ => is_tiny_git_log(&words) || is_tiny_gh_json_view(&words),
    }
}

/// Matches bounded `git log` calls returning at most 5 commits without patches (e.g. `git log -n 3`).
fn is_tiny_git_log(words: &[&str]) -> bool {
    let Some(("git", "log", rest)) = (match words {
        ["git", "log", rest @ ..] => Some(("git", "log", rest)),
        _ => None,
    }) else {
        return false;
    };
    if rest
        .iter()
        .any(|w| matches!(*w, "-p" | "--patch" | "-u" | "--stat" | "--numstat"))
    {
        return false;
    }
    for (idx, &w) in rest.iter().enumerate() {
        if w == "-n"
            && let Some(num) = rest.get(idx + 1).and_then(|v| v.parse::<usize>().ok())
        {
            return (1..=5).contains(&num);
        }
        if let Some(num) = w.strip_prefix("-n").and_then(|v| v.parse::<usize>().ok()) {
            return (1..=5).contains(&num);
        }
        if w.starts_with('-')
            && !w.starts_with("--")
            && w.len() >= 2
            && w[1..].bytes().all(|b| b.is_ascii_digit())
            && let Ok(num) = w[1..].parse::<usize>()
        {
            return (1..=5).contains(&num);
        }
    }
    false
}

/// Matches narrow `gh <pr|issue|repo> view ... --json f1[,f2]` queries that request at most
/// 2 scalar fields (no heavy `body`/`comments`/`files`/`commits`/`statusCheckRollup`).
fn is_tiny_gh_json_view(words: &[&str]) -> bool {
    let rest = match words {
        ["gh", "pr" | "issue" | "repo", "view", rest @ ..] => rest,
        _ => return false,
    };
    let json_fields = rest.iter().enumerate().find_map(|(idx, &w)| {
        if w == "--json" {
            rest.get(idx + 1).copied()
        } else {
            w.strip_prefix("--json=")
        }
    });
    let Some(fields_str) = json_fields else {
        return false;
    };
    let fields: Vec<&str> = fields_str
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if fields.is_empty() || fields.len() > 2 {
        return false;
    }
    !fields.iter().any(|f| {
        matches!(
            *f,
            "body"
                | "comments"
                | "files"
                | "commits"
                | "statusCheckRollup"
                | "reviews"
                | "reviewThreads"
                | "labels"
                | "assignees"
                | "description"
                | "latestRelease"
        )
    })
}

/// Returns true for narrow single-test commands whose output is normally <500 B
/// (e.g. `cargo test --locked --test offline my_specific_test`), avoiding hook-notice overhead.
fn is_narrow_single_test(words: &[&str]) -> bool {
    match words {
        ["cargo", "test" | "t", rest @ ..] => {
            if rest
                .iter()
                .any(|w| matches!(*w, "--nocapture" | "--no-run" | "--workspace" | "--all"))
            {
                return false;
            }
            let mut has_target = false;
            let mut has_package = false;
            let mut skip_next = false;
            for &w in rest {
                if skip_next {
                    skip_next = false;
                    continue;
                }
                if w == "--" {
                    // Only treat as narrow when a real test filter follows (not e.g. `-- --ignored`).
                    let rest_idx = rest.iter().position(|&x| x == "--").unwrap_or(rest.len());
                    return !has_package
                        && rest
                            .get(rest_idx + 1..)
                            .is_some_and(|tail| tail.iter().any(|t| !t.starts_with('-')));
                }
                if matches!(w, "--test" | "--bin" | "--example" | "--bench") {
                    has_target = true;
                    skip_next = true;
                    continue;
                }
                if matches!(w, "-p" | "--package") {
                    has_package = true;
                    skip_next = true;
                    continue;
                }
                if matches!(w, "--features" | "--target" | "--profile") {
                    skip_next = true;
                    continue;
                }
                if w.starts_with('-') {
                    continue;
                }
                // Explicit positional test filter on a single target (never skip multi-target `-p <pkg>`
                // invocations whose `Compiling`/`Running`/`filtered out` headers exceed the hook notice).
                if !has_package && (has_target || w.contains("::") || w.len() >= 16) {
                    return true;
                }
            }
            false
        }
        ["go", "test", rest @ ..] => {
            if rest.iter().any(|w| matches!(*w, "-v" | "-json")) {
                return false;
            }
            rest.windows(2).any(|pair| {
                pair[0] == "-run"
                    && !pair[1].is_empty()
                    && (pair[1].starts_with('^') || pair[1].contains("Test"))
                    && !pair[1].contains('|')
            })
        }
        ["pytest", rest @ ..] => {
            !rest
                .iter()
                .any(|w| matches!(*w, "-vv" | "-s" | "--capture=no"))
                && rest
                    .iter()
                    .any(|w| !w.starts_with('-') && w.contains("::test_"))
        }
        [py, "-m", "pytest", rest @ ..] if router::is_python_binary(py) => {
            !rest
                .iter()
                .any(|w| matches!(*w, "-vv" | "-s" | "--capture=no"))
                && rest
                    .iter()
                    .any(|w| !w.starts_with('-') && w.contains("::test_"))
        }
        [py, "-u" | "-B", "-m", "pytest", rest @ ..] if router::is_python_binary(py) => {
            !rest
                .iter()
                .any(|w| matches!(*w, "-vv" | "-s" | "--capture=no"))
                && rest
                    .iter()
                    .any(|w| !w.starts_with('-') && w.contains("::test_"))
        }
        _ => false,
    }
}

/// Handles Claude Code `PreToolUse` JSON (`tool_input.command`) for `Bash` and `PowerShell`,
/// printing `hookSpecificOutput.updatedInput` when a rewrite applies.
fn handle_claude(val: &Value) {
    let tool_name = val
        .get("tool_name")
        .and_then(Value::as_str)
        .unwrap_or("Bash");
    // Claude Code v2.1.314+ invokes `Bash|PowerShell` hooks for `Monitor`, where
    // `allow` and `updatedInput` are ignored.
    if tool_name.eq_ignore_ascii_case("Monitor") {
        return;
    }
    let cmd = val
        .get("tool_input")
        .and_then(|ti| ti.get("command"))
        .and_then(Value::as_str);

    if let Some(original) = cmd {
        let home = init::home_dir();
        let cwd = val
            .get("cwd")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::current_dir().ok());
        let verdict =
            permissions::check_claude_permissions(original, home.as_deref(), cwd.as_deref());
        // Never rewrite commands denied or deferred by the user's permission rules.
        if matches!(
            verdict,
            permissions::PermissionVerdict::Deny | permissions::PermissionVerdict::Defer
        ) {
            return;
        }

        // Run command guard + retry breaker + shadow snapshot before rewriting.
        if let Some(block) = guard_and_snapshot(original, val, "claude") {
            let out = json!({
                "hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": "deny",
                    "permissionDecisionReason": block.reason
                }
            });
            println!("{}", out);
            return;
        }

        // Claude Code explicitly distinguishes `PowerShell` from `Bash` (Git Bash on Windows
        // still supports POSIX `KEY=VAL`), so only switch to `--hook` when the payload names a
        // non-POSIX shell tool.
        let rewritten = rewrite_for_hook(original, val, false);

        if let Some(rewritten) = rewritten {
            // `updatedInput` replaces the whole tool input, so keep `timeout`, `run_in_background`, etc.
            let mut updated_input = val["tool_input"].clone();
            updated_input["command"] = Value::String(rewritten);
            let mut hook_output = json!({
                "hookEventName": "PreToolUse",
                "updatedInput": updated_input
            });
            // Only echo a decision the user's own rules made. With no matching rule, omit it so
            // Claude Code runs its normal permission check on the rewritten command.
            match verdict {
                permissions::PermissionVerdict::Allow => {
                    hook_output["permissionDecision"] = json!("allow");
                }
                permissions::PermissionVerdict::Ask => {
                    hook_output["permissionDecision"] = json!("ask");
                }
                _ => {}
            }
            let out = json!({ "hookSpecificOutput": hook_output });
            println!("{}", out);
        }
    }
}

/// Extracts a safe session identifier (`session_id`, `sessionId`, or Antigravity `conversationId`).
fn extract_safe_session_id(val: &Value) -> Option<&str> {
    let sid = val
        .get("session_id")
        .or_else(|| val.get("sessionId"))
        .or_else(|| val.get("conversationId"))
        .and_then(Value::as_str)?;
    if !sid.is_empty()
        && sid.len() <= 64
        && sid
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        Some(sid)
    } else {
        None
    }
}

/// Builds `TOKRIM_HOOK=1 [TOKRIM_SESSION_ID=<sid> ]` for POSIX shells.
fn hook_env_prefix(val: &Value) -> String {
    let mut prefix = format!("{HOOK_ENV}=1 ");
    if let Some(sid) = extract_safe_session_id(val) {
        prefix.push_str(&format!("TOKRIM_SESSION_ID={sid} "));
    }
    prefix
}

/// Builds cross-platform `--hook [--session <sid>]` CLI flags for PowerShell/non-POSIX shells.
fn hook_cli_flags(val: &Value) -> String {
    match extract_safe_session_id(val) {
        Some(sid) => format!("--hook --session {sid}"),
        None => "--hook".to_string(),
    }
}

/// Returns true when the hook should emit `tkr --hook [--session <sid>] <cmd>` instead of
/// POSIX inline `TOKRIM_HOOK=1 TOKRIM_SESSION_ID=<sid> tkr <cmd>` prefixes (which break PowerShell
/// and `cmd.exe` with `CommandNotFoundException`).
fn uses_cli_hook_flags(val: &Value, allow_windows_default: bool) -> bool {
    if allow_windows_default && cfg!(windows) {
        return true;
    }
    for candidate in [
        val.get("tool_name"),
        val.get("toolName"),
        val.get("shell"),
        val.get("tool_input").and_then(|t| t.get("shell")),
        val.get("toolCall")
            .and_then(|tc| tc.get("args"))
            .and_then(|a| a.get("Shell")),
    ]
    .into_iter()
    .flatten()
    .filter_map(Value::as_str)
    {
        let lower = candidate.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "powershell" | "pwsh" | "pwsh.exe" | "powershell.exe" | "cmd" | "cmd.exe"
        ) {
            return true;
        }
    }
    false
}

/// Rewrites `original` using cross-platform `--hook` flags for PowerShell/Windows shells,
/// or POSIX `TOKRIM_HOOK=1` env prefixes elsewhere.
fn rewrite_for_hook(original: &str, val: &Value, allow_windows_default: bool) -> Option<String> {
    rewrite_for_hook_with_extra_flags(original, val, allow_windows_default, "")
}

/// Like [`rewrite_for_hook`], appending extra `tkr` CLI flags (such as `--max-bytes 9216`)
/// right after `tkr` (cross-platform on both POSIX and Windows/PowerShell).
fn rewrite_for_hook_with_extra_flags(
    original: &str,
    val: &Value,
    allow_windows_default: bool,
    extra_tkr_flags: &str,
) -> Option<String> {
    if uses_cli_hook_flags(val, allow_windows_default) {
        let base = hook_cli_flags(val);
        let flags = if extra_tkr_flags.is_empty() {
            base
        } else {
            format!("{base} {extra_tkr_flags}")
        };
        rewrite_command_with_tkr_flags(original, &flags)
    } else {
        rewrite_command_inner(original, &hook_env_prefix(val), extra_tkr_flags)
    }
}

/// Handles Cursor `beforeShellExecution` JSON (`command`) and prints
/// `permission: "allow"` with snake_case `updated_input.command` when a rewrite applies.
/// Why: Cursor's `beforeShellExecution` schema requires an explicit `permission` field.
fn handle_cursor(val: &Value) {
    let cmd = val.get("command").and_then(Value::as_str);

    if let Some(original) = cmd {
        if let Some(block) = guard_and_snapshot(original, val, "cursor") {
            let out = json!({
                "permission": "deny",
                "user_message": block.reason,
                "agent_message": block.reason
            });
            println!("{}", out);
            return;
        }
        if let Some(rewritten) = rewrite_for_hook(original, val, true) {
            let out = json!({
                "permission": "allow",
                "updated_input": {
                    "command": rewritten
                }
            });
            println!("{}", out);
            return;
        }
    }
    println!("{{\"permission\":\"allow\"}}");
}

/// Handles OpenAI Codex CLI `PreToolUse` JSON (`tool_input.command`) matching
/// `codex-rs/hooks/src/engine/output_parser.rs`: wraps `permissionDecision: "allow"`
/// and `updatedInput` inside `hookSpecificOutput` (preserving extra fields).
/// Why: Codex requires `permissionDecision: "allow"` paired with `updatedInput`
/// (omitting it fails closed or drops the rewrite); `{}` is pass-through.
fn handle_codex(val: &Value) {
    let Some(tool_input) = val.get("tool_input") else {
        println!("{{}}");
        return;
    };
    let cmd = tool_input.get("command").and_then(Value::as_str);

    if let Some(original) = cmd {
        if let Some(block) = guard_and_snapshot(original, val, "codex") {
            let out = json!({
                "hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": "deny",
                    "permissionDecisionReason": block.reason
                }
            });
            println!("{}", out);
            return;
        }
        if let Some(rewritten) = rewrite_for_hook(original, val, true) {
            let mut updated = tool_input.as_object().cloned().unwrap_or_default();
            updated.insert("command".to_string(), Value::String(rewritten));
            let out = json!({
                "hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": "allow",
                    "updatedInput": updated
                }
            });
            println!("{}", out);
            return;
        }
    }
    println!("{{}}");
}

/// Handles Gemini CLI `BeforeTool` JSON (`tool_input.command`).
/// Strictly prints valid JSON on `stdout` (any plain text breaks Gemini CLI's parser).
/// Why: Gemini CLI's `BeforeTool` schema requires a top-level `"decision"` field.
fn handle_gemini(val: &Value) {
    let cmd = val
        .get("tool_input")
        .and_then(|ti| ti.get("command"))
        .and_then(Value::as_str);

    if let Some(original) = cmd {
        if let Some(block) = guard_and_snapshot(original, val, "gemini") {
            let out = json!({
                "decision": "deny",
                "reason": block.reason
            });
            println!("{}", out);
            return;
        }
        if let Some(rewritten) = rewrite_for_hook(original, val, true) {
            let mut updated_input = val
                .get("tool_input")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            updated_input.insert("command".to_string(), Value::String(rewritten));
            let out = json!({
                "decision": "allow",
                "hookSpecificOutput": {
                    "tool_input": updated_input
                }
            });
            println!("{}", out);
            return;
        }
    }
    println!("{{\"decision\":\"allow\"}}");
}

/// Handles GitHub Copilot CLI `preToolUse` JSON where `toolArgs` arrives as a JSON string
/// (or object) containing `.command`, returning `modifiedArgs` without overriding
/// `permissionDecision` so Copilot CLI runs its own normal permission check.
fn handle_copilot(val: &Value) {
    let parsed_args: Option<Value> = match val.get("toolArgs") {
        Some(Value::String(s)) => serde_json::from_str(s).ok(),
        Some(v @ Value::Object(_)) => Some(v.clone()),
        _ => None,
    };
    let cmd = parsed_args
        .as_ref()
        .and_then(|obj| obj.get("command"))
        .and_then(Value::as_str);

    if let Some(original) = cmd {
        if let Some(block) = guard_and_snapshot(original, val, "copilot") {
            let out = json!({
                "permissionDecision": "deny",
                "permissionDecisionReason": block.reason
            });
            println!("{}", out);
            return;
        }
        if let Some(rewritten) = rewrite_for_hook(original, val, true) {
            let mut modified = parsed_args
                .and_then(|v| v.as_object().cloned())
                .unwrap_or_default();
            modified.insert("command".to_string(), Value::String(rewritten));
            // Omit `permissionDecision` so Copilot CLI applies `modifiedArgs` under its own policy.
            let out = json!({
                "modifiedArgs": modified
            });
            println!("{}", out);
            return;
        }
    }
    println!("{{}}");
}

/// Handles Cline CLI `PreToolUse` JSON. Cline's hook schema only supports
/// `cancel`/`errorMessage`/`contextModification` (no direct command overwrite),
/// so we allow execution and gently suggest the `tkr`-prefixed command when eligible.
fn handle_cline(val: &Value) {
    let cmd = val
        .get("preToolUse")
        .and_then(|p| p.get("parameters"))
        .and_then(|p| p.get("command"))
        .or_else(|| val.get("tool_input").and_then(|ti| ti.get("command")))
        .and_then(Value::as_str);

    if let Some(original) = cmd {
        if let Some(block) = guard_and_snapshot(original, val, "cline") {
            let out = json!({
                "cancel": true,
                "errorMessage": block.reason
            });
            println!("{}", out);
            return;
        }
        if let Some(rewritten) = rewrite_command(original) {
            let out = json!({
                "cancel": false,
                "contextModification": format!(
                    "Tip: prefer `{rewritten}` to reduce noisy command output while preserving errors and .raw recovery."
                )
            });
            println!("{}", out);
            return;
        }
    }
    println!("{{\"cancel\":false}}");
}

/// Handles OpenCode and Pi plugin `pre-tool` JSON (`{ command, session_id?, cwd? }`),
/// running snapshots, the retry breaker, optional guard checks, and command rewriting
/// in one subprocess call.
fn handle_plugin_pretool(val: &Value, tool_label: &str) {
    if let Some(original) = val.get("command").and_then(Value::as_str) {
        if let Some(block) = guard_and_snapshot(original, val, tool_label) {
            println!("{}", json!({ "block": true, "reason": block.reason }));
            return;
        }
        if let Some(rewritten) = rewrite_for_hook(original, val, true) {
            println!("{}", json!({ "command": rewritten }));
            return;
        }
    }
    println!("{{}}");
}

/// Extracts the working directory reported by a harness hook payload (falling back to cwd).
fn extract_hook_cwd(val: &Value) -> Option<std::path::PathBuf> {
    if let Some(s) = val
        .get("cwd")
        .or_else(|| {
            val.get("toolCall")
                .and_then(|tc| tc.get("args"))
                .and_then(|a| a.get("Cwd"))
        })
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        return Some(std::path::PathBuf::from(s));
    }
    if let Some(uri) = val
        .get("workspacePaths")
        .or_else(|| val.get("workspace_roots"))
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        let stripped = uri.strip_prefix("file://").unwrap_or(uri);
        return Some(std::path::PathBuf::from(stripped));
    }
    std::env::current_dir().ok()
}

/// Runs command guard checks and takes a shadow Git snapshot before mutating commands.
/// Always fails open on snapshot errors so a broken repo never stalls an agent.
fn guard_and_snapshot(
    original: &str,
    val: &Value,
    tool_label: &str,
) -> Option<crate::undo::BlockVerdict> {
    let sid = extract_safe_session_id(val);
    if let Some(block) = crate::undo::check_command_with_retry(original, sid) {
        return Some(block);
    }
    if crate::undo::should_snapshot_command(original)
        && let Some(cwd) = extract_hook_cwd(val)
    {
        let _ = crate::undo::take_snapshot(&cwd, original, tool_label, sid, "pre");
    }
    None
}

/// Loads per-repo learned rules from `~/.config/tokrim/learned/<repo>.md` once at `SessionStart`.
/// Prints `{}` (no tokens, no context mutation) when no rules file exists for this repo.
pub fn handle_session_start(target: &str, val: &Value) {
    let Some(text) = load_learned_rules_for_hook(val) else {
        if matches!(
            target,
            "antigravity" | "agy" | "claude" | "codex" | "gemini"
        ) {
            println!("{{}}");
        }
        return;
    };
    match target {
        "antigravity" | "agy" => {
            println!(
                "{}",
                json!({
                    "injectSteps": [{
                        "systemMessage": {
                            "systemMessage": text
                        }
                    }]
                })
            );
        }
        "claude" | "codex" | "gemini" => {
            println!(
                "{}",
                json!({
                    "hookSpecificOutput": {
                        "hookEventName": "SessionStart",
                        "additionalContext": text
                    }
                })
            );
        }
        "opencode" | "pi" | "plain" => {
            print!("{text}");
        }
        _ => {
            println!("{{}}");
        }
    }
}

/// Reads pure Markdown learned rules for the repo containing `val`'s cwd/workspace, if present.
pub fn load_learned_rules_for_hook(val: &Value) -> Option<String> {
    let store_dir = crate::learn::learned_store_dir()?;
    let cwd = extract_hook_cwd(val)?;
    let repo_root = crate::undo::find_git_root(&cwd).unwrap_or(cwd);
    let path = crate::learn::repo_rules_path(&store_dir, &repo_root);
    let raw = std::fs::read_to_string(path).ok()?;
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Rewrites a bare (or `rtk`-prefixed) command—or individual segments of an unquoted
/// `&&` / `;` command chain—to `tkr ...` only when safe and allowlisted.
/// Leaves pipes (`|`, `||`), redirects (`>`, `<`), background `&`, newlines, and other tools untouched.
pub fn rewrite_command(cmd: &str) -> Option<String> {
    rewrite_command_with_env(cmd, "")
}

/// Same as [`rewrite_command`], with `env_prefix` (`"KEY=VAL "`) in front of each `tkr` call.
/// Before the whole chain, the variables would only reach its first command.
fn rewrite_command_with_env(cmd: &str, env_prefix: &str) -> Option<String> {
    rewrite_command_inner(cmd, env_prefix, "")
}

/// Same as [`rewrite_command`], injecting `tkr_flags` (`"--hook --session ..."`) after `tkr`
/// instead of a POSIX `KEY=VAL` prefix (safe for Windows PowerShell).
fn rewrite_command_with_tkr_flags(cmd: &str, tkr_flags: &str) -> Option<String> {
    rewrite_command_inner(cmd, "", tkr_flags)
}

fn rewrite_command_inner(cmd: &str, env_prefix: &str, tkr_flags: &str) -> Option<String> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return None;
    }

    let segments = lexer::split_rewrite_chains(trimmed)?;
    if segments.len() == 1 {
        let (seg, _, rewritable) = segments[0];
        if !rewritable {
            return None;
        }
        return rewrite_single_command(seg, tkr_flags).map(|r| format!("{env_prefix}{r}"));
    }

    let mut out = String::with_capacity(trimmed.len() + 16);
    let mut changed = false;
    for (seg, sep, rewritable) in segments {
        let seg_trimmed = seg.trim();
        if seg_trimmed.is_empty() || !rewritable {
            out.push_str(seg);
            out.push_str(sep);
            continue;
        }
        let leading = &seg[..seg.len() - seg.trim_start().len()];
        let trailing = &seg[seg.trim_end().len()..];
        out.push_str(leading);
        if let Some(rewritten) = rewrite_single_command(seg_trimmed, tkr_flags) {
            out.push_str(env_prefix);
            out.push_str(&rewritten);
            changed = true;
        } else {
            out.push_str(seg_trimmed);
        }
        out.push_str(trailing);
        out.push_str(sep);
    }

    if changed { Some(out) } else { None }
}

/// Rewrites a single shell command (no unquoted chaining operators) to `tkr ...`
/// when it matches an allowlisted read-only/compactable tool invocation.
fn rewrite_single_command(trimmed: &str, tkr_flags: &str) -> Option<String> {
    if trimmed.is_empty() {
        return None;
    }

    let tokens: Vec<String> = lexer::tokenize_words(trimmed)?;
    // Skip leading `KEY=VAL` env assignments (never rewrite if `TOKRIM_BYPASS=1` is set).
    let mut env_end = 0usize;
    for tok in &tokens {
        if let Some((k, v)) = tok.split_once('=')
            && !k.is_empty()
            && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && !k.as_bytes()[0].is_ascii_digit()
        {
            if k == "TOKRIM_BYPASS" && v == "1" {
                return None;
            }
            env_end += 1;
        } else {
            break;
        }
    }
    let env_tokens = &tokens[..env_end];
    // Strip harmless fd-merge tokens (`2>&1`, `1>&2`) and stderr discard (`2>/dev/null`)
    // before tool allowlist/bypass checks; the original text is preserved verbatim.
    let cmd_tokens: Vec<String> = tokens[env_end..]
        .iter()
        .filter(|t| !matches!(t.as_str(), "2>&1" | "1>&2" | "2>/dev/null"))
        .cloned()
        .collect();
    let first = cmd_tokens.first()?.as_str();

    // Never touch commands already prefixed with `tkr` (including path/Windows `.exe` forms).
    let first_base = first.rsplit(['/', '\\']).next().unwrap_or(first);
    let first_name = first_base.strip_suffix(".exe").unwrap_or(first_base);
    if first_name.eq_ignore_ascii_case("tkr") {
        return None;
    }

    // If `rtk`'s hook ran first and turned `gh`/`curl`/`wget` into `rtk gh ...`,
    // strip `rtk ` so `tkr` handles GitHub & HTTP regardless of hook execution order.
    let (tool_str, tool_args) = if first_name.eq_ignore_ascii_case("rtk") && cmd_tokens.len() >= 2 {
        (cmd_tokens[1].as_str(), &cmd_tokens[2..])
    } else {
        (first, &cmd_tokens[1..])
    };

    let tool = TargetTool::from_name(tool_str);

    if tool == TargetTool::Unknown {
        // Allow `python` / `python3 [-u|-B] -m <pytest|mypy|ruff|unittest>` without
        // claiming generic `python` scripts in `PRIMARY_BINARIES`.
        if let Some((py_mod, mod_args)) = router::python_module_invocation(tool_str, tool_args) {
            if router::python_module_should_bypass(py_mod.module, mod_args) {
                return None;
            }
        } else {
            let skip_flag = tool_args
                .iter()
                .any(|a| matches!(a.as_str(), "--help" | "-h" | "--version" | "-V"));
            if skip_flag {
                return None;
            }
            let cwd = std::env::current_dir().ok();
            let active = crate::filters::load_active_filters(cwd.as_deref());
            let cmd_line = if tool_args.is_empty() {
                tool_str.to_string()
            } else {
                format!("{tool_str} {}", tool_args.join(" "))
            };
            if !active.iter().any(|f| f.matches(&cmd_line)) {
                return None;
            }
        }
    } else if router::should_bypass(tool, tool_args) {
        return None;
    }

    let tkr_head = if tkr_flags.is_empty() {
        "tkr".to_string()
    } else {
        format!("tkr {tkr_flags}")
    };

    if env_end > 0 {
        let mut prefix_end = 0usize;
        let mut rem = trimmed;
        for _ in env_tokens {
            let trimmed_rem = rem.trim_start();
            let ws_skipped = rem.len() - trimmed_rem.len();
            let tok_len = lexer::first_shell_word_len(trimmed_rem)?;
            prefix_end += ws_skipped + tok_len;
            rem = &trimmed_rem[tok_len..];
        }
        let env_prefix = trimmed[..prefix_end].trim_end();
        let after_env = trimmed[prefix_end..].trim_start();
        let rest = if first_name.eq_ignore_ascii_case("rtk") {
            let tok_len = lexer::first_shell_word_len(after_env)?;
            after_env[tok_len..].trim_start()
        } else {
            after_env
        };
        return Some(format!("{env_prefix} {tkr_head} {rest}"));
    }

    let rest = if first_name.eq_ignore_ascii_case("rtk") {
        trimmed
            .strip_prefix(first)
            .or_else(|| {
                let mut quote_iter = trimmed.char_indices();
                let q = quote_iter.next()?.1;
                if q != '"' && q != '\'' {
                    return None;
                }
                let end = trimmed[1..].find(q)? + 2;
                Some(&trimmed[end..])
            })?
            .trim_start()
    } else {
        trimmed
    };
    Some(format!("{tkr_head} {rest}"))
}
