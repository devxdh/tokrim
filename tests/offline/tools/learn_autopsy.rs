//! Offline tests for `src/sessions/events.rs`, `tkr learn`, and `tkr autopsy`.

use std::fs;
use std::process::Command;

use serde_json::json;
use tokrim::autopsy::{
    build_autopsy_report, render_autopsy_html, render_autopsy_markdown, render_autopsy_svg,
};
use tokrim::learn::{
    LearnedFinding, analyze_timelines, audit_context_files, build_learn_report,
    classify_error_signature, detect_manifest_findings, evaluate_effectiveness,
    format_baseline_comment, format_deduped_rules, format_pure_rules_markdown, normalize_command,
    read_baseline_from_file, read_baseline_json, render_learn_prompt, render_learn_svg,
    repo_baseline_path, repo_rules_path, repo_store_key, write_baseline_json,
};
use tokrim::sessions::{EventKind, ToolCategory, discover_all_sessions, load_session_timeline};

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
fn normalize_command_strips_wrappers_and_ephemeral_paths() {
    assert_eq!(
        normalize_command(
            "TOKRIM_HOOK=1 tkr --max-bytes 9216 cargo clippy --all-targets --locked 2>&1"
        ),
        "cargo clippy --all-targets --locked"
    );
    assert_eq!(
        normalize_command("cd /home/dev/app && npm test 2>/dev/null || true"),
        "npm test"
    );
    assert_eq!(
        normalize_command("rtk git log -n 5 | head -n 20"),
        "git log -n 5"
    );
    assert_eq!(normalize_command("ls /tmp/tkr-bench-xyz123"), "ls <tmp>");
    assert_eq!(
        normalize_command("git show 0123456789abcdef0123456789abcdef01234567"),
        "git show <sha>"
    );
}

#[test]
fn learn_mines_swaps_loops_edits_truncations_and_redacts_secrets() {
    let home = std::env::temp_dir().join(format!("tkr-learn-test-{:016x}", fastrand::u64(..)));
    let agy_logs = home.join(
        ".gemini/antigravity-cli/brain/aaaa1111-2222-3333-4444-555566667777/.system_generated/logs",
    );
    let claude_dir = home.join(".claude/projects/-home-dev-app");
    fs::create_dir_all(&agy_logs).unwrap();
    fs::create_dir_all(&claude_dir).unwrap();

    let fake_tok = format!("ghp_{}", "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6");

    // 1. AGY session: npm test fails -> pnpm test succeeds twice, edit mismatch twice, large read, secret marker
    let agy_lines = [
        json!({
            "step_index": 0,
            "type": "USER_INPUT",
            "created_at": "2026-12-30T10:00:00Z",
            "content": "<USER_REQUEST>Run tests and fix src/app.ts</USER_REQUEST>"
        })
        .to_string(),
        json!({
            "step_index": 1,
            "type": "PLANNER_RESPONSE",
            "created_at": "2026-12-30T10:00:02Z",
            "model": "test-model",
            "input_tokens": 1200,
            "cache_read_tokens": 400,
            "output_tokens": 90,
            "tool_calls": [
                { "name": "run_command", "args": { "CommandLine": format!("npm test # {fake_tok}") } },
                { "name": "read_file", "args": { "Path": "/home/dev/app/src/app.ts" } }
            ]
        })
        .to_string(),
        json!({
            "step_index": 2,
            "type": "GENERIC",
            "status": "DONE",
            "content": "Created At: 2026-12-30T10:00:02Z\nCompleted At: 2026-12-30T10:00:05Z\nCommand exited with code 1.\n\nCommand output:\nERR! [REDACTED:GITHUB_TOKEN] missing script"
        })
        .to_string(),
        json!({
            "step_index": 3,
            "type": "GENERIC",
            "status": "DONE",
            "content": "Showing lines 1-420 of 420\nconst msg = \"output truncated\";"
        })
        .to_string(),
        json!({
            "step_index": 4,
            "type": "PLANNER_RESPONSE",
            "created_at": "2026-12-30T10:00:06Z",
            "input_tokens": 1500,
            "output_tokens": 40,
            "tool_calls": [
                { "name": "run_command", "args": { "CommandLine": "pnpm test" } }
            ]
        })
        .to_string(),
        json!({
            "step_index": 5,
            "type": "GENERIC",
            "status": "DONE",
            "content": "Command exited with code 0.\n\nall passed"
        })
        .to_string(),
        json!({
            "step_index": 6,
            "type": "PLANNER_RESPONSE",
            "tool_calls": [
                { "name": "edit_file", "args": { "Path": "/home/dev/app/src/app.ts" } }
            ]
        })
        .to_string(),
        json!({
            "step_index": 7,
            "type": "GENERIC",
            "status": "ERROR",
            "error": "target content not found in file",
            "content": "target content not found in file"
        })
        .to_string(),
        json!({
            "step_index": 8,
            "type": "PLANNER_RESPONSE",
            "tool_calls": [
                { "name": "read_file", "args": { "Path": "/home/dev/app/src/app.ts" } }
            ]
        })
        .to_string(),
        json!({
            "step_index": 9,
            "type": "GENERIC",
            "status": "DONE",
            "content": "Showing lines 1-350 of 420\nbody"
        })
        .to_string(),
        json!({
            "step_index": 10,
            "type": "PLANNER_RESPONSE",
            "tool_calls": [
                { "name": "edit_file", "args": { "Path": "/home/dev/app/src/app.ts" } }
            ]
        })
        .to_string(),
        json!({
            "step_index": 11,
            "type": "GENERIC",
            "status": "ERROR",
            "error": "target content not found in file",
            "content": "target content not found in file"
        })
        .to_string(),
    ];
    fs::write(agy_logs.join("transcript.jsonl"), agy_lines.join("\n")).unwrap();

    // 2. Claude session: npm test fails -> pnpm test succeeds, plus truncated curl output
    let claude_lines = [
        json!({
            "type": "user",
            "cwd": "/home/dev/app",
            "gitBranch": "feat/learn",
            "timestamp": "2026-12-30T11:00:00Z",
            "message": { "content": "Verify tests" }
        })
        .to_string(),
        json!({
            "type": "assistant",
            "timestamp": "2026-12-30T11:00:02Z",
            "message": {
                "model": "claude-test",
                "usage": { "input_tokens": 900, "cache_read_input_tokens": 300, "output_tokens": 110 },
                "content": [
                    { "type": "tool_use", "id": "tu_1", "name": "Bash", "input": { "command": "npm test" } }
                ]
            }
        })
        .to_string(),
        json!({
            "type": "user",
            "timestamp": "2026-12-30T11:00:03Z",
            "message": {
                "content": [
                    { "type": "tool_result", "tool_use_id": "tu_1", "is_error": true, "content": "Exit code 1\nnpm ERR! use pnpm" }
                ]
            }
        })
        .to_string(),
        json!({
            "type": "assistant",
            "timestamp": "2026-12-30T11:00:05Z",
            "message": {
                "content": [
                    { "type": "tool_use", "id": "tu_2", "name": "Bash", "input": { "command": "pnpm test" } }
                ]
            }
        })
        .to_string(),
        json!({
            "type": "user",
            "timestamp": "2026-12-30T11:00:06Z",
            "message": {
                "content": [
                    { "type": "tool_result", "tool_use_id": "tu_2", "is_error": false, "content": "ok\n... [truncated 20000 bytes]" }
                ]
            }
        })
        .to_string(),
    ];
    fs::write(
        claude_dir.join("bbbb1111-2222-3333-4444-555566667777.jsonl"),
        claude_lines.join("\n"),
    )
    .unwrap();

    let report = build_learn_report(&home, 3650, None, None, 2, 10);
    assert_eq!(report.sessions_scanned, 2, "{report:?}");
    assert!(report.total_errors >= 4, "{}", report.total_errors);
    assert_eq!(report.total_truncations, 1);

    // Must detect npm test -> pnpm test substitution across harnesses.
    assert!(
        report.findings.iter().any(|f| f.category == "swap"
            && f.rule.contains("pnpm test")
            && f.rule.contains("npm test")),
        "missing swap finding: {:?}",
        report.findings
    );
    // Must detect edit mismatch hotspot on app.ts.
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.category == "edit-loop" && f.evidence.contains("triggered re-read")),
        "missing edit-loop finding: {:?}",
        report.findings
    );
    // Must detect repeated full reads >= 300 lines.
    assert!(
        report.findings.iter().any(|f| f.category == "full-read"),
        "missing full-read finding: {:?}",
        report.findings
    );
    // Must never leak raw secret anywhere in report or SVG.
    let json_str = serde_json::to_string(&report).unwrap();
    let svg = render_learn_svg(&report);
    assert!(!json_str.contains(&fake_tok));
    assert!(!svg.contains(&fake_tok));
    assert!(svg.starts_with("<svg ") && svg.contains("tkr learn"));

    // Verify AGY parallel FIFO pairing + duration + tokens via autopsy.
    let metas = discover_all_sessions(&home, Some("agy"));
    assert_eq!(metas.len(), 1);
    let tl = load_session_timeline(&metas[0]);
    assert!(tl.has_token_metrics);
    assert_eq!(tl.total_input_tokens, 2700);
    let first_shell = tl
        .events
        .iter()
        .find_map(|e| match &e.kind {
            EventKind::Tool(t) if t.category == ToolCategory::Shell => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(first_shell.exit_code, Some(1));
    assert!(first_shell.is_error);
    assert_eq!(first_shell.duration_ms, Some(3_000));
    assert!(first_shell.secret_redacted);

    let auto = build_autopsy_report(&tl, Some(&home), 1_800_000_000);
    assert_eq!(auto.errors, 3);
    assert_eq!(auto.redaction_count, 1);
    assert!(auto.loops >= 1);

    let html = render_autopsy_html(&auto);
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains("Tool Waterfall"));
    assert!(!html.contains(&fake_tok), "raw secret leaked in HTML");
    assert!(
        !html.contains("https://"),
        "HTML must stay zero-CDN/offline"
    );

    let auto_svg = render_autopsy_svg(&auto);
    assert!(auto_svg.starts_with("<svg ") && auto_svg.contains("tkr autopsy"));
    assert!(!auto_svg.contains(&fake_tok), "raw secret leaked in SVG");

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn autopsy_html_escapes_script_breakout_and_opencode_reads_exit_metadata() {
    let home = std::env::temp_dir().join(format!("tkr-opencode-auto-{:016x}", fastrand::u64(..)));
    let oc_db = home.join(".local/share/opencode/opencode.db");
    fs::create_dir_all(oc_db.parent().unwrap()).unwrap();

    let created = run_python(
        r#"
import json, sqlite3, sys
con = sqlite3.connect(sys.argv[1])
con.execute("CREATE TABLE session_v2 (id TEXT, directory TEXT, title TEXT, time_updated INTEGER, tokens_input INTEGER, tokens_output INTEGER, tokens_cache_read INTEGER)")
con.execute("CREATE TABLE session_part (session_id TEXT, type TEXT, time_created INTEGER, data TEXT)")
con.execute("INSERT INTO session_v2 VALUES ('ses_evil1234', '/repo', 'Check </script><script>alert(1)</script>', 1767225600000, 100, 50, 20)")
p1 = json.dumps({"name": "shell", "state": {"status": "completed", "input": {"command": "pytest"}, "metadata": {"exit": 1}, "content": "1 failed"}})
p2 = json.dumps({"name": "shell", "state": {"status": "error", "input": {"command": "pytest"}, "error": {"type": "tool.execution", "message": "failed again"}}})
p3 = json.dumps({"name": "shell", "state": {"status": "completed", "input": {"command": "uv run pytest"}, "metadata": {"exit": 0}, "content": "ok"}})
con.execute("INSERT INTO session_part VALUES ('ses_evil1234', 'tool', 1767225601000, ?)", (p1,))
con.execute("INSERT INTO session_part VALUES ('ses_evil1234', 'tool', 1767225602000, ?)", (p2,))
con.execute("INSERT INTO session_part VALUES ('ses_evil1234', 'tool', 1767225603000, ?)", (p3,))
con.commit()
con.close()
"#,
        &oc_db,
    );
    if !created {
        let _ = fs::remove_dir_all(&home);
        return;
    }

    let metas = discover_all_sessions(&home, Some("opencode"));
    assert_eq!(metas.len(), 1);
    let tl = load_session_timeline(&metas[0]);
    assert_eq!(tl.tool_count(), 3);
    assert_eq!(tl.error_count(), 2);

    let learn = analyze_timelines(std::slice::from_ref(&tl), 30, None, 1, 10);
    assert!(
        learn
            .findings
            .iter()
            .any(|f| f.category == "swap" && f.rule.contains("uv run pytest")),
        "{:?}",
        learn.findings
    );

    let auto = build_autopsy_report(&tl, Some(&home), 1_767_225_700);
    assert_eq!(auto.errors, 2);
    assert_eq!(auto.loops, 1);

    let html = render_autopsy_html(&auto);
    assert!(
        !html.contains("</script><script>alert(1)</script>"),
        "unescaped script tag breakout!"
    );
    assert!(
        html.contains("<\\/script><script>alert(1)<\\/script>") || html.contains("&lt;/script&gt;")
    );
    let md = render_autopsy_markdown(&auto);
    assert!(md.contains("tkr autopsy") && md.contains("Tool calls:"));

    // Compact serialization omits false/zero optional fields.
    assert!(!html.contains("\"is_raw_recall\":false"));
    assert!(!html.contains("\"secret_redacted\":false"));

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn audit_context_files_detects_bloat_and_ghost_paths_outside_fences() {
    let dir = std::env::temp_dir().join(format!("tkr-ctx-audit-{:016x}", fastrand::u64(..)));
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/live.rs"), "pub fn ok() {}\n").unwrap();

    let mut content = String::from(
        "Read `src/live.rs` and `src/deleted_old.rs`.\n\
         ```md\n\
         Example `src/in_fence_ignored.rs`\n\
         ```\n",
    );
    for i in 0..160 {
        content.push_str(&format!("- rule {i}\n"));
    }
    fs::write(dir.join("AGENTS.md"), content).unwrap();

    let audits = audit_context_files(&dir);
    assert_eq!(audits.len(), 1);
    let a = &audits[0];
    assert_eq!(a.path, "AGENTS.md");
    assert!(a.bloated);
    assert_eq!(a.ghost_paths, vec!["src/deleted_old.rs".to_string()]);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn learn_insights_dedup_errors_manifests_prompt_and_baseline() {
    // 1. Dedup repetitive edit-loop and full-read findings into one rule each.
    let fake_finding = |cat: &str, title: &str, rule: &str, occ: usize| LearnedFinding {
        category: cat.to_string(),
        title: title.to_string(),
        occurrences: occ,
        session_count: 1,
        agents: std::collections::BTreeMap::new(),
        est_wasted_tokens: 1000,
        evidence: "ev".to_string(),
        rule: rule.to_string(),
        example_session: "abc12345".to_string(),
    };
    let list = vec![
        fake_finding("edit-loop", "Edit mismatch hotspot: `src/a.rs`", "r1", 3),
        fake_finding("edit-loop", "Edit mismatch hotspot: `src/b.rs`", "r2", 2),
        fake_finding("full-read", "Repeated full read: `src/c.rs`", "r3", 4),
        fake_finding("full-read", "Repeated full read: `src/d.rs`", "r4", 2),
    ];
    let block = format_deduped_rules(&list, false, 5);
    assert_eq!(block.lines().count(), 2, "{block}");
    assert!(block.contains("`src/a.rs` (3x)") && block.contains("`src/b.rs` (2x)"));
    assert!(block.contains("`src/c.rs` (4x)") && block.contains("`src/d.rs` (2x)"));

    // 2. Error signature clustering.
    let py =
        classify_error_signature("pytest", "ModuleNotFoundError: No module named 'httpx'").unwrap();
    assert!(py.2.contains("uv run") && py.2.contains("httpx"));
    let bin = classify_error_signature("rg", "bash: rg: command not found").unwrap();
    assert!(bin.2.contains("PATH"));
    let port = classify_error_signature("npm", "Error: listen EADDRINUSE :::3000").unwrap();
    assert!(port.1.contains("EADDRINUSE"));

    // 3. Manifest-backed repo hints.
    let dir = std::env::temp_dir().join(format!("tkr-manifest-{:016x}", fastrand::u64(..)));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("pnpm-lock.yaml"), "lockfileVersion: 9.0\n").unwrap();
    fs::write(dir.join("uv.lock"), "version = 1\n").unwrap();
    let failed = vec![
        (
            "agy".to_string(),
            "11111111".to_string(),
            "npm test".to_string(),
            "ERR".to_string(),
        ),
        (
            "claude".to_string(),
            "22222222".to_string(),
            "pytest".to_string(),
            "No module named foo".to_string(),
        ),
    ];
    let m_hits = detect_manifest_findings(&dir, &failed);
    assert_eq!(m_hits.len(), 2, "{m_hits:?}");
    assert!(m_hits.iter().any(|f| f.rule.contains("pnpm-lock.yaml")));
    assert!(m_hits.iter().any(|f| f.rule.contains("uv.lock")));

    // 4. Baseline round-trip & stale-rule detection.
    let agents_md = dir.join("AGENTS.md");
    let baseline_comment = format_baseline_comment(1_767_225_600, 12, 4);
    let tagged = format!(
        "<!-- tokrim-learned:start version=test -->\n## Learned Guardrails\n{baseline_comment}- Use `pnpm` instead of `npm`.\n- Fix `src/gone_hotspot.rs`.\n<!-- tokrim-learned:end -->\n"
    );
    fs::write(&agents_md, tagged).unwrap();
    let parsed = read_baseline_from_file(&agents_md).expect("baseline parsed");
    assert_eq!(parsed.errors, 12);
    assert_eq!(parsed.edit_mismatches, 4);
    let eff = evaluate_effectiveness(&parsed, 3, 1, &m_hits, 1_767_312_000);
    assert_eq!(eff.curr_errors, 3);
    assert!(
        eff.stale_rules
            .iter()
            .any(|r| r.contains("gone_hotspot.rs")),
        "{eff:?}"
    );
    assert!(!eff.stale_rules.iter().any(|r| r.contains("pnpm")));

    // 5. Prompt export includes redacted receipts and instructions without raw secrets.
    let mut rep = analyze_timelines(&[], 30, Some("demo".to_string()), 1, 10);
    let fake_secret = format!("ghp_{}", "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6");
    rep.findings.push(fake_finding(
        "error-sig",
        &format!("Leak {fake_secret}"),
        "rule",
        2,
    ));
    rep.effectiveness = Some(eff);
    let prompt = render_learn_prompt(&rep);
    assert!(prompt.contains("at most 5 short, concrete rules"));
    assert!(
        !prompt.contains(&fake_secret),
        "raw secret leaked in prompt"
    );

    // 6. User-level store paths & pure Markdown rules + JSON baseline round-trip.
    let store = dir.join("store");
    let fake_repo = dir.join("My Cool Repo");
    let key1 = repo_store_key(&fake_repo);
    let key2 = repo_store_key(&fake_repo);
    assert_eq!(key1, key2);
    assert!(key1.starts_with("my-cool-repo-"), "{key1}");
    let rules_p = repo_rules_path(&store, &fake_repo);
    let base_p = repo_baseline_path(&store, &fake_repo);
    let pure = format_pure_rules_markdown(&block);
    assert!(
        !pure.contains("<!--"),
        "pure rules must have no HTML comments"
    );
    write_baseline_json(&base_p, &parsed).unwrap();
    let roundtrip = read_baseline_json(&base_p).unwrap();
    assert_eq!(roundtrip, parsed);
    assert!(rules_p.ends_with(format!("{key1}.md")));

    // Cross-platform Windows drive-letter normalization produces identical keys.
    assert_eq!(
        repo_store_key(std::path::Path::new(r"C:\Users\Dev\MyRepo\")),
        repo_store_key(std::path::Path::new("c:/Users/Dev/MyRepo"))
    );

    let _ = fs::remove_dir_all(&dir);
}
