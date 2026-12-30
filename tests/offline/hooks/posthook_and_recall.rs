//! Offline tests for `PostToolUse` compaction and secret redaction,
//! `tkr recall --json-path`, and recall-rate tracking in `stats.tsv`.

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

    // Explicit user filter pipes (`| grep`, `| jq`) or multi-line compound scripts under 16 KB
    // pass through untouched so PostToolUse never strips a snippet and causes an extra turn.
    let piped_payload = json!({
        "session_id": sid,
        "cwd": "/tmp",
        "tool_name": "Bash",
        "tool_input": { "command": "curl -sL https://example.com | grep -A 5 foo" },
        "tool_response": "matched line\n".repeat(400),
    });
    assert!(posthook::handle_claude_post(&piped_payload).is_none());

    let multiline_payload = json!({
        "session_id": sid,
        "cwd": "/tmp",
        "tool_name": "Bash",
        "tool_input": { "command": "cat a.txt\ncat b.txt" },
        "tool_response": "INFO step ok\n".repeat(450),
    });
    assert!(posthook::handle_claude_post(&multiline_payload).is_none());
}

#[test]
fn secret_redactor_masks_tokens_and_pem_keys_without_false_positives() {
    use tokrim::transformer::redact::redact_secrets_always;

    let sample = concat!(
        "ghp_1234567890abcdefghijklmnop\n",
        "sk-ant-api03-abcdefghijklmnopqrstuvwx\n",
        "AKIA9Q7Z4W2R8M5N3P1K\n",
        "Authorization: Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.abc\n",
        "-----BEGIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEAtest\n-----END RSA PRIVATE KEY-----\n",
        "UTF-8 café — normal sha 41a6265deadbeef0123456789abcdef\n"
    );
    let out = redact_secrets_always(sample);
    assert!(out.contains("[REDACTED:GITHUB_TOKEN]"), "{out}");
    assert!(out.contains("[REDACTED:API_KEY]"), "{out}");
    assert!(out.contains("[REDACTED:AWS_KEY]"), "{out}");
    assert!(
        out.contains("Authorization: Bearer [REDACTED:BEARER_TOKEN]"),
        "{out}"
    );
    assert!(out.contains("[REDACTED:PRIVATE_KEY]"), "{out}");
    assert!(!out.contains("ghp_1234"));
    assert!(!out.contains("AKIA9Q7Z4W2R8M5N3P1K"));
    assert!(!out.contains("MIIEowIBAAKCAQEA"));
    assert!(out.contains("café — normal sha 41a6265deadbeef0123456789abcdef"));

    // Documented AWS examples and synthetic test fixtures stay intact so unit tests aren't mangled.
    let fixtures = concat!(
        "AKIAIOSFODNN7EXAMPLE\n",
        "sk-proj-dummy-fixture-1234567890abcd\n",
        "ghp_placeholder_token_1234567890abcdef\n",
        "Authorization: Bearer your_api_key_for_unit_tests_1234\n",
        "sk-xxxxxxxxxxxxxxxxxxxxxxxxxxxx\n"
    );
    let out_fixtures = redact_secrets_always(fixtures);
    assert_eq!(out_fixtures, fixtures);

    // Clean text returns Cow::Borrowed (zero allocations).
    let clean = "fn main() { println!(\"hello world\"); }";
    assert!(matches!(
        redact_secrets_always(clean),
        std::borrow::Cow::Borrowed(_)
    ));
}

#[test]
fn bearer_redaction_handles_scheme_case_and_small_pipeline_outputs() {
    use tokrim::router::Pipeline;
    use tokrim::transformer::apply_pipeline_with_pointer;
    use tokrim::transformer::redact::redact_secrets_always;

    let token = "aaaaaaaaaaaaaaaaaaaa";
    for scheme in ["Bearer", "BEARER", "bEaReR"] {
        let line = format!("Authorization: {scheme} {token}\n");

        let redacted = redact_secrets_always(&line);
        assert!(
            redacted.contains("[REDACTED:BEARER_TOKEN]"),
            "{scheme} not redacted: {redacted}"
        );
        assert!(
            !redacted.contains(token),
            "{scheme} token leaked: {redacted}"
        );

        // Small inputs hit the low-ROI raw fallback; the redaction must survive it.
        let out =
            apply_pipeline_with_pointer(Pipeline::Logs, "pipe", &[], line.clone().into_bytes());
        let out = String::from_utf8(out.bytes).expect("valid utf8");
        assert!(
            out.contains("[REDACTED:BEARER_TOKEN]"),
            "pipeline lost {scheme} redaction: {out:?}"
        );
        assert!(
            !out.contains(token),
            "pipeline leaked {scheme} token: {out:?}"
        );
    }

    // Small Pipeline::Json(_) payload with an unterminated PEM key must remain valid JSON.
    let raw_json = r#"{"msg":"-----BEGIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEAtruncated"}"#;
    let json_out = apply_pipeline_with_pointer(
        Pipeline::Json(tokrim::router::JsonProfile::Generic),
        "pipe",
        &[],
        raw_json.as_bytes().to_vec(),
    );
    assert!(
        serde_json::from_slice::<serde_json::Value>(&json_out.bytes).is_ok(),
        "low-ROI redaction produced invalid JSON: {}",
        String::from_utf8_lossy(&json_out.bytes)
    );
}

#[test]
fn multi_harness_posthook_adapters_emit_exact_contracts() {
    let noisy_log = "INFO repeating progress line\n".repeat(300);
    let noisy_mcp = json!({
        "items": (0..40).map(|i| json!({"id": i, "empty": null, "notes": ""})).collect::<Vec<_>>()
    })
    .to_string();

    // Copilot CLI: modifiedResult.textResultForLlm
    let copilot_in = json!({
        "toolName": "bash",
        "toolArgs": "{\"command\":\"python3 bench.py\"}",
        "toolResult": { "textResultForLlm": noisy_log }
    });
    let copilot_out: serde_json::Value =
        serde_json::from_str(&posthook::handle_copilot_post(&copilot_in, false).unwrap()).unwrap();
    assert_eq!(copilot_out["modifiedResult"]["resultType"], "success");
    assert!(
        copilot_out["modifiedResult"]["textResultForLlm"]
            .as_str()
            .unwrap()
            .len()
            < noisy_log.len()
    );

    // Cursor: MCP-only updated_mcp_tool_output (ignores Bash)
    let cursor_mcp = json!({ "tool_name": "mcp__github__list_issues", "tool_output": noisy_mcp });
    let cursor_out: serde_json::Value =
        serde_json::from_str(&posthook::handle_cursor_post(&cursor_mcp, false).unwrap()).unwrap();
    assert!(cursor_out["updated_mcp_tool_output"].as_str().is_some());
    let cursor_bash = json!({ "tool_name": "Bash", "tool_output": noisy_log });
    assert!(posthook::handle_cursor_post(&cursor_bash, false).is_none());

    // OpenClaw: synchronous tool_result_persist -> {"result": ...}
    let openclaw_in = json!({
        "toolName": "exec",
        "params": { "command": "python3 job.py" },
        "result": noisy_log
    });
    let openclaw_out: serde_json::Value =
        serde_json::from_str(&posthook::handle_openclaw_post(&openclaw_in, false).unwrap())
            .unwrap();
    assert!(openclaw_out["result"].as_str().unwrap().len() < noisy_log.len());

    // Pi: tool_result -> {"text": ...}; never touches read/edit/write
    let pi_in = json!({
        "toolName": "bash",
        "input": { "command": "python3 job.py" },
        "text": noisy_log
    });
    let pi_out: serde_json::Value =
        serde_json::from_str(&posthook::handle_pi_post(&pi_in, false).unwrap()).unwrap();
    assert!(pi_out["text"].as_str().unwrap().len() < noisy_log.len());
    let pi_read = json!({ "toolName": "read", "text": noisy_log });
    assert!(posthook::handle_pi_post(&pi_read, false).is_none());

    // Small Bash output with a leaked secret is redacted even below the 4 KB floor.
    let secret_bash = json!({
        "tool_name": "Bash",
        "tool_input": { "command": "env" },
        "tool_response": "TOKEN=ghp_abcdefghijklmnopqrstuvwxyz123456\n"
    });
    let redacted_out = posthook::handle_claude_post(&secret_bash).expect("redacts leaked token");
    assert!(redacted_out.contains("[REDACTED:GITHUB_TOKEN]"));
    assert!(!redacted_out.contains("ghp_abcd"));
}

#[test]
fn claude_post_preserves_bash_object_and_mcp_block_shapes() {
    // Claude Code 2.1.358 sends Bash `tool_response` as an object (#163).
    let noisy_log: String = (0..300)
        .map(|i| {
            format!(
                "2026-12-25 10:00:{:02} INFO worker heartbeat ok id={i}\n",
                i % 60
            )
        })
        .collect();
    let bash_obj = json!({
        "tool_name": "Bash",
        "session_id": "bash-obj-1",
        "cwd": "/tmp",
        "tool_input": { "command": "python3 gen.py" },
        "tool_response": {
            "stdout": noisy_log,
            "stderr": "warning: keep stderr verbatim",
            "interrupted": false,
            "isImage": false,
            "bashEditDiff": { "changedFiles": ["src/main.rs"] }
        }
    });
    let out = posthook::handle_claude_post(&bash_obj).expect("compacts Bash object stdout");
    let parsed: serde_json::Value = serde_json::from_str(&out).unwrap();
    let updated = &parsed["hookSpecificOutput"]["updatedToolOutput"];
    assert!(
        updated.is_object(),
        "updatedToolOutput must remain an object"
    );
    assert!(
        updated["stdout"].as_str().unwrap().len() < noisy_log.len(),
        "stdout should be compacted"
    );
    assert_eq!(updated["stderr"], "warning: keep stderr verbatim");
    assert_eq!(updated["interrupted"], false);
    assert_eq!(updated["isImage"], false);
    assert_eq!(updated["bashEditDiff"]["changedFiles"][0], "src/main.rs");

    // Secret redaction works inside Bash object stdout while preserving shape.
    let secret_obj = json!({
        "tool_name": "Bash",
        "tool_input": { "command": "env" },
        "tool_response": {
            "stdout": "TOKEN=ghp_abcdefghijklmnopqrstuvwxyz123456\n",
            "stderr": "",
            "interrupted": false,
            "isImage": false
        }
    });
    let redacted_raw = posthook::handle_claude_post(&secret_obj).expect("redacts object stdout");
    let redacted_parsed: serde_json::Value = serde_json::from_str(&redacted_raw).unwrap();
    let redacted_out = &redacted_parsed["hookSpecificOutput"]["updatedToolOutput"];
    assert!(redacted_out.is_object());
    assert!(
        redacted_out["stdout"]
            .as_str()
            .unwrap()
            .contains("[REDACTED:GITHUB_TOKEN]")
    );
    assert!(
        !redacted_out["stdout"]
            .as_str()
            .unwrap()
            .contains("ghp_abcd")
    );
    assert_eq!(redacted_out["interrupted"], false);

    // Bash metadata object without string `stdout` passes through untouched.
    let no_stdout = json!({
        "tool_name": "Bash",
        "tool_input": { "command": "true" },
        "tool_response": { "interrupted": true, "isImage": false }
    });
    assert!(posthook::handle_claude_post(&no_stdout).is_none());

    // MCP content-block array preserves array and block shape.
    let big_items: Vec<serde_json::Value> = (0..120)
        .map(|i| json!({ "id": i, "name": format!("item-{i}"), "empty": null, "note": "padding text" }))
        .collect();
    let raw_mcp_json = serde_json::to_string(&big_items).unwrap();
    let mcp_blocks = json!({
        "tool_name": "mcp__github__list_items",
        "tool_response": [
            { "type": "text", "text": raw_mcp_json }
        ]
    });
    let mcp_raw = posthook::handle_claude_post(&mcp_blocks).expect("compacts MCP text block");
    let mcp_parsed: serde_json::Value = serde_json::from_str(&mcp_raw).unwrap();
    let updated_blocks = mcp_parsed["hookSpecificOutput"]["updatedToolOutput"]
        .as_array()
        .expect("MCP updatedToolOutput stays an array");
    assert_eq!(updated_blocks.len(), 1);
    assert_eq!(updated_blocks[0]["type"], "text");
    let compacted_text = updated_blocks[0]["text"].as_str().unwrap();
    assert!(compacted_text.len() < raw_mcp_json.len());
    assert!(compacted_text.contains("item-0"));
    assert!(!compacted_text.contains("\"empty\""));

    // Bash object with clean short stdout but leaked secret on stderr redacts stderr only.
    let stderr_secret = json!({
        "tool_name": "Bash",
        "tool_input": { "command": "python3 deploy.py" },
        "tool_response": {
            "stdout": "done\n",
            "stderr": "fatal: auth failed for ghp_abcdefghijklmnopqrstuvwxyz123456\n",
            "interrupted": false,
            "isImage": false
        }
    });
    let err_raw = posthook::handle_claude_post(&stderr_secret).expect("redacts stderr secret");
    let err_parsed: serde_json::Value = serde_json::from_str(&err_raw).unwrap();
    let err_out = &err_parsed["hookSpecificOutput"]["updatedToolOutput"];
    assert_eq!(err_out["stdout"], "done\n");
    assert!(
        err_out["stderr"]
            .as_str()
            .unwrap()
            .contains("[REDACTED:GITHUB_TOKEN]")
    );
    assert!(!err_out["stderr"].as_str().unwrap().contains("ghp_abcd"));
}

#[test]
fn antigravity_post_compacts_uncovered_cmd_preserves_preamble_and_allows_logical_or() {
    let items: Vec<serde_json::Value> = (0..70)
        .map(|i| {
            json!({
                "id": i,
                "name": format!("entry-{i}"),
                "empty_str": "",
                "nothing": null,
                "empty_arr": []
            })
        })
        .collect();
    let pretty_json = serde_json::to_string_pretty(&items).unwrap();
    assert!(pretty_json.len() > 4_096);
    let agy_result = format!("Command exited with code 0.\n\nCommand output:\n{pretty_json}");

    // Logical-OR (`|| true`) must NOT be mistaken for a pipe filter.
    let sid_main = format!("agy-post-test-1-{:016x}", fastrand::u64(..));
    let payload = json!({
        "conversationId": sid_main,
        "cwd": "/repo",
        "toolCall": {
            "name": "run_command",
            "args": { "CommandLine": "python3 dump.py || true" }
        },
        "result": agy_result
    });
    let out_raw =
        posthook::handle_antigravity_post(&payload, false).expect("should compact uncovered JSON");
    let out_val: serde_json::Value = serde_json::from_str(&out_raw).unwrap();
    let overwritten = out_val["overwriteResult"].as_str().unwrap();
    assert!(
        overwritten.starts_with("Command exited with code 0.\n\nCommand output:\n"),
        "{overwritten}"
    );
    assert!(overwritten.len() < agy_result.len());

    // Already `tkr`-wrapped command passes through untouched.
    let tkr_payload = json!({
        "conversationId": "agy-post-test-1",
        "toolCall": {
            "name": "run_command",
            "args": { "CommandLine": "tkr gh api repos/a/b" }
        },
        "result": agy_result
    });
    assert!(posthook::handle_antigravity_post(&tkr_payload, false).is_none());

    // Protected file tools never mutate via `handle_antigravity_post`.
    let read_payload = json!({
        "conversationId": "agy-post-test-1",
        "toolCall": { "name": "read_file", "args": { "Path": "/repo/x.json" } },
        "result": pretty_json
    });
    assert!(posthook::handle_antigravity_post(&read_payload, false).is_none());

    // Secret redaction still runs even under 4 KB.
    let secret_payload = json!({
        "conversationId": "agy-post-test-1",
        "toolCall": { "name": "run_command", "args": { "CommandLine": "python3 check.py" } },
        "result": "Command exited with code 0.\n\nCommand output:\ntoken=ghp_abcdefghijklmnopqrstuvwxyz123456\n"
    });
    let sec_raw =
        posthook::handle_antigravity_post(&secret_payload, false).expect("should redact secret");
    let sec_val: serde_json::Value = serde_json::from_str(&sec_raw).unwrap();
    let sec_text = sec_val["overwriteResult"].as_str().unwrap();
    assert!(sec_text.contains("[REDACTED:GITHUB_TOKEN]"), "{sec_text}");
    assert!(!sec_text.contains("ghp_abcd"));

    // Antigravity truncated `output.txt` rescue: replaces broken middle-chopped preview with valid compacted JSON.
    let tmp = std::env::temp_dir()
        .join(format!("tkr-agy-rescue-{:016x}", fastrand::u64(..)))
        .join(".system_generated")
        .join("steps")
        .join("42");
    std::fs::create_dir_all(&tmp).unwrap();
    let out_file = tmp.join("output.txt");
    std::fs::write(&out_file, &agy_result).unwrap();
    let trunc_preview = format!(
        "The tool's output was truncated due to being too long. You can find the full output in a file at file://{}.\n\nHere is a preview...",
        out_file.display()
    );
    let sid_rescue = format!("agy-post-test-rescue-{:016x}", fastrand::u64(..));
    let rescue_payload = json!({
        "conversationId": sid_rescue,
        "toolCall": {
            "name": "run_command",
            "args": { "CommandLine": "python3 dump.py" }
        },
        "result": trunc_preview
    });
    let rescue_raw = posthook::handle_antigravity_post(&rescue_payload, false)
        .expect("should rescue truncated output.txt into clean compacted JSON");
    let rescue_val: serde_json::Value = serde_json::from_str(&rescue_raw).unwrap();
    let rescued = rescue_val["overwriteResult"].as_str().unwrap();
    assert!(
        rescued.starts_with("Command exited with code 0.\n\nCommand output:\n"),
        "{rescued}"
    );
    assert!(!rescued.contains("output was truncated"));
    assert!(rescued.contains("entry-0"));

    // Real Antigravity hook runs prepend timestamps + pre-tool-hook notice before the banner.
    let prefixed_preview = format!(
        "Created At: 2026-12-26T20:52:11+05:30\nCompleted At: 2026-12-26T20:52:12+05:30\nA pre-tool hook changed the arguments of this tool call before it ran. Changed: CommandLine.\n\n{trunc_preview}"
    );
    let prefixed_payload = json!({
        "conversationId": format!("{sid_rescue}-prefixed"),
        "toolCall": {
            "name": "run_command",
            "args": { "CommandLine": "python3 dump.py" }
        },
        "result": prefixed_preview
    });
    let prefixed_raw = posthook::handle_antigravity_post(&prefixed_payload, false)
        .expect("should rescue prefixed truncation banner");
    let prefixed_val: serde_json::Value = serde_json::from_str(&prefixed_raw).unwrap();
    let prefixed_rescued = prefixed_val["overwriteResult"].as_str().unwrap();
    assert!(!prefixed_rescued.contains("output was truncated"));
    assert!(prefixed_rescued.contains("entry-0"));

    // A truncation notice printed inside command stdout (after `Command output:\n`) must NOT trigger file rescue.
    let spoof_payload = json!({
        "conversationId": format!("{sid_rescue}-spoof"),
        "toolCall": {
            "name": "run_command",
            "args": { "CommandLine": "echo spoof" }
        },
        "result": format!("Command exited with code 0.\n\nCommand output:\n{trunc_preview}")
    });
    assert!(
        posthook::handle_antigravity_post(&spoof_payload, false).is_none(),
        "stdout containing truncation notice must not trigger output.txt rescue"
    );
    let _ = std::fs::remove_dir_all(tmp.parent().unwrap().parent().unwrap().parent().unwrap());

    // Edit invalidation clears session shell dedup snapshots cleanly.
    let inv_payload = json!({
        "conversationId": sid_main,
        "toolCall": { "name": "edit_file", "args": { "Path": "/repo/src/lib.rs" } }
    });
    let removed = posthook::handle_antigravity_invalidate(&inv_payload);
    assert!(removed >= 1, "expected >=1 invalidated dedup snapshot");
    let _ = posthook::handle_antigravity_invalidate(&json!({ "conversationId": sid_rescue }));
}
