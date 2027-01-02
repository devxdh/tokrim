//! Offline tests for the shell lexer, Claude Code permission guard,
//! content-addressed `.raw` spill filenames, and base64 folding.

use std::fs;

use crate::common::temp_dir;
use tokrim::hook;
use tokrim::hook::permissions::{PermissionVerdict, check_claude_permissions};
use tokrim::router::JsonProfile;
use tokrim::spill::{SpillConfig, maybe_spill};
use tokrim::transformer::base64;
use tokrim::transformer::json::JsonTransformer;
use tokrim::transformer::logs::LogsTransformer;
use tokrim::transformer::{TransformContext, Transformer};

#[test]
fn hook_lexer_rejects_command_substitution_and_preserves_quoted_ops() {
    // Quoted operators inside a single command are never split.
    assert_eq!(
        hook::rewrite_command(r#"rg -n "foo && bar" src/"#).as_deref(),
        Some(r#"tkr rg -n "foo && bar" src/"#)
    );
    // Double-quoted command substitution and backticks must never be rewritten.
    assert_eq!(hook::rewrite_command(r#"git log -n "$(echo 5)""#), None);
    assert_eq!(hook::rewrite_command("git log -n `echo 5`"), None);
    // Line continuations defer safely on rewrite path.
    assert_eq!(hook::rewrite_command("git \\\nstatus"), None);
    // Unquoted safe && chain still rewrites each eligible segment.
    assert_eq!(
        hook::rewrite_command("git status && cargo test --locked").as_deref(),
        Some("tkr git status && tkr cargo test --locked")
    );
}

#[test]
fn claude_permission_guard_enforces_deny_defer_ask_and_allow() {
    let home = temp_dir("perm-home");
    let cwd = temp_dir("perm-cwd");
    fs::create_dir_all(home.join(".claude")).unwrap();
    fs::write(
        home.join(".claude").join("settings.json"),
        r#"{
  "permissions": {
    "deny": ["Bash(curl *internal*)", "Bash(rm -rf:*)"],
    "ask": ["Bash(gh api:*)"],
    "allow": ["Bash(git status)", "Bash(cargo test:*)"]
  }
}"#,
    )
    .unwrap();

    // Direct deny match
    assert_eq!(
        check_claude_permissions(
            "curl -sL https://internal.corp/api",
            Some(&home),
            Some(&cwd)
        ),
        PermissionVerdict::Deny
    );
    // Deny inside a chain beats allow
    assert_eq!(
        check_claude_permissions("git status && rm -rf /tmp/foo", Some(&home), Some(&cwd)),
        PermissionVerdict::Deny
    );
    // Deny hidden inside a `bash -c` wrapper defers safely
    assert_eq!(
        check_claude_permissions(
            r#"bash -c "git status && rm -rf /tmp/foo""#,
            Some(&home),
            Some(&cwd)
        ),
        PermissionVerdict::Defer
    );
    // Deny hidden behind a backslash-newline continuation defers safely
    assert_eq!(
        check_claude_permissions("rm \\\n-rf /tmp/foo", Some(&home), Some(&cwd)),
        PermissionVerdict::Defer
    );
    // Explicit ask rule preserves Ask verdict
    assert_eq!(
        check_claude_permissions("gh api repos/devxdh/tokrim", Some(&home), Some(&cwd)),
        PermissionVerdict::Ask
    );
    // Explicit allow rule returns Allow
    assert_eq!(
        check_claude_permissions("cargo test --locked", Some(&home), Some(&cwd)),
        PermissionVerdict::Allow
    );
    // Allow requires every command in the chain to match an allow rule
    assert_eq!(
        check_claude_permissions("git status && cargo test --locked", Some(&home), Some(&cwd)),
        PermissionVerdict::Allow
    );
    assert_eq!(
        check_claude_permissions("git status && make deploy", Some(&home), Some(&cwd)),
        PermissionVerdict::Default
    );
    // `2>&1` is part of the command, not a separator, and must not hide what follows it
    assert_eq!(
        check_claude_permissions("cargo test 2>&1", Some(&home), Some(&cwd)),
        PermissionVerdict::Allow
    );
    assert_eq!(
        check_claude_permissions("cargo test 2>&1>/dev/null", Some(&home), Some(&cwd)),
        PermissionVerdict::Allow
    );
    assert_eq!(
        check_claude_permissions(
            "cargo test 2>&1>/dev/null && make deploy",
            Some(&home),
            Some(&cwd)
        ),
        PermissionVerdict::Default
    );
    assert_eq!(
        check_claude_permissions(
            "cargo test 2>&1 && rm -rf /tmp/foo",
            Some(&home),
            Some(&cwd)
        ),
        PermissionVerdict::Deny
    );
    assert_eq!(
        check_claude_permissions("cargo test 2>&1& rm -rf /tmp/foo", Some(&home), Some(&cwd)),
        PermissionVerdict::Deny
    );
    // Unmatched command returns Default
    assert_eq!(
        check_claude_permissions("git log -n 5", Some(&home), Some(&cwd)),
        PermissionVerdict::Default
    );

    let _ = fs::remove_dir_all(&home);
    let _ = fs::remove_dir_all(&cwd);
}

#[test]
fn spill_filenames_are_content_addressed_and_deduplicated() {
    let dir = temp_dir("cas-spill");
    let cfg = SpillConfig {
        dir: dir.clone(),
        min_raw_bytes: 100,
        min_saved_bytes: 50,
        max_output_bytes: 20_480,
        ttl_secs: 3600,
        pointer_on_stdout: true,
        cap_utf8_on_overflow: true,
    };

    let raw_a = "line\n".repeat(100);
    let raw_b = "other\n".repeat(100);
    let compacted = b"ok\n";

    let first = maybe_spill(raw_a.as_bytes(), compacted, "cargo", &cfg).unwrap();
    let second = maybe_spill(raw_a.as_bytes(), compacted, "cargo", &cfg).unwrap();
    let third = maybe_spill(raw_b.as_bytes(), compacted, "cargo", &cfg).unwrap();

    assert_eq!(first.spill_path, second.spill_path);
    assert_eq!(first.pointer, second.pointer);
    assert_ne!(first.spill_path, third.spill_path);

    // Only 2 `.raw` files on disk (raw_a deduplicated).
    let raw_count = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "raw"))
        .count();
    assert_eq!(raw_count, 2);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn base64_elide_compacts_json_logs_and_respects_code_fences_and_utf8() {
    let b64_chunk = "AbCdEfGh01234567+/".repeat(100); // 1800 chars, mixed case + digits
    let data_uri = format!("data:image/png;base64,{b64_chunk}");

    // 1. JSON stays 100% valid JSON while eliding embedded base64 strings.
    let json_in = serde_json::json!({
        "name": "screenshot",
        "img": data_uri,
        "blob": b64_chunk,
        "short_sha": "deadbeef0123456789abcdef",
        "dashes": "a".repeat(2000)
    })
    .to_string();
    let ctx = TransformContext {
        tool: "curl",
        args: &[],
    };
    let json_res = JsonTransformer {
        profile: JsonProfile::Generic,
    }
    .transform(json_in.as_bytes(), &ctx);
    let parsed: serde_json::Value = serde_json::from_slice(&json_res.output).unwrap();
    assert!(
        parsed["img"]
            .as_str()
            .unwrap()
            .starts_with("[base64: image/png, ")
    );
    assert!(parsed["blob"].as_str().unwrap().starts_with("[base64: "));
    assert_eq!(parsed["short_sha"], "deadbeef0123456789abcdef");
    // Monotonous `aaa...` is NOT mistaken for real base64.
    assert_eq!(parsed["dashes"].as_str().unwrap().len(), 2000);

    // 2. Markdown elision preserves fenced code blocks verbatim.
    let md = format!("Before {data_uri}\n```text\n{data_uri}\n```\nAfter {b64_chunk}\n");
    let md_out = base64::elide_markdown_outside_code_fences(&md);
    assert!(md_out.contains("Before [base64: image/png, "));
    assert!(md_out.contains(&format!("```text\n{data_uri}\n```")));
    assert!(md_out.contains("After [base64: "));

    // 3. Multi-byte UTF-8 near the 96-byte data-URI scan boundary never panics.
    let utf8_tricky = format!("data:text/{};base64,{}", "é".repeat(50), b64_chunk);
    let _ = base64::elide(&utf8_tricky);

    // 4. Logs elide giant base64 dumps on a log line.
    let log_in = format!("INFO screenshot={data_uri}\nERROR failed to render\n");
    let log_res = LogsTransformer.transform(log_in.as_bytes(), &ctx);
    let log_out = String::from_utf8(log_res.output).unwrap();
    assert!(log_out.contains("[base64: image/png, "));
    assert!(log_out.contains("ERROR failed to render"));

    // 5. RFC 2045 / GitHub 60-char line-wrapped base64 folds cleanly too.
    let wrapped: String = (0..22)
        .map(|i| {
            format!(
                "TUlUIExpY2Vuc2UgQ29weXJpZ2h0IDIwMjYgVG9raW8gQ29udHJpYnV0b3{:02}\n",
                i
            )
        })
        .collect();
    assert!(wrapped.len() >= 1200);
    let wrapped_out = base64::elide(&wrapped);
    assert!(
        wrapped_out.starts_with("[base64: "),
        "expected wrapped base64 to fold, got: {wrapped_out}"
    );

    // Wrapped blocks in Markdown/HTML fold outside fences and stay intact inside them.
    let md_wrapped = format!("License:\n{wrapped}\nDone.\n");
    let md_wrapped_out = base64::elide_markdown_outside_code_fences(&md_wrapped);
    assert!(
        md_wrapped_out.contains("[base64: "),
        "expected wrapped markdown base64 to fold, got: {md_wrapped_out}"
    );
    assert!(md_wrapped_out.contains("License:\n"));
    assert!(md_wrapped_out.contains("Done.\n"));
    let fenced_wrapped = format!("```text\n{wrapped}```\n");
    assert_eq!(
        base64::elide_markdown_outside_code_fences(&fenced_wrapped),
        fenced_wrapped,
        "fenced wrapped base64 must be preserved verbatim"
    );
    // Unclosed code fence at EOF must also be preserved verbatim.
    let unclosed_fence = format!("```text\n{wrapped}");
    assert_eq!(
        base64::elide_markdown_outside_code_fences(&unclosed_fence),
        unclosed_fence,
        "unclosed fence payload at EOF must not be elided"
    );
}

#[test]
fn dedup_strips_calm_passing_pointer_with_varying_raw_hash() {
    use tokrim::dedup::{DedupConfig, DedupInput, DedupOutcome, apply_dedup};

    let dir = temp_dir("dedup-calm-ptr");
    let cfg = DedupConfig {
        dir: dir.clone(),
        session_id: "sess-calm".to_string(),
        ttl_secs: 600,
        max_streak: 2,
        min_raw_bytes: 512,
    };
    let args = vec!["test".to_string(), "--locked".to_string()];
    let run1 = b"ok: 203 passed, 0 failed\n[tkr: 207 passing lines hidden | raw: /tmp/cargo-aaaa1111.raw]\nok (0.32s)\n";
    let run2 = b"ok: 203 passed, 0 failed\n[tkr: 207 passing lines hidden | raw: /tmp/cargo-bbbb2222.raw]\nok (0.33s)\n";

    let first = apply_dedup(
        &cfg,
        &DedupInput {
            cwd: "/repo",
            tool: "cargo",
            args: &args,
            exit_code: 0,
            raw_bytes: 18_000,
            compacted_stdout: run1,
            compacted_stderr: b"",
        },
    );
    assert_eq!(first, DedupOutcome::Full);

    let second = apply_dedup(
        &cfg,
        &DedupInput {
            cwd: "/repo",
            tool: "cargo",
            args: &args,
            exit_code: 0,
            raw_bytes: 18_000,
            compacted_stdout: run2,
            compacted_stderr: b"",
        },
    );
    assert!(
        matches!(second, DedupOutcome::Unchanged { .. }),
        "expected Unchanged across varying calm pointer hashes, got: {second:?}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn hook_rewrites_clean_siblings_around_balanced_command_substitution() {
    use tokrim::hook::rewrite_command;

    // Balanced `$(...)` inside echo skips ONLY that segment while compacting sibling find/rg.
    let cmd = r#"echo "COUNT=$(find src/cmds -maxdepth 1 -type d | wc -l)" && find src/cmds -type d && rg -n "ANTIGRAVITY" src/"#;
    let rewritten = rewrite_command(cmd).expect("expected sibling segments to rewrite");
    assert!(
        rewritten.contains(r#"echo "COUNT=$(find src/cmds -maxdepth 1 -type d | wc -l)""#),
        "echo substitution segment must stay untouched: {rewritten}"
    );
    assert!(
        rewritten.contains("tkr find src/cmds -type d"),
        "{rewritten}"
    );
    assert!(
        rewritten.contains(r#"tkr rg -n "ANTIGRAVITY" src/"#),
        "{rewritten}"
    );

    // Unclosed `$(...)` must still fail closed (`None`).
    assert!(rewrite_command(r#"echo "$(find src/" && rg foo src/"#).is_none());
    // Backticks inside double quotes still fail closed (`None`).
    assert!(rewrite_command(r#"echo "`id`" && rg foo src/"#).is_none());
}
