//! Phase 4 offline tests for `tkr discover`.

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

    let _ = fs::remove_dir_all(&dir);
}
