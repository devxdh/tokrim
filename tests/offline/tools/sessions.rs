//! Offline tests for `tkr session list|resume`, `tkr handoff`, and `tkr xray`.

use std::fs;
use std::process::Command;

use serde_json::{Value, json};
use tokrim::sessions::{
    build_handoff_brief, discover_all_sessions, format_display_dir, format_human_time,
    load_session_transcript, parse_budget_bytes, resolve_session_by_id,
};
use tokrim::xray::{build_xray_report, render_xray_svg};

#[test]
fn human_timestamps_and_display_dirs_format_cleanly() {
    let now = 1_767_225_600i64; // 2026-01-01 00:00:00 UTC
    assert_eq!(format_human_time(now - 10, now), "just now");
    assert_eq!(format_human_time(now - 300, now), "5m ago");
    assert_eq!(format_human_time(now - 7_200, now), "2h ago");
    assert_eq!(format_human_time(now - 90_000, now), "yesterday");
    assert_eq!(format_human_time(now - 4 * 86_400, now), "4d ago");
    assert_eq!(format_human_time(0, now), "unknown");

    let home = std::path::Path::new("/home/dev");
    assert_eq!(
        format_display_dir("/home/dev/projects/tokrim", Some(home), 40),
        "~/projects/tokrim"
    );
    let long = format_display_dir(
        "/home/dev/a/very/long/nested/directory/project",
        Some(home),
        24,
    );
    assert!(long.starts_with("..."), "{long}");
    assert!(long.chars().count() <= 24, "{long}");

    assert_eq!(parse_budget_bytes("4k"), Some(16_000));
    assert_eq!(parse_budget_bytes("8K"), Some(32_000));
    assert_eq!(parse_budget_bytes("2048"), Some(2048));
    assert_eq!(parse_budget_bytes("100"), None);
    assert_eq!(parse_budget_bytes("0k"), None);
}

#[test]
fn discovers_sessions_across_harnesses_and_builds_redacted_handoff() {
    let home = std::env::temp_dir().join(format!("tkr-sessions-test-{:016x}", fastrand::u64(..)));
    let claude_dir = home.join(".claude/projects/-home-dev-app");
    let codex_dir = home.join(".codex/sessions/2026/12/30");
    let agy_dir = home.join(
        ".gemini/antigravity-cli/brain/11112222-3333-4444-5555-666677778888/.system_generated/logs",
    );
    let copilot_dir = home.join(".copilot/session-state/cp-9999aaaa");
    fs::create_dir_all(&claude_dir).unwrap();
    fs::create_dir_all(&codex_dir).unwrap();
    fs::create_dir_all(&agy_dir).unwrap();
    fs::create_dir_all(&copilot_dir).unwrap();

    // 1. Claude Code JSONL with secret & edit error
    let claude_file = claude_dir.join("abcdef12-3456-7890-abcd-ef1234567890.jsonl");
    let claude_lines = [
        json!({
            "type": "user",
            "cwd": "/home/dev/app",
            "gitBranch": "feat/auth",
            "timestamp": "2026-12-30T10:00:00Z",
            "message": { "content": "Fix token refresh bug using ghp_abcdefghijklmnopqrstuvwxyz123456" }
        })
        .to_string(),
        json!({
            "type": "assistant",
            "cwd": "/home/dev/app",
            "timestamp": "2026-12-30T10:05:00Z",
            "message": {
                "content": [
                    { "type": "text", "text": "Checking src/auth.rs now." },
                    { "type": "tool_use", "name": "Edit", "input": { "file_path": "/home/dev/app/src/auth.rs" } },
                    { "type": "tool_use", "name": "Bash", "input": { "command": "cargo test auth" } }
                ]
            }
        })
        .to_string(),
        json!({
            "type": "user",
            "cwd": "/home/dev/app",
            "timestamp": "2026-12-30T10:06:00Z",
            "message": {
                "content": [
                    { "type": "tool_result", "is_error": true, "content": "error[E0308]: mismatched types" }
                ]
            }
        })
        .to_string(),
    ];
    fs::write(&claude_file, claude_lines.join("\n")).unwrap();

    // 2. Codex CLI JSONL
    let codex_file = codex_dir.join("rollout-2026-12-30T11-00-00-0194e8ab.jsonl");
    let codex_lines = [
        json!({
            "type": "session_meta",
            "timestamp": "2026-12-30T11:00:00Z",
            "payload": { "id": "0194e8ab-dead-beef", "cwd": "/home/dev/memflush" }
        })
        .to_string(),
        json!({
            "timestamp": "2026-12-30T11:01:00Z",
            "role": "user",
            "content": "Add responses api passthrough"
        })
        .to_string(),
    ];
    fs::write(&codex_file, codex_lines.join("\n")).unwrap();

    // 3. Antigravity JSONL fallback (no DB needed)
    let agy_file = agy_dir.join("transcript.jsonl");
    let agy_lines = [
        json!({
            "type": "USER_INPUT",
            "content": "<USER_REQUEST>\nAudit edit rescue behavior\n</USER_REQUEST>"
        })
        .to_string(),
        json!({
            "status": "ERROR",
            "error": "no edits were applied: target content not found in the file"
        })
        .to_string(),
        json!({
            "type": "PLANNER_RESPONSE",
            "content": "Reading the file region.",
            "tool_calls": [
                { "name": "read_file", "args": { "Path": "\"/home/dev/tokrim/src/lib.rs\"" } }
            ]
        })
        .to_string(),
    ];
    fs::write(&agy_file, agy_lines.join("\n")).unwrap();

    // 4. Copilot CLI session
    fs::write(
        copilot_dir.join("workspace.yaml"),
        "cwd: /home/dev/api\ntitle: Fix oauth flake\n",
    )
    .unwrap();
    fs::write(
        copilot_dir.join("events.jsonl"),
        json!({ "role": "user", "content": "Fix oauth flake" }).to_string(),
    )
    .unwrap();

    let all = discover_all_sessions(&home, None);
    let agents: Vec<&str> = all.iter().map(|s| s.agent.as_str()).collect();
    assert!(agents.contains(&"claude"), "{agents:?}");
    assert!(agents.contains(&"codex"), "{agents:?}");
    assert!(agents.contains(&"agy"), "{agents:?}");
    assert!(agents.contains(&"copilot"), "{agents:?}");

    // Unique prefix resolution
    let claude = resolve_session_by_id(&all, "abcdef12").expect("resolve claude prefix");
    assert_eq!(claude.agent, "claude");
    assert_eq!(claude.directory, "/home/dev/app");
    assert!(resolve_session_by_id(&all, "nonexistent").is_err());

    // Build redacted handoff brief
    let tr = load_session_transcript(claude);
    let brief = build_handoff_brief(
        claude,
        &tr,
        Some(std::path::Path::new("/home/dev")),
        1_767_225_600,
        16_000,
        Some("codex"),
    );
    assert!(brief.contains("`claude`"), "{brief}");
    assert!(brief.contains("`codex`"), "{brief}");
    assert!(brief.contains("~/app"), "{brief}");
    assert!(brief.contains("feat/auth"), "{brief}");
    assert!(brief.contains("src/auth.rs"), "{brief}");
    assert!(brief.contains("cargo test auth"), "{brief}");
    assert!(brief.contains("mismatched types"), "{brief}");
    assert!(
        brief.contains("[REDACTED:GITHUB_TOKEN]"),
        "handoff must redact secrets:\n{brief}"
    );
    assert!(!brief.contains("ghp_abcd"));

    // X-ray counts edit mismatch -> read_file recovery across sessions + emits valid SVG
    let xr = build_xray_report(&home, 3650, None);
    assert_eq!(xr.total_sessions, 4);
    assert_eq!(xr.edit_mismatches, 1);
    assert_eq!(xr.edit_mismatch_followed_by_read, 1);
    let svg = render_xray_svg(&xr);
    assert!(
        svg.starts_with("<svg ") && svg.contains("tkr xray"),
        "{svg}"
    );

    // CLI smoke against isolated HOME (`tkr session list --json` & `tkr handoff --write`)
    let bin = env!("CARGO_BIN_EXE_tkr");
    let list_out = Command::new(bin)
        .args(["session", "list", "--json"])
        .env("HOME", &home)
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    assert!(list_out.status.success(), "{list_out:?}");
    let list_json: Value = serde_json::from_slice(&list_out.stdout).unwrap();
    assert_eq!(list_json.as_array().unwrap().len(), 4);

    let handoff_file = home.join("HANDOFF.md");
    let ho_out = Command::new(bin)
        .args([
            "handoff",
            "0194e8ab",
            "--to",
            "claude",
            "--write",
            handoff_file.to_str().unwrap(),
        ])
        .env("HOME", &home)
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    assert!(ho_out.status.success(), "{ho_out:?}");
    let written = fs::read_to_string(&handoff_file).unwrap();
    assert!(
        written.contains("Add responses api passthrough"),
        "{written}"
    );

    let _ = fs::remove_dir_all(&home);
}
