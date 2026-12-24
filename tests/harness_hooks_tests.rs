use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::Value;
use tokrim::init::{AgentTarget, InitOutcome, apply_hook, remove_hook};
use tokrim::spill::est_token_weight;
use tokrim::transformer::normalize_diag_signature;

fn temp_home(label: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("tokrim-harness-{label}-{:016x}", fastrand::u64(..)));
    fs::create_dir_all(&dir).unwrap();
    dir
}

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
    assert_eq!(
        val["hookSpecificOutput"]["tool_input"]["command"],
        "tkr git status"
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
    assert_eq!(val["permissionDecision"], "allow");
    assert_eq!(val["modifiedArgs"]["command"], "tkr cargo test --locked");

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
