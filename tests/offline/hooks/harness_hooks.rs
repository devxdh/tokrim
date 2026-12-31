use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

use crate::common::temp_dir as temp_home;
use serde_json::Value;
use tokrim::init::{AgentTarget, InitOutcome, apply_hook, remove_hook};
use tokrim::spill::est_token_weight;
use tokrim::transformer::normalize_diag_signature;

fn run_hook_bin(target: &str, input: &str) -> (i32, String) {
    let bin = env!("CARGO_BIN_EXE_tkr");
    let mut child = Command::new(bin)
        .args(["hook", target])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn gemini_cli_hook_rewrites_and_installs_cleanly() {
    let (code, stdout) = run_hook_bin(
        "gemini",
        r#"{"tool_name":"run_shell_command","tool_input":{"command":"git status"}}"#,
    );
    assert_eq!(code, 0);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["decision"], "allow");
    let expected_gemini = if cfg!(windows) {
        "tkr --hook git status"
    } else {
        "TOKRIM_HOOK=1 tkr git status"
    };
    assert_eq!(
        val["hookSpecificOutput"]["tool_input"]["command"],
        expected_gemini
    );

    let (code_bad, bad_out) = run_hook_bin("gemini", "not json");
    assert_eq!(code_bad, 0);
    assert_eq!(bad_out.trim(), r#"{"decision":"allow"}"#);

    let home = temp_home("gemini");
    // Antigravity-only dir must not falsely trigger Gemini CLI auto-detection.
    fs::create_dir_all(home.join(".gemini/config/plugins/tokrim")).unwrap();
    assert!(!AgentTarget::GeminiCli.is_detected(&home));

    assert!(matches!(
        apply_hook(&home, AgentTarget::GeminiCli, false).unwrap(),
        InitOutcome::Created(_)
    ));
    assert!(AgentTarget::GeminiCli.is_detected(&home));
    assert!(matches!(
        apply_hook(&home, AgentTarget::GeminiCli, false).unwrap(),
        InitOutcome::AlreadyPresent(_)
    ));
    assert!(matches!(
        remove_hook(&home, AgentTarget::GeminiCli, false).unwrap(),
        InitOutcome::Removed(_)
    ));
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn copilot_hook_parses_stringified_tool_args_and_installs() {
    let (code, stdout) = run_hook_bin(
        "copilot",
        r#"{"toolName":"bash","toolArgs":"{\"command\":\"cargo test --locked\"}"}"#,
    );
    assert_eq!(code, 0);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    // Copilot CLI applies `modifiedArgs` under its own permission policy when omitted.
    assert!(val.get("permissionDecision").is_none(), "{val}");
    let expected_copilot = if cfg!(windows) {
        "tkr --hook cargo test --locked"
    } else {
        "TOKRIM_HOOK=1 tkr cargo test --locked"
    };
    assert_eq!(val["modifiedArgs"]["command"], expected_copilot);

    let home = temp_home("copilot");
    assert!(matches!(
        apply_hook(&home, AgentTarget::Copilot, false).unwrap(),
        InitOutcome::Created(_)
    ));
    assert!(matches!(
        apply_hook(&home, AgentTarget::Copilot, false).unwrap(),
        InitOutcome::AlreadyPresent(_)
    ));
    assert!(matches!(
        remove_hook(&home, AgentTarget::Copilot, false).unwrap(),
        InitOutcome::Removed(_)
    ));
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn openclaw_plugin_installs_manifest_and_removes_cleanly() {
    let home = temp_home("openclaw");
    assert!(matches!(
        apply_hook(&home, AgentTarget::OpenClaw, false).unwrap(),
        InitOutcome::Created(_)
    ));
    // Hook-only plugin installs must still be detected by `tkr init --upgrade-existing`.
    assert!(tokrim::init::is_target_tokrim_configured(
        &home,
        AgentTarget::OpenClaw
    ));
    let plugin_dir = home.join(".openclaw/extensions/tokrim");
    assert!(plugin_dir.join("openclaw.plugin.json").is_file());
    let index = fs::read_to_string(plugin_dir.join("index.ts")).unwrap();
    assert!(index.contains("before_tool_call"));
    assert!(matches!(
        apply_hook(&home, AgentTarget::OpenClaw, false).unwrap(),
        InitOutcome::AlreadyPresent(_)
    ));
    assert!(matches!(
        remove_hook(&home, AgentTarget::OpenClaw, false).unwrap(),
        InitOutcome::Removed(_)
    ));
    assert!(!plugin_dir.exists());
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn cline_hook_suggests_tkr_and_respects_user_scripts() {
    let (code, stdout) = run_hook_bin(
        "cline",
        r#"{"preToolUse":{"parameters":{"command":"git log -n 20"}}}"#,
    );
    assert_eq!(code, 0);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["cancel"], false);
    assert!(
        val["contextModification"]
            .as_str()
            .unwrap()
            .contains("tkr git log -n 20")
    );

    let home = temp_home("cline");
    let hook_path = home.join(".cline/hooks/PreToolUse");
    fs::create_dir_all(hook_path.parent().unwrap()).unwrap();
    fs::write(&hook_path, "#!/bin/sh\necho user-owned\n").unwrap();
    // Never overwrite or remove a user-owned hook script.
    assert!(matches!(
        apply_hook(&home, AgentTarget::Cline, false).unwrap(),
        InitOutcome::AlreadyPresent(_)
    ));
    assert!(matches!(
        remove_hook(&home, AgentTarget::Cline, false).unwrap(),
        InitOutcome::AlreadyPresent(_)
    ));
    // A user-owned Cline hook script must not be mistaken for a tokrim install.
    assert!(!tokrim::init::is_target_tokrim_configured(
        &home,
        AgentTarget::Cline
    ));
    assert!(hook_path.exists());
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn token_weight_and_diag_signature_normalization() {
    assert_eq!(est_token_weight(b""), 0);
    let prose = b"this is simple plain english prose text";
    let dense = b"{\"a\":1,\"b\":[2,3,4],\"c\":{\"d\":\"e\"}}";
    assert!(est_token_weight(dense) > est_token_weight(prose));

    let norm = normalize_diag_signature("panic at 0x7fff1234abcd after 1.45s (23ms) — ok");
    assert_eq!(norm, "panic at 0xADDR after <dur> (<dur>) — ok");

    // Verify cargo warning dedup uses signature normalization end-to-end.
    use tokrim::transformer::{TransformContext, Transformer, cargo::CargoTransformer};
    let raw_cargo = "warning: leak at 0x7fff1111aaaa in 12ms\n  --> src/lib.rs:1:1\n\
                     warning: leak at 0x7fff2222bbbb in 99ms\n  --> src/lib.rs:1:1\n";
    let ctx = TransformContext {
        tool: "cargo",
        args: &["build".to_string()],
    };
    let res = String::from_utf8(
        CargoTransformer
            .transform(raw_cargo.as_bytes(), &ctx)
            .output,
    )
    .unwrap();
    assert!(res.contains("(x2)"), "expected (x2) dedup, got:\n{res}");

    // Verify decode_console_bytes preserves valid UTF-8 cleanly.
    assert_eq!(
        tokrim::runner::decode_console_bytes("ok — café".as_bytes()),
        "ok — café"
    );
}

#[test]
fn claude_hook_keeps_the_other_tool_input_fields() {
    let (code, stdout) = run_hook_bin(
        "claude",
        r#"{"session_id":"abc","tool_name":"Bash","tool_input":{"command":"cargo test","description":"Run tests","timeout":600000,"run_in_background":true}}"#,
    );
    assert_eq!(code, 0);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(
        val["hookSpecificOutput"]["updatedInput"],
        serde_json::json!({
            "command": "TOKRIM_HOOK=1 TOKRIM_SESSION_ID=abc tkr cargo test",
            "description": "Run tests",
            "timeout": 600_000,
            "run_in_background": true
        })
    );
}

#[test]
fn claude_hook_marks_every_tkr_call_in_a_chain() {
    let rewritten = |input: &str| {
        let (code, stdout) = run_hook_bin("claude", input);
        assert_eq!(code, 0);
        let val: Value = serde_json::from_str(&stdout).unwrap();
        val["hookSpecificOutput"]["updatedInput"]["command"]
            .as_str()
            .unwrap()
            .to_string()
    };

    assert_eq!(
        rewritten(
            r#"{"session_id":"abc","tool_input":{"command":"cd src && git status; RUST_LOG=debug cargo test"}}"#
        ),
        "cd src && TOKRIM_HOOK=1 TOKRIM_SESSION_ID=abc tkr git status; \
         TOKRIM_HOOK=1 TOKRIM_SESSION_ID=abc RUST_LOG=debug tkr cargo test"
    );
    // Without a usable session ID, the calls are still marked.
    assert_eq!(
        rewritten(r#"{"session_id":"a b","tool_input":{"command":"git status"}}"#),
        "TOKRIM_HOOK=1 tkr git status"
    );
}

#[test]
fn file_stdout_is_compacted_only_for_calls_from_the_hook() {
    let dir = temp_home("file-stdout");
    let init = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(init.success());
    fs::write(dir.join("untracked.txt"), "x").unwrap();

    let git_status_to_file = |from_hook: bool| {
        let out_path = dir.join("status.out");
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_tkr"));
        cmd.args(["git", "status"])
            .current_dir(&dir)
            .env("LC_ALL", "C")
            .env("HOME", &dir)
            .env("TOKRIM_SPILL_DIR", dir.join("spill"))
            .env("TOKRIM_NO_UPDATE_CHECK", "1")
            .env_remove("TOKRIM_BYPASS")
            .env_remove("TOKRIM_HOOK")
            .stdout(fs::File::create(&out_path).unwrap());
        if from_hook {
            cmd.env("TOKRIM_HOOK", "1");
        }
        assert!(cmd.status().unwrap().success());
        fs::read_to_string(&out_path).unwrap()
    };

    // `tkr git status > file`: the saved data stays as git wrote it.
    let redirected = git_status_to_file(false);
    assert!(redirected.contains("(use \"git add"), "{redirected}");

    // Claude Code captures Bash output in a file, which is not a user redirect.
    let captured = git_status_to_file(true);
    assert!(captured.contains("untracked.txt"), "{captured}");
    assert!(!captured.contains("(use \"git add"), "{captured}");

    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn hook_marker_does_not_reach_the_wrapped_command() {
    // A script run by the wrapped command may call `tkr ... > file` itself.
    let out = Command::new(env!("CARGO_BIN_EXE_tkr"))
        .args([
            "git",
            "-c",
            "alias.marker=!echo \"[$TOKRIM_HOOK]\"",
            "marker",
        ])
        .env("TOKRIM_HOOK", "1")
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "[]");
}

#[test]
fn antigravity_hook_binds_conversation_id_and_skips_tiny_noops() {
    let (code, stdout) = run_hook_bin(
        "antigravity",
        r#"{"conversationId":"conv-42","toolCall":{"name":"run_command","args":{"CommandLine":"cargo test --locked 2>&1"}}}"#,
    );
    assert_eq!(code, 0);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["decision"], "allow");
    let expected_agy = if cfg!(windows) {
        "tkr --hook --session conv-42 --max-bytes 9216 cargo test --locked 2>&1"
    } else {
        "TOKRIM_HOOK=1 TOKRIM_SESSION_ID=conv-42 tkr --max-bytes 9216 cargo test --locked 2>&1"
    };
    assert_eq!(val["overwrite"]["CommandLine"], expected_agy);

    // Explicit PowerShell shell payloads always emit cross-platform `--hook` flags even on Unix.
    let (code_ps, stdout_ps) = run_hook_bin(
        "antigravity",
        r#"{"conversationId":"conv-42","toolCall":{"name":"run_command","args":{"Shell":"powershell","CommandLine":"dotnet build --nologo -v q \"-clp:ErrorsOnly;Summary\" --no-restore"}}}"#,
    );
    assert_eq!(code_ps, 0);
    let val_ps: Value = serde_json::from_str(&stdout_ps).unwrap();
    assert_eq!(
        val_ps["overwrite"]["CommandLine"],
        r#"tkr --hook --session conv-42 --max-bytes 9216 dotnet build --nologo -v q "-clp:ErrorsOnly;Summary" --no-restore"#
    );

    // Narrow single-test `python3 -m pytest` also skips overwrite on Antigravity.
    let (code_py, stdout_py) = run_hook_bin(
        "antigravity",
        r#"{"conversationId":"conv-42","toolCall":{"name":"run_command","args":{"CommandLine":"python3 -m pytest tests/test_auth.py::test_login"}}}"#,
    );
    assert_eq!(code_py, 0);
    let val_py: Value = serde_json::from_str(&stdout_py).unwrap();
    assert_eq!(val_py["decision"], "allow");
    assert!(val_py.get("overwrite").is_none());

    // Bounded short `git log -n 1..5` and narrow `gh pr view --json` skip overwrite on Antigravity.
    for tiny_cmd in [
        "git log -n 3",
        "git log -1",
        "gh pr view 42 --json state,title",
        "gh issue view 7 --json url",
    ] {
        let payload = format!(
            r#"{{"conversationId":"conv-42","toolCall":{{"name":"run_command","args":{{"CommandLine":"{tiny_cmd}"}}}}}}"#
        );
        let (c, out) = run_hook_bin("antigravity", &payload);
        assert_eq!(c, 0);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["decision"], "allow");
        assert!(
            v.get("overwrite").is_none(),
            "expected noop skip for {tiny_cmd}, got {v}"
        );
    }

    // Larger `git log -n 20`, patch logs, and heavy `gh pr view --json body` MUST still rewrite.
    for rewrite_cmd in [
        "git log -n 20",
        "git log -n 3 -p",
        "gh pr view 42 --json body",
        "gh pr view 42 --json state,title,url",
    ] {
        let payload = format!(
            r#"{{"conversationId":"conv-42","toolCall":{{"name":"run_command","args":{{"CommandLine":"{rewrite_cmd}"}}}}}}"#
        );
        let (c, out) = run_hook_bin("antigravity", &payload);
        assert_eq!(c, 0);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert!(
            v.get("overwrite").is_some(),
            "expected rewrite for {rewrite_cmd}, got {v}"
        );
    }

    // Ultra-short low-yield commands skip overwrite so Antigravity's ~18-token notice isn't added.
    let (code2, stdout2) = run_hook_bin(
        "antigravity",
        r#"{"conversationId":"conv-42","toolCall":{"name":"run_command","args":{"CommandLine":"git branch"}}}"#,
    );
    assert_eq!(code2, 0);
    let val2: Value = serde_json::from_str(&stdout2).unwrap();
    assert_eq!(val2["decision"], "allow");
    assert!(val2.get("overwrite").is_none());

    // Narrow single-test cargo invocations also skip overwrite on Antigravity.
    let (code3, stdout3) = run_hook_bin(
        "antigravity",
        r#"{"conversationId":"conv-42","toolCall":{"name":"run_command","args":{"CommandLine":"cargo test --locked --test offline my_specific_test"}}}"#,
    );
    assert_eq!(code3, 0);
    let val3: Value = serde_json::from_str(&stdout3).unwrap();
    assert_eq!(val3["decision"], "allow");
    assert!(val3.get("overwrite").is_none());
}

#[test]
fn claude_powershell_hook_uses_cross_platform_flags_and_cli_hook_flag_works() {
    let (code, stdout) = run_hook_bin(
        "claude",
        r#"{"tool_name":"PowerShell","session_id":"ps-9","tool_input":{"command":"cargo test --locked","timeout":60000}}"#,
    );
    assert_eq!(code, 0);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(
        val["hookSpecificOutput"]["updatedInput"]["command"],
        "tkr --hook --session ps-9 cargo test --locked"
    );
    assert_eq!(val["hookSpecificOutput"]["updatedInput"]["timeout"], 60000);

    // Verify `tkr --hook --session ...` actually bypasses the regular-file stdout guard.
    let dir = temp_home("cli-hook-flag");
    assert!(
        Command::new("git")
            .args(["init", "-q"])
            .current_dir(&dir)
            .status()
            .unwrap()
            .success()
    );
    fs::write(dir.join("untracked.txt"), "x").unwrap();
    let out_path = dir.join("out.txt");
    let status = Command::new(env!("CARGO_BIN_EXE_tkr"))
        .args(["--hook", "--session", "ps-9", "git", "status"])
        .current_dir(&dir)
        .env("LC_ALL", "C")
        .env("HOME", &dir)
        .env("TOKRIM_SPILL_DIR", dir.join("spill"))
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .env_remove("TOKRIM_BYPASS")
        .env_remove("TOKRIM_HOOK")
        .stdout(fs::File::create(&out_path).unwrap())
        .status()
        .unwrap();
    assert!(status.success());
    let out_str = fs::read_to_string(&out_path).unwrap();
    assert!(out_str.contains("untracked.txt"), "{out_str}");
    assert!(!out_str.contains("(use \"git add"), "{out_str}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn claude_hook_only_approves_commands_the_user_allowed() {
    let home = temp_home("claude-perm");
    fs::create_dir_all(home.join(".claude")).unwrap();
    fs::write(
        home.join(".claude").join("settings.json"),
        r#"{"permissions":{"allow":["Bash(git status)"],"ask":["Bash(gh api:*)"]}}"#,
    )
    .unwrap();

    let hook_output = |command: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_tkr"))
            .args(["hook", "claude"])
            .env("HOME", &home)
            .current_dir(&home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input =
            serde_json::json!({ "tool_name": "Bash", "tool_input": { "command": command } });
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(input.to_string().as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        let val: Value = serde_json::from_slice(&out.stdout).unwrap();
        val["hookSpecificOutput"].clone()
    };

    // No matching rule: rewrite, but leave the decision to Claude Code.
    for command in ["make deploy", "git status && make deploy"] {
        let out = hook_output(command);
        assert_eq!(out["hookEventName"], "PreToolUse", "{command}: {out}");
        assert!(
            out["updatedInput"]["command"]
                .as_str()
                .unwrap()
                .contains("tkr make deploy")
        );
        assert!(out.get("permissionDecision").is_none(), "{command}: {out}");
    }
    assert_eq!(hook_output("git status")["permissionDecision"], "allow");
    assert_eq!(
        hook_output("gh api repos/devxdh/tokrim")["permissionDecision"],
        "ask"
    );

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn claude_hook_ignores_monitor_tool() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tkr"))
        .args(["hook", "claude"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let input = serde_json::json!({
        "tool_name": "Monitor",
        "tool_input": { "command": "git log -n 10" }
    });
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(input.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert!(
        out.stdout.is_empty(),
        "Monitor tool should not be rewritten"
    );
}
