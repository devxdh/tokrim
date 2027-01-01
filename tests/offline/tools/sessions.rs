//! Offline tests for `tkr session list|resume`, `tkr handoff`, and `tkr xray`.

use std::fs;
use std::process::Command;

use serde_json::{Value, json};
use tokrim::sessions::{
    SessionMeta, build_handoff_brief, discover_all_sessions, format_display_dir, format_human_time,
    load_session_transcript, native_resume_command, parse_budget_bytes, resolve_session_by_id,
    target_launch_command, unique_short_ids,
};
use tokrim::xray::{build_xray_report, render_xray_svg};

fn run_python(script: &str, arg: &std::path::Path) -> bool {
    let bin = if cfg!(windows) { "python" } else { "python3" };
    Command::new(bin)
        .arg("-c")
        .arg(script)
        .arg(arg)
        .status()
        .is_ok_and(|s| s.success())
}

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

#[test]
fn loads_real_cline_3077_fixture_and_builds_handoff() {
    let home = std::env::temp_dir().join(format!("tkr-cline-test-{:016x}", fastrand::u64(..)));
    let id = "1798808266343_ek7z2";
    let sess_dir = home.join(".cline/data/sessions").join(id);
    fs::create_dir_all(&sess_dir).unwrap();

    let fx_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    fs::copy(
        fx_dir.join("cline_session.json"),
        sess_dir.join(format!("{id}.json")),
    )
    .unwrap();
    fs::copy(
        fx_dir.join("cline_messages.json"),
        sess_dir.join(format!("{id}.messages.json")),
    )
    .unwrap();

    let all = discover_all_sessions(&home, Some("cline"));
    assert_eq!(all.len(), 1, "{all:?}");
    let meta = &all[0];
    assert_eq!(meta.agent, "cline");
    assert_eq!(meta.id, id);
    assert_eq!(meta.directory, "/home/dev/demo");
    assert!(meta.title.contains("Read hello.txt"), "{}", meta.title);

    let tr = load_session_transcript(meta);
    assert_eq!(
        tr.turns.first().map(|t| t.text.as_str()),
        Some("Read hello.txt and reply with its content only.")
    );
    assert!(
        !tr.turns
            .iter()
            .any(|t| t.text.contains("<user_input") || t.text.contains("[SYSTEM] This run")),
        "wrapper tags and system nag must be stripped: {:?}",
        tr.turns
    );
    assert!(
        tr.turns.iter().any(|t| t.text.contains("hello world")),
        "submit_and_exit summary missing: {:?}",
        tr.turns
    );
    assert!(
        tr.recent_commands
            .iter()
            .any(|c| c == "ls -la /home/dev/demo"),
        "{:?}",
        tr.recent_commands
    );
    assert!(
        tr.files_read
            .iter()
            .any(|f| f == "/home/dev/demo/hello.txt"),
        "{:?}",
        tr.files_read
    );

    let brief = build_handoff_brief(meta, &tr, None, 1_800_000_000, 16_000, Some("claude"));
    assert!(brief.contains("`cline`"), "{brief}");
    assert!(brief.contains("/home/dev/demo"), "{brief}");
    assert_eq!(
        native_resume_command("cline", id),
        Some(format!("cline --id {id}"))
    );
    assert_eq!(
        target_launch_command("cline", std::path::Path::new("/tmp/HANDOFF.md")),
        Some((
            "cline".to_string(),
            vec![
                "--auto-approve".to_string(),
                "false".to_string(),
                "Read /tmp/HANDOFF.md and continue seamlessly from the current git state."
                    .to_string(),
            ]
        ))
    );

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn loads_cursor_store_db_and_handles_binary_blobs() {
    let home = std::env::temp_dir().join(format!("tkr-cursor-test-{:016x}", fastrand::u64(..)));
    let chat_dir = home.join(".cursor/chats/abc123/agent-cursor-1");
    fs::create_dir_all(&chat_dir).unwrap();
    fs::write(
        chat_dir.join("meta.json"),
        json!({ "cwd": "/home/dev/cursor-app", "name": "Fallback title" }).to_string(),
    )
    .unwrap();

    let db_path = chat_dir.join("store.db");
    let script = r#"
import json, sqlite3, sys
con = sqlite3.connect(sys.argv[1])
con.execute("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT)")
con.execute("CREATE TABLE blobs (id TEXT PRIMARY KEY, data BLOB)")
meta_hex = json.dumps({"agentId": "cur-998877", "name": "Fix cursor parser", "createdAtMs": 1767225500000}).encode("utf-8").hex()
con.execute("INSERT INTO meta VALUES ('0', ?)", (meta_hex,))
con.execute("INSERT INTO blobs VALUES ('b0', ?)", (b"\x0a\x02\x00\xffprotobuf",))
con.execute("INSERT INTO blobs VALUES ('b1', ?)", (json.dumps({"role": "user", "content": "Fix parser using ghp_abcdefghijklmnopqrstuvwxyz123456"}).encode("utf-8"),))
con.execute("INSERT INTO blobs VALUES ('b2', ?)", (json.dumps({"role": "assistant", "content": [{"type": "text", "text": "Inspecting parser."}, {"type": "tool-call", "toolName": "read_file", "args": {"path": "/home/dev/cursor-app/src/main.rs"}}, {"type": "tool-call", "toolName": "run", "args": {"command": "cargo test"}}]}).encode("utf-8"),))
con.execute("INSERT INTO blobs VALUES ('b3', ?)", (json.dumps({"role": "tool", "content": [{"type": "tool-result", "isError": True, "result": "assertion failed"}]}).encode("utf-8"),))
con.commit()
con.close()
"#;
    assert!(run_python(script, &db_path), "python sqlite3 unavailable");

    let all = discover_all_sessions(&home, Some("cursor"));
    assert_eq!(all.len(), 1, "{all:?}");
    let meta = &all[0];
    assert_eq!(meta.id, "cur-998877");
    assert_eq!(meta.directory, "/home/dev/cursor-app");
    assert_eq!(meta.title, "Fix cursor parser");

    let tr = load_session_transcript(meta);
    assert_eq!(tr.turns.len(), 2, "{:?}", tr.turns);
    assert_eq!(tr.files_read, vec!["/home/dev/cursor-app/src/main.rs"]);
    assert_eq!(tr.recent_commands, vec!["cargo test"]);
    assert_eq!(tr.recent_errors, vec!["assertion failed"]);

    let brief = build_handoff_brief(meta, &tr, None, 1_767_225_600, 16_000, Some("codex"));
    assert!(brief.contains("[REDACTED:GITHUB_TOKEN]"), "{brief}");
    assert!(!brief.contains("ghp_abcd"), "{brief}");

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn loads_openclaw_sqlite_and_skips_zstd_rows() {
    let home = std::env::temp_dir().join(format!("tkr-openclaw-test-{:016x}", fastrand::u64(..)));
    let agent_dir = home.join(".openclaw/agents/default/agent");
    fs::create_dir_all(&agent_dir).unwrap();
    let db_path = agent_dir.join("openclaw-agent.sqlite");

    let script = r#"
import json, sqlite3, sys
con = sqlite3.connect(sys.argv[1])
con.execute("CREATE TABLE session_windows (session_id TEXT, session_key TEXT, display_name TEXT, created_at INTEGER, updated_at INTEGER, transcript_updated_at INTEGER)")
con.execute("CREATE TABLE transcript_events (session_id TEXT, seq INTEGER, event_json TEXT, message_role TEXT, created_at INTEGER, event_zstd BLOB)")
con.execute("INSERT INTO session_windows VALUES ('oc-sess-1', 'default:main', 'Audit gateway', 1767225000000, 1767225400000, 1767225500000)")
con.execute("INSERT INTO transcript_events VALUES ('oc-sess-1', 1, ?, 'user', 1767225000000, NULL)", (json.dumps({"role": "user", "content": "Check webhook retry logic"}),))
con.execute("INSERT INTO transcript_events VALUES ('oc-sess-1', 2, NULL, 'assistant', 1767225100000, ?)", (b"\x28\xb5\x2f\xfdcompressed",))
con.execute("INSERT INTO transcript_events VALUES ('oc-sess-1', 3, ?, 'assistant', 1767225200000, NULL)", (json.dumps({"message": {"content": "Found retry bug."}}),))
con.commit()
con.close()
"#;
    assert!(run_python(script, &db_path), "python sqlite3 unavailable");

    let all = discover_all_sessions(&home, Some("openclaw"));
    assert_eq!(all.len(), 1, "{all:?}");
    let meta = &all[0];
    assert_eq!(meta.id, "oc-sess-1");
    assert_eq!(meta.title, "Audit gateway");

    let tr = load_session_transcript(meta);
    assert_eq!(tr.turns.len(), 2, "{:?}", tr.turns);
    assert_eq!(tr.turns[0].text, "Check webhook retry logic");
    assert_eq!(tr.turns[1].text, "Found retry bug.");

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn fault_tolerance_cline_failures_and_short_id_collisions() {
    let home = std::env::temp_dir().join(format!("tkr-fault-test-{:016x}", fastrand::u64(..)));
    // Corrupt JSONL
    let claude_dir = home.join(".claude/projects/-bad");
    fs::create_dir_all(&claude_dir).unwrap();
    fs::write(claude_dir.join("bad.jsonl"), "{truncated\nnot-json\n").unwrap();
    // Corrupt SQLite & empty meta.json
    let cursor_dir = home.join(".cursor/chats/h/bad");
    fs::create_dir_all(&cursor_dir).unwrap();
    fs::write(cursor_dir.join("meta.json"), "").unwrap();
    fs::write(cursor_dir.join("store.db"), "not a sqlite database").unwrap();
    // Missing table in Cline sessions.db
    let cline_db_dir = home.join(".cline/data/db");
    fs::create_dir_all(&cline_db_dir).unwrap();
    let cline_db = cline_db_dir.join("sessions.db");
    assert!(run_python(
        "import sqlite3, sys; c=sqlite3.connect(sys.argv[1]); c.execute('CREATE TABLE other (x INT)'); c.commit(); c.close()",
        &cline_db
    ));

    // Must never panic on corrupt stores.
    let _ = discover_all_sessions(&home, None);

    // Cline per-item `success: false` error extraction
    let cline_sess = home.join(".cline/data/sessions/err_1");
    fs::create_dir_all(&cline_sess).unwrap();
    fs::write(
        cline_sess.join("err_1.json"),
        json!({ "session_id": "err_1", "cwd": "/tmp/x", "prompt": "Run test" }).to_string(),
    )
    .unwrap();
    fs::write(
        cline_sess.join("err_1.messages.json"),
        json!({
            "messages": [{
                "role": "user",
                "content": [{
                    "type": "tool_result",
                    "name": "run_commands",
                    "content": [{ "query": "false", "result": "exit status 1", "success": false }]
                }]
            }]
        })
        .to_string(),
    )
    .unwrap();
    let cline = discover_all_sessions(&home, Some("cline"));
    assert_eq!(cline.len(), 1);
    let tr = load_session_transcript(&cline[0]);
    assert_eq!(tr.recent_errors, vec!["exit status 1"]);

    // Unique short-ID expansion on colliding OpenCode `ses_*` prefixes
    let dummy = |id: &str| SessionMeta {
        agent: "opencode".to_string(),
        id: id.to_string(),
        directory: String::new(),
        title: String::new(),
        updated_unix_s: 0,
        step_count: 0,
        source_path: home.join("none"),
        tokens_in: 0,
        tokens_out: 0,
        tokens_cache_read: 0,
    };
    let ids = unique_short_ids(&[dummy("ses_d2ec11223344aabb"), dummy("ses_d2ec11223344ccdd")]);
    assert_ne!(ids[0], ids[1], "{ids:?}");
    assert!(ids[0].len() > 12, "{ids:?}");

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn xray_counts_showing_lines_only_on_generic_tool_outputs() {
    let home = std::env::temp_dir().join(format!("tkr-xray-lines-{:016x}", fastrand::u64(..)));
    let agy_dir = home.join(
        ".gemini/antigravity-cli/brain/aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee/.system_generated/logs",
    );
    fs::create_dir_all(&agy_dir).unwrap();
    let lines = [
        json!({
            "type": "GENERIC",
            "content": "Created At: 2026-12-30T10:00:00Z\nCompleted At: 2026-12-30T10:00:01Z\nShowing lines 1-420 of 420\nshortened"
        })
        .to_string(),
        json!({
            "type": "GENERIC",
            "content": "Created At: 2026-12-30T10:00:02Z\nShowing lines 1-40 of 420\nsmall slice"
        })
        .to_string(),
        json!({
            "type": "PLANNER_RESPONSE",
            "content": "Example header:\nShowing lines 1-500 of 500\nin prose must not count"
        })
        .to_string(),
    ];
    fs::write(agy_dir.join("transcript.jsonl"), lines.join("\n")).unwrap();

    let xr = build_xray_report(&home, 3650, Some("agy"));
    assert_eq!(xr.large_reads, 1, "{xr:?}");

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn handoff_hardening_budget_redaction_dedup_fences_and_cwd() {
    let home = std::env::temp_dir().join(format!("tkr-ho-hard-{:016x}", fastrand::u64(..)));
    let repo = home.join("repo");
    let sub = repo.join("src");
    let other_repo = home.join("other");
    fs::create_dir_all(&sub).unwrap();
    fs::create_dir_all(&other_repo).unwrap();

    // Initialize a real committed git repo so `git log -n 5 --oneline` appears even when clean.
    assert!(
        Command::new("git")
            .args(["init", "-q"])
            .current_dir(&repo)
            .status()
            .unwrap()
            .success()
    );
    fs::write(sub.join("lib.rs"), "pub fn ok() {}\n").unwrap();
    for args in [
        &["config", "user.email", "t@example.com"][..],
        &["config", "user.name", "Tester"][..],
        &["add", "."][..],
        &["commit", "-q", "-m", "feat: add ok helper"][..],
    ] {
        assert!(
            Command::new("git")
                .args(args)
                .current_dir(&repo)
                .status()
                .unwrap()
                .success()
        );
    }

    // 1. Tight budget (512 B) must stay <= 512 B and keep valid UTF-8.
    let mut turns = vec![tokrim::sessions::SessionTurn {
        role: "user",
        text: "GOAL_PINNED: fix token refresh".to_string(),
    }];
    for i in 0..10 {
        turns.push(tokrim::sessions::SessionTurn {
            role: "assistant",
            text: format!("middle step {i} {}", "x".repeat(400)),
        });
    }
    turns.push(tokrim::sessions::SessionTurn {
        role: "assistant",
        text: "LATEST_PINNED: cargo test passed".to_string(),
    });
    let tr = tokrim::sessions::SessionTranscript {
        git_branch: Some("main".to_string()),
        turns,
        files_modified: vec![sub.join("lib.rs").to_string_lossy().into_owned()],
        files_read: vec![sub.join("lib.rs").to_string_lossy().into_owned()],
        recent_errors: vec![
            "target content not found in the file; match exact whitespace".to_string(),
            "target content not found in the file; match exact whitespace".to_string(),
            "target content not found in the file; match exact whitespace".to_string(),
            "boom\n```rust\npanic!()\n```".to_string(),
        ],
        recent_commands: vec!["cargo test --locked".to_string()],
    };
    let meta = SessionMeta {
        agent: "claude".to_string(),
        id: "aaaa1111-2222-3333-4444-555566667777".to_string(),
        directory: repo.to_string_lossy().into_owned(),
        title: "Fix ghp_abcdefghijklmnopqrstuvwxyz123456 leak".to_string(),
        updated_unix_s: 1_767_225_500,
        step_count: 12,
        source_path: home.join("none"),
        tokens_in: 0,
        tokens_out: 0,
        tokens_cache_read: 0,
    };

    let tiny = build_handoff_brief(&meta, &tr, Some(&home), 1_767_225_600, 512, Some("codex"));
    assert!(
        tiny.len() <= 512,
        "budget exceeded: {} B\n{tiny}",
        tiny.len()
    );

    // 2. Normal 4k brief: pinned goal + newest turn, relative paths, git log, deduped errors, safe fence.
    let brief = build_handoff_brief(
        &meta,
        &tr,
        Some(&home),
        1_767_225_600,
        16_000,
        Some("codex"),
    );
    assert!(brief.contains("GOAL_PINNED"), "{brief}");
    assert!(brief.contains("LATEST_PINNED"), "{brief}");
    assert!(brief.contains("feat: add ok helper"), "{brief}");
    let norm_brief = brief.replace('\\', "/");
    assert!(norm_brief.contains("`src/lib.rs`"), "{brief}");
    assert!(!norm_brief.contains("~/repo/src/lib.rs"), "{brief}");
    assert!(brief.contains("(x3) target content not found"), "{brief}");
    assert!(
        brief.contains("````text"),
        "embedded ``` must widen fence:\n{brief}"
    );
    assert!(!brief.contains("ghp_abcd"), "{brief}");
    assert!(brief.contains("[REDACTED:GITHUB_TOKEN]"), "{brief}");

    // 3. CLI checks: redacted JSON title, `copied: false` with empty PATH, subdirectory cwd match,
    //    `agy` resume warning, and `windsurf` unsupported error.
    let claude_dir = home.join(".claude/projects/-repo");
    fs::create_dir_all(&claude_dir).unwrap();
    fs::write(
        claude_dir.join("1111aaaa-bbbb-cccc-dddd-eeeeeeeeeeee.jsonl"),
        json!({
            "type": "user",
            "cwd": repo.to_string_lossy(),
            "timestamp": "2026-12-30T10:00:00Z",
            "message": { "content": "Rotate ghp_abcdefghijklmnopqrstuvwxyz123456 now" }
        })
        .to_string(),
    )
    .unwrap();
    // Newer session in a completely unrelated repo
    let other_dir = home.join(".claude/projects/-other");
    fs::create_dir_all(&other_dir).unwrap();
    fs::write(
        other_dir.join("9999zzzz-bbbb-cccc-dddd-eeeeeeeeeeee.jsonl"),
        json!({
            "type": "user",
            "cwd": other_repo.to_string_lossy(),
            "timestamp": "2026-12-31T10:00:00Z",
            "message": { "content": "Unrelated newer task" }
        })
        .to_string(),
    )
    .unwrap();
    let agy_dir = home.join(
        ".gemini/antigravity-cli/brain/2222bbbb-cccc-dddd-eeee-ffffffffffff/.system_generated/logs",
    );
    fs::create_dir_all(&agy_dir).unwrap();
    fs::write(
        agy_dir.join("transcript.jsonl"),
        json!({
            "type": "USER_INPUT",
            "content": "<USER_REQUEST>Old agy task</USER_REQUEST>"
        })
        .to_string(),
    )
    .unwrap();

    let bin = env!("CARGO_BIN_EXE_tkr");
    let list_out = Command::new(bin)
        .args(["session", "list", "--json"])
        .env("HOME", &home)
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    let list_str = String::from_utf8_lossy(&list_out.stdout);
    assert!(
        !list_str.contains("ghp_abcd"),
        "list leaked secret:\n{list_str}"
    );
    assert!(list_str.contains("[REDACTED:GITHUB_TOKEN]"), "{list_str}");

    // Running `tkr handoff --copy --json` inside `<repo>/src` with empty PATH must:
    // (a) pick `<repo>` session, NOT newer unrelated `<other>`
    // (b) redact `title` in JSON
    // (c) emit `"copied": false` when no clipboard tool exists
    let ho_out = Command::new(bin)
        .args(["handoff", "--copy", "--json"])
        .current_dir(&sub)
        .env("HOME", &home)
        .env("PATH", "")
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    assert!(ho_out.status.success(), "{ho_out:?}");
    let ho_json: Value = serde_json::from_slice(&ho_out.stdout).unwrap();
    assert_eq!(ho_json["directory"], repo.to_string_lossy().as_ref());
    // On Unix, empty PATH disables wl-copy/xclip/xsel/pbcopy; on Windows, CreateProcess
    // still resolves clip.exe from System32 so verify JSON matches stderr outcome either way.
    let ho_err = String::from_utf8_lossy(&ho_out.stderr);
    #[cfg(unix)]
    assert_eq!(ho_json["copied"], json!(false));
    #[cfg(not(unix))]
    assert_eq!(
        ho_json["copied"],
        json!(ho_err.contains("copied brief")),
        "{ho_err}"
    );
    let _ = ho_err;
    assert!(!ho_json["title"].as_str().unwrap().contains("ghp_abcd"));
    assert!(
        ho_json["title"]
            .as_str()
            .unwrap()
            .contains("[REDACTED:GITHUB_TOKEN]")
    );

    let res_out = Command::new(bin)
        .args(["session", "resume", "2222bbbb"])
        .env("HOME", &home)
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    let res_err = String::from_utf8_lossy(&res_out.stderr);
    assert!(
        res_err.contains("only resumes the latest session"),
        "{res_err}"
    );

    let ws_out = Command::new(bin)
        .args(["handoff", "--agent", "windsurf"])
        .env("HOME", &home)
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    assert!(!ws_out.status.success());
    assert!(
        String::from_utf8_lossy(&ws_out.stderr).contains("unsupported"),
        "{ws_out:?}"
    );

    let _ = fs::remove_dir_all(&home);
}
