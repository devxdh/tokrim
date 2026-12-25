//! Phase 2 offline regression tests:
//! - 100% MIT `PostToolUse` compaction (MCP JSON, WebFetch HTML, never mutates `Read`)
//! - `tkr recall` v2 `--json-path` extraction
//! - Local `.raw` recall-rate tracking in `stats.tsv`

use std::fs;

use serde_json::{Value, json};
use tokrim::posthook;
use tokrim::recall;
use tokrim::stats;

#[test]
fn posthook_never_mutates_read_edit_write_or_bash() {
    let huge = "x".repeat(4000);
    for tool in ["Read", "Edit", "Write", "Bash", "MultiEdit"] {
        let payload = json!({
            "tool_name": tool,
            "tool_response": huge,
        });
        assert!(
            posthook::handle_claude_post(&payload).is_none(),
            "posthook must never modify {tool}"
        );
    }
}

#[test]
fn posthook_compacts_mcp_json_and_webfetch_html() {
    let b64 = "AbCdEfGh01234567+/".repeat(100);
    let mcp_payload = json!({
        "tool_name": "mcp__github__get_issue",
        "tool_response": serde_json::json!({
            "id": 42,
            "title": "Keep this title",
            "empty_field": null,
            "screenshot": format!("data:image/png;base64,{b64}")
        }).to_string(),
    });
    let out = posthook::handle_claude_post(&mcp_payload).expect("should compact MCP JSON");
    let parsed: Value = serde_json::from_str(&out).unwrap();
    let updated = parsed["hookSpecificOutput"]["updatedToolOutput"]
        .as_str()
        .unwrap();
    assert!(updated.contains("Keep this title"));
    assert!(updated.contains("[base64: image/png, "));
    assert!(updated.len() < 500);

    let html = format!(
        "<!doctype html><html><head><title>Docs</title><style>{}</style></head>\
         <body><nav>menu</nav><main><h1>Real Content</h1><p>Important documentation text for agents to read carefully.</p></main><footer>copyright</footer></body></html>",
        "body{color:red}".repeat(100)
    );
    let web_payload = json!({
        "tool_name": "WebFetch",
        "tool_response": html,
    });
    let web_out = posthook::handle_claude_post(&web_payload).expect("should compact HTML");
    let web_parsed: Value = serde_json::from_str(&web_out).unwrap();
    let web_md = web_parsed["hookSpecificOutput"]["updatedToolOutput"]
        .as_str()
        .unwrap();
    assert!(web_md.contains("Real Content"));
    assert!(!web_md.contains("body{color:red}"));
}

#[test]
fn recall_json_path_extracts_nested_values() {
    let payload = r#"{"meta":{"total":2},"items":[{"name":"alpha"},{"name":"beta"}]}"#;
    let out = recall::extract_json_path(payload, "items[1].name", 4096);
    assert_eq!(out.trim(), "\"beta\"");

    let missing = recall::extract_json_path(payload, "items[9].name", 4096);
    assert!(missing.contains("out of bounds"));
}

#[test]
fn stats_tracks_local_recalls_without_altering_byte_totals() {
    let dir = std::env::temp_dir().join(format!("tokrim-phase2-stats-{:016x}", fastrand::u64(..)));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("stats.tsv");

    stats::record_run_to_path(&path, "cargo", 10_000, 500, true).unwrap();
    stats::record_recall_to_path(&path, "cargo").unwrap();
    stats::record_recall_to_path(&path, "cargo").unwrap();

    let detailed = stats::read_detailed_from_path(&path).unwrap();
    assert_eq!(detailed.total.runs, 1);
    assert_eq!(detailed.total.raw_bytes, 10_000);
    assert_eq!(detailed.total.compacted_bytes, 500);
    assert_eq!(detailed.total_spills, 1);
    assert_eq!(detailed.total_recalls, 2);
    let cargo = detailed.by_tool.iter().find(|t| t.tool == "cargo").unwrap();
    assert_eq!(cargo.recalls, 2);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn posthook_compacts_large_uncovered_bash_and_skips_already_wrapped() {
    // Large uncovered python3 JSON output (>= 4KB, high savings) gets compacted.
    let items: Vec<Value> = (0..120)
        .map(|i| {
            json!({
                "id": i,
                "name": format!("item_{i}"),
                "empty_a": null,
                "empty_b": "",
                "empty_c": [],
                "meta": {}
            })
        })
        .collect();
    let big_json = serde_json::to_string_pretty(&items).unwrap();
    assert!(big_json.len() > 8000);

    let payload = json!({
        "tool_name": "Bash",
        "tool_input": { "command": "python3 scripts/dump.py" },
        "tool_response": big_json,
    });
    let out = posthook::handle_claude_post(&payload).expect("should compact large uncovered bash");
    let parsed: Value = serde_json::from_str(&out).unwrap();
    let updated = parsed["hookSpecificOutput"]["updatedToolOutput"]
        .as_str()
        .unwrap();
    assert!(updated.len() < big_json.len() / 2);

    // Already tkr-wrapped Bash command must never be double-compacted.
    let wrapped = json!({
        "tool_name": "Bash",
        "tool_input": { "command": "TOKRIM_HOOK=1 tkr curl -sL https://example.com" },
        "tool_response": big_json,
    });
    assert!(posthook::handle_claude_post(&wrapped).is_none());

    // Read/Edit/Write/NotebookEdit must still be untouched even on huge payloads.
    for tool in ["Read", "Edit", "Write", "MultiEdit", "NotebookEdit"] {
        let p = json!({ "tool_name": tool, "tool_response": big_json });
        assert!(posthook::handle_claude_post(&p).is_none());
    }
}

#[test]
fn posthook_dedups_repeated_uncovered_bash_in_same_session() {
    let sid = format!("post-dedup-{:016x}", fastrand::u64(..));
    let log = "INFO step ok\n".repeat(450);
    let payload = json!({
        "session_id": sid,
        "cwd": "/tmp",
        "tool_name": "Bash",
        "tool_input": { "command": "python3 run_checks.py" },
        "tool_response": log,
    });
    let first = posthook::handle_claude_post(&payload).expect("first run compacts log");
    assert!(first.contains("updatedToolOutput"));
    let second = posthook::handle_claude_post(&payload).expect("second run dedups");
    assert!(second.contains("unchanged"), "got: {second}");
}
