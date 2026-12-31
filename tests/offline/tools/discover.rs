//! Offline tests for `tkr discover`.

use std::fs;

use tokrim::discover::scan_session_files;

#[test]
fn discover_counts_wrapped_missed_and_non_compactable_commands() {
    let dir =
        std::env::temp_dir().join(format!("tokrim-phase4-discover-{:016x}", fastrand::u64(..)));
    fs::create_dir_all(&dir).unwrap();
    let log = dir.join("session.jsonl");
    let lines = [
        r#"{"name":"Bash","input":{"command":"tkr git status"}}"#,
        r#"{"name":"Bash","input":{"command":"cargo test --locked"}}"#,
        r#"{"name":"Bash","input":{"command":"cargo test"}}"#,
        r#"{"name":"run_command","args":{"CommandLine":"gh pr list --limit 10"}}"#,
        r#"{"name":"Bash","input":{"command":"git commit -m \"unrelated\""}}"#,
    ];
    fs::write(&log, lines.join("\n")).unwrap();

    let report = scan_session_files(&[log], 10);
    assert_eq!(report.files_scanned, 1);
    assert_eq!(report.total_commands, 5);
    assert_eq!(report.already_wrapped, 1);
    assert_eq!(report.missed_total, 3);
    assert_eq!(report.top_missed[0], ("cargo test".to_string(), 2));
    assert_eq!(report.top_missed[1], ("gh pr".to_string(), 1));

    // Antigravity hook-rewritten calls count as already_wrapped, and chains report the rewritten segment.
    let agy_log = dir.join("agy.jsonl");
    let agy_lines = [
        serde_json::json!({
            "type": "PLANNER_RESPONSE",
            "tool_calls": [
                {"name": "run_command", "args": {"CommandLine": "cargo test --locked"}},
                {"name": "run_command", "args": {"CommandLine": "git checkout main && git status"}}
            ]
        })
        .to_string(),
        serde_json::json!({
            "type": "GENERIC",
            "content": "A pre-tool hook changed the arguments of this tool call before it ran. Changed: CommandLine.\nok: 10 passed\n"
        })
        .to_string(),
        serde_json::json!({
            "type": "GENERIC",
            "content": "Switched to branch 'main'\nOn branch main\n"
        })
        .to_string(),
    ];
    fs::write(&agy_log, agy_lines.join("\n")).unwrap();
    let agy_report = scan_session_files(&[agy_log], 10);
    assert_eq!(agy_report.already_wrapped, 1);
    assert_eq!(agy_report.missed_total, 1);
    assert_eq!(agy_report.top_missed[0], ("git status".to_string(), 1));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn discover_replay_measures_delivered_savings_and_truncation_rescues() {
    use tokrim::discover::replay_session_files;

    let dir = std::env::temp_dir().join(format!("tokrim-phase4-replay-{:016x}", fastrand::u64(..)));
    fs::create_dir_all(&dir).unwrap();
    let log = dir.join("session.jsonl");

    // 1) Large uncovered python3 log (>24KB) rescued under 24KB by PostToolUse.
    let big_log = "INFO worker heartbeat ok\n".repeat(1_200);
    assert!(big_log.len() > 24_000);
    // 2) Built-in Read (>= 12 KB) stays untouched and surfaces in `top_large_reads`.
    let read_body = "fn main() { /* padding comment */ }\n".repeat(400);
    assert!(read_body.len() >= 12_000);

    let lines = [
        serde_json::json!({
            "type": "tool_use",
            "id": "u1",
            "name": "Bash",
            "input": { "command": "python3 run_job.py" }
        })
        .to_string(),
        serde_json::json!({
            "type": "tool_result",
            "tool_use_id": "u1",
            "content": big_log
        })
        .to_string(),
        serde_json::json!({
            "type": "tool_use",
            "id": "u2",
            "name": "Read",
            "input": { "file_path": "src/main.rs" }
        })
        .to_string(),
        serde_json::json!({
            "type": "tool_result",
            "tool_use_id": "u2",
            "content": read_body
        })
        .to_string(),
    ];
    fs::write(&log, lines.join("\n")).unwrap();

    let rp = replay_session_files(&[log]);
    assert_eq!(rp.replayed_results, 2);
    assert_eq!(rp.touched_results, 1);
    assert_eq!(rp.truncations_prevented, 1);
    assert_eq!(rp.truncations_prevented_10k, 1);
    assert!(rp.touched_raw_chars > rp.touched_after_chars);
    assert_eq!(rp.grew_count, 0);
    assert!(rp.delivered_after_chars < rp.delivered_raw_chars);
    assert!(rp.weighted_after_chars < rp.weighted_raw_chars);
    assert_eq!(rp.large_read_results, 1);
    assert_eq!(
        rp.top_large_reads,
        vec![("src/main.rs".to_string(), read_body.len())]
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn discover_replay_tracks_true_raw_recalls_across_harnesses_and_dedups() {
    use tokrim::discover::replay_session_files;
    let dir = std::env::temp_dir().join(format!("tkr-discover-recall-{:016x}", fastrand::u64(..)));
    fs::create_dir_all(&dir).unwrap();
    let log = dir.join("session.jsonl");
    let lines = [
        // Antigravity read_file on cargo .raw (counts once)
        serde_json::json!({
            "type": "PLANNER_RESPONSE",
            "tool_calls": [
                { "name": "read_file", "args": { "Path": "/run/user/1000/tokrim/cargo-0123456789abcdef.raw" } },
                // Duplicate mention of same file in one command counts once
                { "name": "run_command", "args": { "CommandLine": "rg error /run/user/1000/tokrim/cargo-0123456789abcdef.raw && head /run/user/1000/tokrim/cargo-0123456789abcdef.raw" } },
                // Non-tokrim .raw file is ignored
                { "name": "read_file", "args": { "Path": "/tmp/other/cargo-0123456789abcdef.raw" } }
            ]
        })
        .to_string(),
        serde_json::json!({ "type": "GENERIC", "content": "error: boom" }).to_string(),
        // Claude Code Bash tool_use on gh .raw
        serde_json::json!({
            "type": "tool_use",
            "id": "cc-1",
            "name": "Bash",
            "input": { "command": "rg -n fail /tmp/tokrim-1000/tokrim/gh-fedcba9876543210.raw" }
        })
        .to_string(),
        // Windows path separator on post_bash .raw
        serde_json::json!({
            "type": "tool_use",
            "id": "cc-2",
            "name": "Read",
            "input": { "file_path": "C:\\Users\\dev\\AppData\\Local\\Temp\\tokrim\\post_bash-aabbccddeeff0011.raw" }
        })
        .to_string(),
    ];
    fs::write(&log, lines.join("\n")).unwrap();

    let rp = replay_session_files(&[log]);
    assert_eq!(rp.raw_recalls, 4);
    assert_eq!(
        rp.raw_recalls_by_tool,
        vec![
            ("cargo".to_string(), 2),
            ("gh".to_string(), 1),
            ("post_bash".to_string(), 1),
        ]
    );

    let _ = fs::remove_dir_all(&dir);
}
