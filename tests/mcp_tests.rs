use std::fs;
use std::io::Cursor;
use std::process::{Command, Stdio};

use serde_json::{Value, json};
use tokrim::mcp::init::{
    McpAgent, McpInitOutcome, apply_mcp_config, is_mcp_configured, remove_mcp_config,
};
use tokrim::mcp::{handle_rpc_line, run_stdio_with_io};

#[test]
fn mcp_initialize_notification_ping_and_tools_list() {
    // Initialize with known version
    let init = handle_rpc_line(
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": { "name": "test", "version": "1.0" } }
        })
        .to_string(),
    )
    .expect("initialize must respond");
    assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(init["result"]["serverInfo"]["name"], "tokrim");
    assert!(init["result"]["capabilities"]["tools"].is_object());

    // Initialize with unknown future version falls back cleanly
    let init_fallback = handle_rpc_line(
        &json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "initialize",
            "params": { "protocolVersion": "2099-01-01" }
        })
        .to_string(),
    )
    .expect("initialize must respond");
    assert_eq!(init_fallback["result"]["protocolVersion"], "2025-03-26");

    // Notifications must produce NO response
    assert!(
        handle_rpc_line(
            &json!({
                "jsonrpc": "2.0",
                "method": "notifications/initialized"
            })
            .to_string(),
        )
        .is_none()
    );

    // Ping
    let ping = handle_rpc_line(&json!({ "jsonrpc": "2.0", "id": 3, "method": "ping" }).to_string())
        .expect("ping must respond");
    assert_eq!(ping["result"], json!({}));

    // tools/list returns exactly our 3 tools
    let list =
        handle_rpc_line(&json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/list" }).to_string())
            .expect("tools/list must respond");
    let tools = list["result"]["tools"].as_array().expect("tools array");
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["run_compact", "recall_raw", "stats"]);
}

#[test]
fn mcp_fault_tolerance_invalid_json_unknown_method_and_oversized_line() {
    let mut input = Vec::new();
    input.extend_from_slice(b"not valid json\n");
    input.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"does/notExist\"}\n");
    input.extend_from_slice(
        b"{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{}}\n",
    );
    input.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"unknown\"}}\n");
    // Oversized line (> 1 MB) followed by a valid ping to ensure server recovers cleanly.
    input.extend_from_slice(&vec![b'a'; 1_048_600]);
    input.push(b'\n');
    input.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"ping\"}\n");

    let mut out = Vec::new();
    run_stdio_with_io(Cursor::new(input), &mut out).unwrap();

    let text = String::from_utf8(out).unwrap();
    let lines: Vec<Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).expect("every line must be valid JSON-RPC"))
        .collect();

    assert_eq!(lines.len(), 6);
    assert_eq!(lines[0]["error"]["code"], -32700); // parse error
    assert_eq!(lines[1]["error"]["code"], -32601); // method not found
    assert_eq!(lines[2]["error"]["code"], -32602); // missing tool name
    assert_eq!(lines[3]["error"]["code"], -32602); // unknown tool
    assert_eq!(lines[4]["error"]["code"], -32600); // oversized request rejected
    assert_eq!(lines[5]["id"], 4); // server still alive!
    assert_eq!(lines[5]["result"], json!({}));
}

#[test]
fn mcp_run_compact_blocks_unallowlisted_mutating_and_bad_cwd() {
    let cases = [
        json!({ "tool": "rm", "args": ["-rf", "/"] }),
        json!({ "tool": "sh", "args": ["-c", "echo pwned"] }),
        json!({ "tool": "git", "args": ["push", "origin", "main"] }),
        json!({ "tool": "git", "args": ["branch", "-D", "foo"] }),
        json!({ "tool": "git", "args": ["status"], "cwd": "/nonexistent-tokrim-dir-xyz" }),
        json!({ "tool": "git", "args": ["status\0evil"] }),
    ];

    for (idx, arguments) in cases.iter().enumerate() {
        let resp = handle_rpc_line(
            &json!({
                "jsonrpc": "2.0",
                "id": idx + 1,
                "method": "tools/call",
                "params": { "name": "run_compact", "arguments": arguments }
            })
            .to_string(),
        )
        .unwrap();
        assert_eq!(
            resp["result"]["isError"], true,
            "expected rejection for {arguments}, got: {resp}"
        );
    }
}

#[test]
fn mcp_recall_raw_enforces_spill_dir_confinement_and_filters() {
    let temp = std::env::temp_dir().join(format!(
        "tkr-mcp-recall-{}-{}",
        std::process::id(),
        fastrand::u64(..)
    ));
    let spill_dir = temp.join("spill");
    fs::create_dir_all(&spill_dir).unwrap();

    let raw_file = spill_dir.join("test-123.raw");
    fs::write(
        &raw_file,
        "line alpha\nline ERROR something broke\nline gamma\nline error second\n",
    )
    .unwrap();

    let outside_secret = temp.join("secret.raw");
    fs::write(&outside_secret, "TOP_SECRET_VALUE\n").unwrap();

    let non_raw = spill_dir.join("notes.txt");
    fs::write(&non_raw, "NOT_A_RAW_FILE\n").unwrap();

    #[cfg(unix)]
    let escape_link = spill_dir.join("escape.raw");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside_secret, &escape_link).unwrap();

    // Run against compiled binary with TOKRIM_SPILL_DIR isolated to temp dir.
    let bin = env!("CARGO_BIN_EXE_tkr");
    let mut reqs = String::new();
    reqs.push_str(
        &json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": "recall_raw", "arguments": { "file": "test-123.raw", "pattern": "error" } }
        })
        .to_string(),
    );
    reqs.push('\n');
    reqs.push_str(
        &json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": { "name": "recall_raw", "arguments": { "file": "../secret.raw" } }
        })
        .to_string(),
    );
    reqs.push('\n');
    reqs.push_str(
        &json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": { "name": "recall_raw", "arguments": { "file": outside_secret.to_string_lossy() } }
        })
        .to_string(),
    );
    reqs.push('\n');
    reqs.push_str(
        &json!({
            "jsonrpc": "2.0", "id": 4, "method": "tools/call",
            "params": { "name": "recall_raw", "arguments": { "file": "notes.txt" } }
        })
        .to_string(),
    );
    reqs.push('\n');
    #[cfg(unix)]
    {
        reqs.push_str(
            &json!({
                "jsonrpc": "2.0", "id": 5, "method": "tools/call",
                "params": { "name": "recall_raw", "arguments": { "file": "escape.raw" } }
            })
            .to_string(),
        );
        reqs.push('\n');
    }

    let mut child = Command::new(bin)
        .arg("mcp")
        .env("TOKRIM_SPILL_DIR", &spill_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    use std::io::Write;
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(reqs.as_bytes())
        .unwrap();
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let resps: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();

    // Case 1: valid substring match
    assert_eq!(resps[0]["result"]["isError"], false);
    let txt = resps[0]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(txt.contains("2: line ERROR something broke"), "got: {txt}");
    assert!(txt.contains("4: line error second"), "got: {txt}");
    assert!(!txt.contains("alpha"));

    // Case 2: ../ traversal blocked
    assert_eq!(resps[1]["result"]["isError"], true);
    // Case 3: absolute outside path blocked
    assert_eq!(resps[2]["result"]["isError"], true);
    // Case 4: non-.raw extension blocked
    assert_eq!(resps[3]["result"]["isError"], true);
    // Case 5: escaping symlink blocked on Unix
    #[cfg(unix)]
    assert_eq!(resps[4]["result"]["isError"], true);

    let _ = fs::remove_dir_all(&temp);
}

#[test]
fn mcp_init_merges_preserves_other_servers_and_removes_cleanly() {
    let home = std::env::temp_dir().join(format!(
        "tkr-mcp-init-{}-{}",
        std::process::id(),
        fastrand::u64(..)
    ));
    let zed_dir = home.join(".config").join("zed");
    fs::create_dir_all(&zed_dir).unwrap();
    let zed_cfg = zed_dir.join("settings.json");
    fs::write(
        &zed_cfg,
        r#"{"context_servers":{"other":{"command":{"path":"other-mcp","args":[],"env":{}}}},"theme":"One Dark"}"#,
    )
    .unwrap();

    // Dry-run does not modify
    let dry = apply_mcp_config(&home, McpAgent::Zed, true).unwrap();
    assert!(matches!(dry, McpInitOutcome::WouldModify(_)));
    assert!(!is_mcp_configured(&home, McpAgent::Zed));

    // Apply updates existing file and preserves unrelated keys
    let applied = apply_mcp_config(&home, McpAgent::Zed, false).unwrap();
    assert!(matches!(applied, McpInitOutcome::Updated(_)));
    assert!(is_mcp_configured(&home, McpAgent::Zed));

    let parsed: Value = serde_json::from_str(&fs::read_to_string(&zed_cfg).unwrap()).unwrap();
    assert_eq!(parsed["theme"], "One Dark");
    assert!(parsed["context_servers"]["other"].is_object());
    assert!(parsed["context_servers"]["tokrim"]["command"]["path"].is_string());

    // Idempotent second run
    let again = apply_mcp_config(&home, McpAgent::Zed, false).unwrap();
    assert!(matches!(again, McpInitOutcome::AlreadyPresent(_)));

    // Remove deletes only tokrim
    let removed = remove_mcp_config(&home, McpAgent::Zed, false).unwrap();
    assert!(matches!(removed, McpInitOutcome::Removed(_)));
    assert!(!is_mcp_configured(&home, McpAgent::Zed));
    let after: Value = serde_json::from_str(&fs::read_to_string(&zed_cfg).unwrap()).unwrap();
    assert!(after["context_servers"]["other"].is_object());

    // Refuses to overwrite invalid JSON
    let cursor_dir = home.join(".cursor");
    fs::create_dir_all(&cursor_dir).unwrap();
    let cursor_cfg = cursor_dir.join("mcp.json");
    fs::write(&cursor_cfg, "{ broken json").unwrap();
    assert!(apply_mcp_config(&home, McpAgent::Cursor, false).is_err());
    assert_eq!(fs::read_to_string(&cursor_cfg).unwrap(), "{ broken json");

    let _ = fs::remove_dir_all(&home);
}
