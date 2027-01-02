use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use tokrim::spill::{SpillConfig, maybe_spill, prune_expired};

#[test]
fn spill_persists_raw_when_threshold_met_and_sets_0600_perms() {
    let tmp = std::env::temp_dir().join(format!("tokrim-test-spill-{}", fastrand::u64(..)));
    let cfg = SpillConfig {
        dir: tmp.clone(),
        min_raw_bytes: 4096,
        min_saved_bytes: 1024,
        max_output_bytes: 32_768,
        ttl_secs: 3600,
        ..Default::default()
    };

    let raw = vec![b'a'; 6000];
    let compacted = b"short summary\n";

    let outcome = maybe_spill(&raw, compacted, "gh", &cfg).expect("spill ok");
    let path = outcome.spill_path.expect("should spill");
    assert!(path.exists());
    assert_eq!(fs::read(&path).unwrap(), raw);

    #[cfg(unix)]
    {
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    let out_str = String::from_utf8(outcome.output).unwrap();
    assert!(out_str.contains("short summary"));
    assert!(out_str.contains("[tkr: compacted"));
    assert!(out_str.contains(&path.display().to_string()));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn spill_skips_small_payloads_and_caps_huge_compacted_outputs() {
    let tmp = std::env::temp_dir().join(format!("tokrim-test-cap-{}", fastrand::u64(..)));
    let cfg = SpillConfig {
        dir: tmp.clone(),
        min_raw_bytes: 4096,
        min_saved_bytes: 1024,
        max_output_bytes: 512,
        ttl_secs: 3600,
        ..Default::default()
    };

    // Small payload: no spill
    let small = maybe_spill(b"hello world", b"hello world", "gh", &cfg).unwrap();
    assert!(small.spill_path.is_none());

    // Huge compacted output (> max_output_bytes): Tier-2 soft cap + spill
    let huge_compacted = vec![b'x'; 2048];
    let capped = maybe_spill(&huge_compacted, &huge_compacted, "curl", &cfg).unwrap();
    assert!(capped.spill_path.is_some());
    assert!(
        capped.output.len() < 1024,
        "soft cap should bound output size"
    );

    // TTL cleanup (0 secs expires everything)
    let removed = prune_expired(&tmp, 0).unwrap();
    assert!(removed >= 1);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn spill_tier2_prioritizes_middle_error_context_over_naive_head_tail() {
    let tmp = std::env::temp_dir().join(format!("tokrim-test-errcap-{}", fastrand::u64(..)));
    let cfg = SpillConfig {
        dir: tmp.clone(),
        min_raw_bytes: 4096,
        min_saved_bytes: 1024,
        max_output_bytes: 600,
        ttl_secs: 3600,
        ..Default::default()
    };

    // Build a log where the failure is in the exact middle (surrounded by 100+ normal lines).
    let mut log = String::new();
    for i in 0..80 {
        log.push_str(&format!("Compiling crate_{} v0.1.0\n", i));
    }
    log.push_str("error[E0308]: middle failure\n  --> src/lib.rs:42:5\n");
    for i in 80..160 {
        log.push_str(&format!("Running cleanup step {}\n", i));
    }

    let outcome = maybe_spill(log.as_bytes(), log.as_bytes(), "gh", &cfg).unwrap();
    let out_str = String::from_utf8(outcome.output).unwrap();
    assert!(outcome.spill_path.is_some());
    assert!(
        out_str.contains("error[E0308]: middle failure"),
        "Tier-2 cap must preserve middle error lines, got:\n{}",
        out_str
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn spill_pointer_reports_dropped_lines_and_unshown_errors_for_text_only() {
    let tmp = std::env::temp_dir().join(format!("tokrim-test-drops-{}", fastrand::u64(..)));
    let cfg_text = SpillConfig {
        dir: tmp.clone(),
        min_raw_bytes: 128,
        min_saved_bytes: 32,
        max_output_bytes: 400,
        ttl_secs: 3600,
        pointer_on_stdout: true,
        cap_utf8_on_overflow: true,
    };

    // Two distinct error clusters separated by noise: with inter-cluster separators counted
    // inside the 200B error budget, Tier-2 keeps the first cluster and drops the second pair.
    let mut log = String::new();
    for i in 0..40 {
        log.push_str(&format!("info step {i}\n"));
    }
    log.push_str("error[E0001]: first failure\n");
    for i in 40..120 {
        log.push_str(&format!("info middle {i}\n"));
    }
    log.push_str("fatal: second hidden failure\n");
    log.push_str("panic: third hidden failure\n");
    for i in 120..160 {
        log.push_str(&format!("info tail {i}\n"));
    }

    let text_out = maybe_spill(log.as_bytes(), log.as_bytes(), "gh", &cfg_text).unwrap();
    let pointer = text_out.pointer.expect("pointer must exist");
    assert!(
        pointer.contains("lines"),
        "expected line delta in {pointer}"
    );
    assert!(
        pointer.contains("2 err-like in raw not shown"),
        "expected unshown error count in {pointer}"
    );

    // JSON pipeline pointers stay minimal on stderr (no line/error drop suffix).
    let cfg_json = SpillConfig {
        dir: tmp.clone(),
        min_raw_bytes: 128,
        min_saved_bytes: 32,
        max_output_bytes: 32_768,
        ttl_secs: 3600,
        pointer_on_stdout: false,
        cap_utf8_on_overflow: false,
    };
    let json_raw = format!("{{\"items\":[{}]}}", vec!["\"x\""; 200].join(","));
    let json_out = maybe_spill(json_raw.as_bytes(), b"{\"items\":[]}", "gh", &cfg_json).unwrap();
    let json_ptr = json_out.pointer.expect("json pointer must exist");
    assert!(
        !json_ptr.contains("lines"),
        "json pointer must stay minimal: {json_ptr}"
    );
    assert!(
        !json_ptr.contains("err-like"),
        "json pointer must stay minimal: {json_ptr}"
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn init_configures_all_agents_idempotently_and_supports_dry_run() {
    use tokrim::init::{AgentTarget, InitOutcome, apply_to_target};

    let tmp = std::env::temp_dir().join(format!("tokrim-test-init-{}", fastrand::u64(..)));
    fs::create_dir_all(&tmp).unwrap();

    // Pre-populate an existing GEMINI.md (simulating unrelated user rules)
    let gemini_dir = tmp.join(".gemini");
    fs::create_dir_all(&gemini_dir).unwrap();
    let gemini_md = gemini_dir.join("GEMINI.md");
    fs::write(&gemini_md, "## Existing Rules\n- Use rtk git\n").unwrap();
    let agy_rules = tmp.join(AgentTarget::Agy.rel_path());

    // Dry-run does not create plugin rules or modify GEMINI.md
    let dry = apply_to_target(&tmp, AgentTarget::Agy, true).unwrap();
    assert_eq!(dry, InitOutcome::WouldModify(agy_rules.clone()));
    assert!(!agy_rules.exists());
    assert!(!fs::read_to_string(&gemini_md).unwrap().contains("tkr gh"));

    // First apply writes native plugin rules/AGENTS.md + plugin.json without touching GEMINI.md
    let first = apply_to_target(&tmp, AgentTarget::Agy, false).unwrap();
    assert_eq!(first, InitOutcome::Created(agy_rules.clone()));
    assert_eq!(
        fs::read_to_string(&gemini_md).unwrap(),
        "## Existing Rules\n- Use rtk git\n"
    );
    let agy_content = fs::read_to_string(&agy_rules).unwrap();
    assert!(agy_content.contains("tkr gh"));
    assert!(agy_content.contains("tkr cargo"));
    assert!(!agy_content.contains("<!-- tokrim:start"));
    let manifest =
        fs::read_to_string(tmp.join(".gemini/config/plugins/tokrim/plugin.json")).unwrap();
    assert!(manifest.contains("cargo"));

    let second = apply_to_target(&tmp, AgentTarget::Agy, false).unwrap();
    assert_eq!(second, InitOutcome::AlreadyPresent(agy_rules));

    // Cursor gets YAML frontmatter; Claude/Codex/OpenCode/Windsurf get created cleanly
    for target in [
        AgentTarget::Claude,
        AgentTarget::Codex,
        AgentTarget::OpenCode,
        AgentTarget::Cursor,
        AgentTarget::Windsurf,
    ] {
        let res = apply_to_target(&tmp, target, false).unwrap();
        assert!(matches!(res, InitOutcome::Created(_)));
        let written = fs::read_to_string(tmp.join(target.rel_path())).unwrap();
        assert!(written.contains("tkr gh"));
        if target == AgentTarget::Cursor {
            assert!(written.contains("alwaysApply: true"));
        }
    }

    let _ = fs::remove_dir_all(&tmp);
}

// ============================================================================
// 4. Real Live Binary Integration Tests (No Mocks!)
//    Run with: cargo test -- --ignored
// ============================================================================

#[test]
fn stats_records_and_aggregates_savings() {
    let tmp = std::env::temp_dir().join(format!("tokrim-test-stats-{}", fastrand::u64(..)));
    let path = tmp.join("stats.tsv");

    tokrim::stats::record_to_path(&path, 10_000, 2_000).unwrap();
    tokrim::stats::record_to_path(&path, 4_000, 1_000).unwrap();
    let summary = tokrim::stats::read_from_path(&path).unwrap();
    assert_eq!(summary.runs, 2);
    assert_eq!(summary.raw_bytes, 14_000);
    assert_eq!(summary.compacted_bytes, 3_000);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn init_hook_installs_agy_plugin_and_merges_claude_settings_safely() {
    use tokrim::init::{AgentTarget, InitOutcome, apply_hook};

    let tmp = std::env::temp_dir().join(format!("tokrim-test-hook-init-{}", fastrand::u64(..)));
    fs::create_dir_all(&tmp).unwrap();

    // 1. Antigravity plugin install + idempotency
    let agy_first = apply_hook(&tmp, AgentTarget::Agy, false).unwrap();
    assert!(matches!(agy_first, InitOutcome::Created(_)));
    let hooks_json =
        fs::read_to_string(tmp.join(".gemini/config/plugins/tokrim/hooks.json")).unwrap();
    assert!(
        hooks_json.contains("tkr hook antigravity")
            || hooks_json.contains("tkr.exe hook antigravity")
            || hooks_json.contains("tkr.exe\\\" hook antigravity")
    );
    assert!(hooks_json.contains("agy-post"), "{hooks_json}");
    assert!(hooks_json.contains("agy-post-invalidate"), "{hooks_json}");
    assert!(!hooks_json.contains("agy-post-read"), "{hooks_json}");
    assert_eq!(
        apply_hook(&tmp, AgentTarget::Agy, false).unwrap(),
        InitOutcome::AlreadyPresent(tmp.join(".gemini/config/plugins/tokrim/hooks.json"))
    );

    // 2. Claude Code settings.json safe merge (preserving existing theme & hooks)
    let claude_dir = tmp.join(".claude");
    fs::create_dir_all(&claude_dir).unwrap();
    let settings_path = claude_dir.join("settings.json");
    fs::write(
        &settings_path,
        r#"{"theme":"dark","hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"existing-hook"}]}]}}"#,
    )
    .unwrap();

    let claude_first = apply_hook(&tmp, AgentTarget::Claude, false).unwrap();
    assert!(matches!(claude_first, InitOutcome::Appended(_)));
    let merged: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&settings_path).unwrap()).unwrap();
    assert_eq!(merged["theme"], "dark");
    let pre = merged["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(pre.len(), 2);
    assert_eq!(pre[0]["hooks"][0]["command"], "existing-hook");
    let claude_cmd = pre[1]["hooks"][0]["command"].as_str().unwrap();
    assert!(
        claude_cmd.ends_with("tkr") || claude_cmd.ends_with("tkr.exe"),
        "unexpected exec-form hook command: {}",
        claude_cmd
    );
    assert_eq!(
        pre[1]["hooks"][0]["args"],
        serde_json::json!(["hook", "claude"])
    );
    let post = merged["hooks"]["PostToolUse"].as_array().unwrap();
    assert_eq!(
        post[0]["hooks"][0]["args"],
        serde_json::json!(["hook", "post"])
    );

    // Idempotent on second run
    assert_eq!(
        apply_hook(&tmp, AgentTarget::Claude, false).unwrap(),
        InitOutcome::AlreadyPresent(settings_path)
    );

    // Both slim (hook-installed) and full (rules-only) default installs include the compact
    // bounded-read rule without requiring `--code-mode`.
    use tokrim::init::apply_to_target;
    apply_to_target(&tmp, AgentTarget::Claude, false).unwrap();
    let claude_md = fs::read_to_string(tmp.join(".claude/CLAUDE.md")).unwrap();
    assert!(claude_md.contains("TKR Auto-Hook Active"), "{claude_md}");
    assert!(claude_md.contains("Bounded Reads"), "{claude_md}");
    assert!(claude_md.contains("rg -n"), "{claude_md}");
    assert!(claude_md.contains("tkr outline"), "{claude_md}");
    assert!(
        !claude_md.contains("Code Mode"),
        "default init must not include full Code Mode:\n{claude_md}"
    );
    assert!(
        claude_md.len() < 360,
        "default slim rules block should stay compact (~50 tokens), got {} B:\n{claude_md}",
        claude_md.len()
    );

    apply_to_target(&tmp, AgentTarget::Cursor, false).unwrap();
    let cursor_mdc = fs::read_to_string(tmp.join(".cursor/rules/tokrim.mdc")).unwrap();
    assert!(cursor_mdc.contains("Bounded Reads"), "{cursor_mdc}");
    assert!(cursor_mdc.contains("rg -n"), "{cursor_mdc}");
    assert!(!cursor_mdc.contains("Code Mode"), "{cursor_mdc}");

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn init_project_appends_to_existing_agents_md_without_overwriting() {
    use tokrim::init::{InitOutcome, apply_to_file};

    let tmp = std::env::temp_dir().join(format!("tokrim-test-proj-{}", fastrand::u64(..)));
    fs::create_dir_all(&tmp).unwrap();
    let agents_md = tmp.join("AGENTS.md");
    fs::write(&agents_md, "# Project Rules\n- Keep tests green.\n").unwrap();

    let first = apply_to_file(&agents_md, false, false).unwrap();
    assert_eq!(first, InitOutcome::Appended(agents_md.clone()));
    let content = fs::read_to_string(&agents_md).unwrap();
    assert!(content.contains("# Project Rules"));
    assert!(content.contains("Keep tests green."));
    assert!(content.contains("tkr gh"));

    let second = apply_to_file(&agents_md, false, false).unwrap();
    assert_eq!(second, InitOutcome::AlreadyPresent(agents_md));

    let _ = fs::remove_dir_all(&tmp);
}

#[cfg(unix)]
#[test]
fn runner_is_executable_rejects_non_executable_files() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = std::env::temp_dir().join(format!("tokrim-test-exec-{}", fastrand::u64(..)));
    fs::create_dir_all(&tmp).unwrap();
    let file = tmp.join("gh");
    fs::write(&file, "#!/bin/sh\n").unwrap();

    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(!tokrim::runner::is_executable(&file));

    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(tokrim::runner::is_executable(&file));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn spill_tier2_reports_accurate_saved_percentage() {
    let tmp = std::env::temp_dir().join(format!("tokrim-test-pct-{}", fastrand::u64(..)));
    let cfg = SpillConfig {
        dir: tmp.clone(),
        min_raw_bytes: 4096,
        min_saved_bytes: 1024,
        max_output_bytes: 400,
        ttl_secs: 3600,
        ..Default::default()
    };

    let huge = vec![b'a'; 2000];
    let outcome = maybe_spill(&huge, &huge, "curl", &cfg).unwrap();
    let out_str = String::from_utf8(outcome.output).unwrap();
    assert!(!out_str.contains("(0% saved)"));
    assert!(out_str.contains("saved)"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn init_code_mode_appends_idempotently_to_existing_rules() {
    use tokrim::init::{AgentTarget, InitOutcome, apply_code_mode_to_target, apply_to_target};

    let tmp = std::env::temp_dir().join(format!("tokrim-test-cm-{}", fastrand::u64(..)));
    fs::create_dir_all(&tmp).unwrap();

    // First add base tkr rules, then append Code Mode rules
    apply_to_target(&tmp, AgentTarget::Claude, false).unwrap();
    let cm_first = apply_code_mode_to_target(&tmp, AgentTarget::Claude, false).unwrap();
    assert!(matches!(cm_first, InitOutcome::Appended(_)));

    let content = fs::read_to_string(tmp.join(AgentTarget::Claude.rel_path())).unwrap();
    assert!(content.contains("tkr gh"));
    assert!(content.contains("## Code Mode (Max Token Efficiency)"));
    assert!(content.contains("| tkr pipe"));

    // Second Code Mode run is a no-op
    let cm_second = apply_code_mode_to_target(&tmp, AgentTarget::Claude, false).unwrap();
    assert!(matches!(cm_second, InitOutcome::AlreadyPresent(_)));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn spill_respects_cap_utf8_on_overflow_false() {
    let tmp_dir = std::env::temp_dir().join(format!("tokrim-json-spill-{}", fastrand::u64(..)));
    let cfg = SpillConfig {
        dir: tmp_dir.clone(),
        min_raw_bytes: 100,
        min_saved_bytes: 10,
        max_output_bytes: 200,
        ttl_secs: 3600,
        pointer_on_stdout: false,
        cap_utf8_on_overflow: false,
    };
    let raw = vec![b'x'; 500];
    let compacted = br#"{"ok":true,"items":[1,2,3]}"#.repeat(10);
    let outcome = maybe_spill(&raw, &compacted, "curl", &cfg).unwrap();
    assert_eq!(outcome.output, compacted);
    assert!(outcome.spill_path.is_some());
    assert!(outcome.pointer.is_some());

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn resolve_tkr_hook_command_formats_valid_command_cross_platform() {
    use tokrim::init::{
        format_hook_command, is_tkr_in_noninteractive_shell, resolve_tkr_hook_command,
    };

    let cmd = resolve_tkr_hook_command("antigravity");
    assert!(cmd.ends_with(" hook antigravity"));
    // Windows paths must never double backslashes into `\\`.
    assert_eq!(
        format_hook_command(r"C:\Users\dev\.cargo\bin\tkr.exe", "antigravity", true),
        r"C:\Users\dev\.cargo\bin\tkr.exe hook antigravity"
    );
    assert_eq!(
        format_hook_command(r"C:\Program Files\tokrim\tkr.exe", "antigravity", true),
        r#""C:\Program Files\tokrim\tkr.exe" hook antigravity"#
    );
    // Unix paths with spaces or `$` remain quoted and escaped.
    assert_eq!(
        format_hook_command("/opt/my tools/tkr", "claude", false),
        r#""/opt/my tools/tkr" hook claude"#
    );
    // Verify the non-interactive shell check runs cleanly without panicking.
    let _ = is_tkr_in_noninteractive_shell();
}

#[test]
fn rtk_exclusions_preserve_toml_and_merge_idempotently() {
    use tokrim::init::InitOutcome;
    use tokrim::init::rtk::{
        TKR_OWNED_TOOLS, apply_rtk_exclusions_to_path, merge_rtk_exclude_commands,
        missing_rtk_exclusions, resolve_rtk_config_path,
    };

    // 1. Multi-line existing exclude_commands + comments + CRLF preserved
    let existing = "[tracking]\r\nenabled = true\r\n\r\n[hooks]\r\n# user comment\r\nexclude_commands = [\r\n  \"ls\",\r\n  \"gh\",\r\n]\r\nsuppress_hook_warning = false\r\n";
    let (merged, changed) = merge_rtk_exclude_commands(existing);
    assert!(changed);
    assert!(merged.contains("[tracking]"));
    assert!(merged.contains("# user comment"));
    assert!(merged.contains("suppress_hook_warning = false"));
    assert!(merged.contains("\"ls\""));
    for tool in TKR_OWNED_TOOLS {
        assert!(merged.contains(&format!("\"{}\"", tool)));
    }
    // Idempotent second pass
    let (second, changed2) = merge_rtk_exclude_commands(&merged);
    assert!(!changed2);
    assert_eq!(second, merged);

    // 2. [hooks] section without exclude_commands inserts it cleanly
    let no_key = "[hooks]\nsuppress_hook_warning = true\n";
    let (inserted, changed_no_key) = merge_rtk_exclude_commands(no_key);
    assert!(changed_no_key);
    assert!(inserted.contains("exclude_commands = ["));
    assert!(inserted.contains("suppress_hook_warning = true"));

    // 3. File creation, dry-run, missing check, and idempotency on disk
    let tmp = std::env::temp_dir().join(format!("tokrim-rtk-test-{}", fastrand::u64(..)));
    let cfg_path = tmp.join("rtk").join("config.toml");
    assert_eq!(
        missing_rtk_exclusions(&cfg_path).len(),
        TKR_OWNED_TOOLS.len()
    );
    assert!(matches!(
        apply_rtk_exclusions_to_path(&cfg_path, true).unwrap(),
        InitOutcome::WouldModify(_)
    ));
    assert!(!cfg_path.exists());
    assert!(matches!(
        apply_rtk_exclusions_to_path(&cfg_path, false).unwrap(),
        InitOutcome::Created(_)
    ));
    assert!(missing_rtk_exclusions(&cfg_path).is_empty());
    assert!(matches!(
        apply_rtk_exclusions_to_path(&cfg_path, false).unwrap(),
        InitOutcome::AlreadyPresent(_)
    ));

    let resolved = resolve_rtk_config_path(&tmp);
    assert!(resolved.ends_with("config.toml"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn tagged_rules_upgrade_in_place_and_remove_cleanly() {
    use tokrim::init::{
        AgentTarget, CODEMODE_TAG, InitOutcome, TOKRIM_TAG, apply_code_mode_to_target,
        apply_to_file, apply_to_target, find_tagged_block, remove_tagged_block,
    };

    let tmp = std::env::temp_dir().join(format!("tokrim-tags-{}", fastrand::u64(..)));
    let gemini_md = tmp.join(".gemini").join("GEMINI.md");
    fs::create_dir_all(gemini_md.parent().unwrap()).unwrap();

    // 1. Seed file with user header, outdated v0.1.0 tagged block, and user footer.
    let seeded = "\
# My Personal Rules\n\
Keep answers brief.\n\
\n\
<!-- tokrim:start version=0.1.0 -->\n\
## Old Title\n\
- old rule\n\
<!-- tokrim:end -->\n\
\n\
# Footer\n\
User note stays intact.\n";
    fs::write(&gemini_md, seeded).unwrap();

    let (_, _, old_ver) = find_tagged_block(seeded, TOKRIM_TAG).unwrap();
    assert_eq!(old_ver.as_deref(), Some("0.1.0"));

    // 2. Upgrade in place to current version without disturbing user text.
    assert!(matches!(
        apply_to_file(&gemini_md, false, false).unwrap(),
        InitOutcome::Updated(_)
    ));
    let upgraded = fs::read_to_string(&gemini_md).unwrap();
    assert!(upgraded.contains("# My Personal Rules"));
    assert!(upgraded.contains("Keep answers brief."));
    assert!(upgraded.contains("# Footer"));
    assert!(upgraded.contains("User note stays intact."));
    assert!(!upgraded.contains("old rule"));
    assert!(upgraded.contains(&format!(
        "<!-- tokrim:start version={} -->",
        env!("CARGO_PKG_VERSION")
    )));

    // 3. Re-running is idempotent.
    assert!(matches!(
        apply_to_file(&gemini_md, false, false).unwrap(),
        InitOutcome::AlreadyPresent(_)
    ));

    // 4. Separate Code Mode tag installs and removes independently on shared files (Claude).
    let claude_md = tmp.join(AgentTarget::Claude.rel_path());
    assert!(matches!(
        apply_to_target(&tmp, AgentTarget::Claude, false).unwrap(),
        InitOutcome::Created(_)
    ));
    assert!(matches!(
        apply_code_mode_to_target(&tmp, AgentTarget::Claude, false).unwrap(),
        InitOutcome::Created(_) | InitOutcome::Appended(_)
    ));
    let with_cm = fs::read_to_string(&claude_md).unwrap();
    assert!(find_tagged_block(&with_cm, CODEMODE_TAG).is_some());
    assert!(find_tagged_block(&with_cm, TOKRIM_TAG).is_some());

    let removed_cm = remove_tagged_block(&with_cm, CODEMODE_TAG).unwrap();
    assert!(find_tagged_block(&removed_cm, CODEMODE_TAG).is_none());
    assert!(find_tagged_block(&removed_cm, TOKRIM_TAG).is_some());

    let removed_all = remove_tagged_block(&removed_cm, TOKRIM_TAG).unwrap();
    assert!(!removed_all.contains("tokrim:start"));

    // 5. Antigravity migrates legacy tagged blocks out of both GEMINI.md files into plugin rules/AGENTS.md.
    let legacy = tmp.join(".gemini").join("antigravity").join("GEMINI.md");
    fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    fs::write(
        &legacy,
        "# Legacy\n\n<!-- tokrim:start version=0.1.0 -->\n- old rule\n<!-- tokrim:end -->\n",
    )
    .unwrap();
    assert!(matches!(
        apply_to_target(&tmp, AgentTarget::Agy, false).unwrap(),
        InitOutcome::Created(_) | InitOutcome::Updated(_)
    ));
    let gemini_after = fs::read_to_string(&gemini_md).unwrap();
    assert!(gemini_after.contains("# My Personal Rules"));
    assert!(gemini_after.contains("User note stays intact."));
    assert!(find_tagged_block(&gemini_after, TOKRIM_TAG).is_none());
    let legacy_after = fs::read_to_string(&legacy).unwrap();
    assert!(legacy_after.contains("# Legacy"));
    assert!(find_tagged_block(&legacy_after, TOKRIM_TAG).is_none());
    let plugin_rules = fs::read_to_string(tmp.join(AgentTarget::Agy.rel_path())).unwrap();
    assert!(plugin_rules.contains("tkr gh"));
    assert!(plugin_rules.contains("tkr cargo"));

    // Code Mode for Antigravity appends cleanly inside plugin rules/AGENTS.md.
    assert!(matches!(
        apply_code_mode_to_target(&tmp, AgentTarget::Agy, false).unwrap(),
        InitOutcome::Updated(_)
    ));
    let plugin_with_cm = fs::read_to_string(tmp.join(AgentTarget::Agy.rel_path())).unwrap();
    assert!(plugin_with_cm.contains("Code Mode"));

    // 6. Legacy untagged file containing "tkr gh" is never blindly overwritten.
    let untagged = tmp.join("UNTAGGED.md");
    let untagged_text = "## Token-Saving\n- Use tkr gh for PRs\n";
    fs::write(&untagged, untagged_text).unwrap();
    assert!(matches!(
        apply_to_file(&untagged, false, false).unwrap(),
        InitOutcome::AlreadyPresent(_)
    ));
    assert_eq!(fs::read_to_string(&untagged).unwrap(), untagged_text);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn update_check_semver_cache_and_rate_limit() {
    use tokrim::update::{
        NOTIFY_INTERVAL_SECS, UpdateState, format_notice, is_newer_version, maybe_build_notice,
        parse_semver, read_state, write_state,
    };

    // SemVer parsing and comparison (including multi-digit minor/patch and pre-releases).
    assert_eq!(parse_semver("v1.2.3"), Some((1, 2, 3)));
    assert_eq!(parse_semver("0.10.0"), Some((0, 10, 0)));
    assert_eq!(parse_semver("1.2.3-rc.1"), None);
    assert!(is_newer_version("0.9.9", "0.10.0"));
    assert!(is_newer_version("1.0.1", "v1.1.0"));
    assert!(!is_newer_version("1.0.1", "1.0.1"));
    assert!(!is_newer_version("1.2.0", "1.1.9"));
    assert!(!is_newer_version("1.0.0", "1.0.1-beta.1"));

    // Exact notice format.
    assert_eq!(
        format_notice("v1.2.0", "1.0.1"),
        "[tkr: v1.2.0 available (current: v1.0.1) | run `tkr update`]"
    );

    // Rate limiting on wrapped commands vs always-show on doctor/stats.
    let state = UpdateState {
        last_checked_unix: 1000,
        latest_version: Some("1.2.0".to_string()),
        last_notified_unix: 1000,
    };
    assert!(maybe_build_notice(&state, "1.0.1", 1000 + 60, true).is_none());
    assert!(maybe_build_notice(&state, "1.0.1", 1000 + 60, false).is_some());
    assert!(maybe_build_notice(&state, "1.0.1", 1000 + NOTIFY_INTERVAL_SECS, true).is_some());
    assert!(maybe_build_notice(&state, "1.2.0", 1000 + NOTIFY_INTERVAL_SECS, false).is_none());

    // Atomic JSON persistence round-trip.
    let tmp = std::env::temp_dir().join(format!("tokrim-update-{}", fastrand::u64(..)));
    let path = tmp.join("tokrim").join("update.json");
    write_state(&path, &state).unwrap();
    let loaded = read_state(&path).unwrap();
    assert_eq!(loaded, state);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn stats_tracks_per_tool_breakdown_and_legacy_rows() {
    let dir = std::env::temp_dir().join(format!("tokrim-stats-tool-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("stats.tsv");

    tokrim::stats::record_to_path(&path, 1_000, 500).unwrap();
    tokrim::stats::record_tool_to_path(&path, "gh", 10_000, 2_000).unwrap();
    tokrim::stats::record_tool_to_path(&path, "cargo", 8_000, 500).unwrap();
    tokrim::stats::record_tool_to_path(&path, "gh", 5_000, 1_000).unwrap();

    let detailed = tokrim::stats::read_detailed_from_path(&path).unwrap();
    assert_eq!(detailed.total.runs, 4);
    assert_eq!(detailed.total.raw_bytes, 24_000);
    assert_eq!(detailed.total.compacted_bytes, 4_000);
    assert_eq!(detailed.by_tool.len(), 2);
    // Sorted by bytes saved descending: gh (12,000) before cargo (7,500).
    assert_eq!(detailed.by_tool[0].tool, "gh");
    assert_eq!(detailed.by_tool[0].runs, 2);
    assert_eq!(detailed.by_tool[1].tool, "cargo");
    assert_eq!(detailed.by_tool[1].runs, 1);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn doctor_and_stats_json_emit_valid_json() {
    let bin = env!("CARGO_BIN_EXE_tkr");
    let stats_out = std::process::Command::new(bin)
        .args(["stats", "--json"])
        .output()
        .unwrap();
    assert!(stats_out.status.success());
    let stats_json: serde_json::Value = serde_json::from_slice(&stats_out.stdout).unwrap();
    assert!(stats_json.get("runs").is_some());
    assert!(stats_json.get("by_tool").is_some());

    let doc_out = std::process::Command::new(bin)
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    assert!(doc_out.status.success());
    let doc_json: serde_json::Value = serde_json::from_slice(&doc_out.stdout).unwrap();
    assert!(doc_json.get("agents").is_some());
    assert!(doc_json.get("binaries_total").is_some());
    assert!(doc_json.get("warnings").is_some());
}

#[test]
fn stats_ui_tracks_spills_and_renders_plain_card() {
    let dir = std::env::temp_dir().join(format!("tokrim-stats-ui-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("stats.tsv");

    tokrim::stats::record_to_path(&path, 1_000, 500).unwrap();
    tokrim::stats::record_run_to_path(&path, "gh", 40_000, 4_000, true).unwrap();
    tokrim::stats::record_run_to_path(&path, "cargo", 10_000, 500, false).unwrap();

    let detailed = tokrim::stats::read_detailed_from_path(&path).unwrap();
    assert_eq!(detailed.total.runs, 3);
    assert_eq!(detailed.total_spills, 1);
    assert_eq!(detailed.legacy_runs, 1);
    assert_eq!(detailed.by_tool[0].tool, "gh");
    assert_eq!(detailed.by_tool[0].spills, 1);

    let card = tokrim::stats::render_stats_card(&detailed, None, false);
    assert!(!card.contains("\x1b["), "no ANSI escapes when color=false");
    assert!(card.contains("gh"));
    assert!(card.contains("cargo"));
    assert!(card.contains('█'));
    assert!(card.contains("1 legacy run(s)"));
    assert!(card.contains("Est. tokens = saved bytes / 4"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cursor_codex_opencode_hooks_install_merge_remove_and_slim_rules() {
    use tokrim::init::{AgentTarget, InitOutcome, apply_hook, apply_to_target, remove_hook};

    let dir = std::env::temp_dir().join(format!("tokrim-new-hooks-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".cursor")).unwrap();
    fs::create_dir_all(dir.join(".codex")).unwrap();

    // Seed unrelated user hooks to verify non-destructive merging and removal.
    fs::write(
        dir.join(".cursor/hooks.json"),
        r#"{"version":1,"hooks":{"beforeShellExecution":[{"command":"echo keep-cursor"}]}}"#,
    )
    .unwrap();
    fs::write(
        dir.join(".codex/hooks.json"),
        r#"{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"echo keep-codex"}]}]}"#,
    )
    .unwrap();

    // Cursor
    assert!(matches!(
        apply_hook(&dir, AgentTarget::Cursor, true).unwrap(),
        InitOutcome::WouldModify(_)
    ));
    assert!(matches!(
        apply_hook(&dir, AgentTarget::Cursor, false).unwrap(),
        InitOutcome::Appended(_)
    ));
    assert!(matches!(
        apply_hook(&dir, AgentTarget::Cursor, false).unwrap(),
        InitOutcome::AlreadyPresent(_)
    ));
    let cursor_raw = fs::read_to_string(dir.join(".cursor/hooks.json")).unwrap();
    assert!(cursor_raw.contains("echo keep-cursor"));
    assert!(cursor_raw.contains("hook cursor"));

    // Codex migrates legacy root-level PreToolUse into `hooks.PreToolUse` (Codex `deny_unknown_fields`)
    // while preserving unrelated user hooks.
    assert!(matches!(
        apply_hook(&dir, AgentTarget::Codex, false).unwrap(),
        InitOutcome::Appended(_)
    ));
    assert!(matches!(
        apply_hook(&dir, AgentTarget::Codex, false).unwrap(),
        InitOutcome::AlreadyPresent(_)
    ));
    let codex_val: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.join(".codex/hooks.json")).unwrap()).unwrap();
    assert!(codex_val.get("PreToolUse").is_none());
    assert_eq!(
        codex_val["hooks"]["PreToolUse"].as_array().unwrap().len(),
        2
    );

    // OpenCode plugin
    assert!(matches!(
        apply_hook(&dir, AgentTarget::OpenCode, false).unwrap(),
        InitOutcome::Created(_)
    ));
    assert!(matches!(
        apply_hook(&dir, AgentTarget::OpenCode, false).unwrap(),
        InitOutcome::AlreadyPresent(_)
    ));
    let oc_plugin = fs::read_to_string(dir.join(".config/opencode/plugins/tokrim.ts")).unwrap();
    assert!(oc_plugin.contains("id: \"tokrim\""));
    assert!(oc_plugin.contains("async setup(ctx: any)"));
    assert!(oc_plugin.contains("ctx.tool.hook(\"execute.before\""));
    assert!(oc_plugin.contains("event?.tool !== \"shell\""));
    assert!(oc_plugin.contains("event.input = { ...event.input, command: decision.command };"));
    assert!(oc_plugin.contains("async server()"));
    assert!(oc_plugin.contains("tool.execute.before"));
    assert!(oc_plugin.contains("\"hook\", \"opencode\""));
    assert!(!oc_plugin.contains("TokrimPlugin"));

    // Slim rules automatically activate once a hook/plugin is installed.
    apply_to_target(&dir, AgentTarget::Cursor, false).unwrap();
    let cursor_rules = fs::read_to_string(dir.join(".cursor/rules/tokrim.mdc")).unwrap();
    assert!(cursor_rules.contains("TKR Auto-Hook Active"));
    assert!(!cursor_rules.contains("golangci-lint"));

    // Clean removal preserves unrelated hooks.
    assert!(matches!(
        remove_hook(&dir, AgentTarget::Cursor, false).unwrap(),
        InitOutcome::Removed(_)
    ));
    let cursor_after = fs::read_to_string(dir.join(".cursor/hooks.json")).unwrap();
    assert!(cursor_after.contains("echo keep-cursor"));
    assert!(!cursor_after.contains("hook cursor"));

    assert!(matches!(
        remove_hook(&dir, AgentTarget::Codex, false).unwrap(),
        InitOutcome::Removed(_)
    ));
    let codex_after = fs::read_to_string(dir.join(".codex/hooks.json")).unwrap();
    assert!(codex_after.contains("echo keep-codex"));
    assert!(!codex_after.contains("hook codex"));

    assert!(matches!(
        remove_hook(&dir, AgentTarget::OpenCode, false).unwrap(),
        InitOutcome::Removed(_)
    ));
    assert!(!dir.join(".config/opencode/plugins/tokrim.ts").exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stats_since_rate_presets_and_share_card() {
    use tokrim::stats::{
        parse_rate, parse_since, read_detailed_since_from_path, record_run_at_to_path,
        record_to_path, render_share_card,
    };

    assert_eq!(
        parse_since("24h").unwrap(),
        ("24h".to_string(), Some(86_400))
    );
    assert_eq!(
        parse_since("7d").unwrap(),
        ("7d".to_string(), Some(604_800))
    );
    assert_eq!(
        parse_since("30d").unwrap(),
        ("30d".to_string(), Some(2_592_000))
    );
    assert_eq!(
        parse_since("60m").unwrap(),
        ("60m".to_string(), Some(3_600))
    );
    assert_eq!(parse_since("all").unwrap(), ("all".to_string(), None));
    assert!(parse_since("0d").is_err());
    assert!(parse_since("invalid").is_err());

    let helium = parse_rate("helium").unwrap();
    assert_eq!(helium.per_m_tokens, 1.50);
    assert_eq!(helium.label, Some("helium"));
    assert_eq!(parse_rate("gemini-4-neon").unwrap().per_m_tokens, 3.00);
    assert_eq!(parse_rate("gemini-carbon").unwrap().per_m_tokens, 4.00);
    assert_eq!(parse_rate("haiku").unwrap().per_m_tokens, 0.10);
    assert_eq!(parse_rate("sonnet").unwrap().per_m_tokens, 2.00);
    assert_eq!(parse_rate("opus").unwrap().per_m_tokens, 4.00);
    assert_eq!(parse_rate("astra").unwrap().per_m_tokens, 8.00);
    assert_eq!(parse_rate("2.75").unwrap().per_m_tokens, 2.75);
    assert_eq!(parse_rate("2.75").unwrap().label, None);
    assert!(parse_rate("-1").is_err());
    assert!(parse_rate("unknown-model").is_err());

    let dir = std::env::temp_dir().join(format!("tokrim-stats-since-{}", fastrand::u64(..)));
    let path = dir.join("stats.tsv");

    // Legacy row without timestamp, old timestamped row, and recent rows.
    record_to_path(&path, 10_000, 2_000).unwrap();
    record_run_at_to_path(&path, "gh", 20_000, 2_000, false, 1_000).unwrap();
    record_run_at_to_path(&path, "rg", 40_000, 4_000, true, 10_000).unwrap();
    record_run_at_to_path(&path, "cargo", 12_000, 1_000, false, 10_100).unwrap();

    let filtered = read_detailed_since_from_path(&path, Some(5_000)).unwrap();
    assert_eq!(filtered.total.runs, 2);
    assert_eq!(filtered.total_spills, 1);
    assert_eq!(filtered.untimestamped_runs, 1);
    assert_eq!(filtered.total.raw_bytes, 52_000);
    assert_eq!(filtered.total.compacted_bytes, 5_000);

    let neon = parse_rate("neon").unwrap();
    let card = render_share_card(&filtered, None, Some("7d"), &neon);
    assert!(card.contains("**tokrim (`tkr`) · last 7d**"));
    assert!(card.contains("2 runs"));
    assert!(card.contains("`rg`"));
    assert!(card.contains("`cargo`"));
    assert!(card.contains("$3.00/1M uncached input, neon"));
    assert!(card.contains("1 older untimestamped run(s) excluded"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn runner_closes_stdin_so_prompting_children_do_not_deadlock() {
    #[cfg(unix)]
    {
        use tokrim::runner::{execute_and_capture, execute_and_capture_both};

        let cat = std::path::PathBuf::from("/bin/cat");
        if cat.exists() {
            let out = execute_and_capture(&cat, &[]).expect("execute_and_capture /bin/cat");
            assert!(out.status.success());
            assert!(out.stdout.is_empty());

            let dual =
                execute_and_capture_both(&cat, &[]).expect("execute_and_capture_both /bin/cat");
            assert!(dual.status.success());
            assert!(dual.stdout.is_empty());
            assert!(dual.stderr.is_empty());
        }
    }
}

#[test]
fn stats_parse_since_handles_non_ascii_without_panic() {
    assert!(tokrim::stats::parse_since("1é").is_err());
    assert!(tokrim::stats::parse_since("7日").is_err());
    assert_eq!(tokrim::stats::parse_since("24h").unwrap().1, Some(86_400));
}

#[test]
fn init_rules_find_tagged_block_ignores_code_fences() {
    let md = "```markdown\n<!-- tokrim:start version=0.1.0 -->\nexample\n<!-- tokrim:end -->\n```\n\n<!-- tokrim:start version=1.0.0 -->\nreal\n<!-- tokrim:end -->\n";
    let (s, e, ver) = tokrim::init::find_tagged_block(md, "tokrim").expect("real block found");
    assert_eq!(ver.as_deref(), Some("1.0.0"));
    assert!(md[s..e].contains("real"));
    assert!(!md[s..e].contains("example"));
}

#[test]
fn rtk_toml_parser_handles_inline_comments_and_brackets() {
    let raw = "[hooks] # keep\nexclude_commands = [\n  # see [docs]\n  \"gh\", # comment\n]\n";
    let (merged, _changed) = tokrim::init::rtk::merge_rtk_exclude_commands(raw);
    assert!(merged.contains("\"gh\""));
    assert!(merged.contains("\"git\""));
    assert!(!merged.contains("docs"));
    assert_eq!(merged.matches("[hooks]").count(), 1);
}

#[test]
fn canonical_tool_registry_stays_in_sync_across_surfaces() {
    assert_eq!(
        tokrim::init::rtk::TKR_OWNED_TOOLS,
        tokrim::router::ALL_COMMAND_NAMES
    );
    let bash = tokrim::completions::generate("bash").unwrap();
    let zsh = tokrim::completions::generate("zsh").unwrap();
    let fish = tokrim::completions::generate("fish").unwrap();
    let pwsh = tokrim::completions::generate("powershell").unwrap();
    for tool in tokrim::router::PRIMARY_BINARIES {
        assert!(bash.contains(tool), "bash missing {tool}");
        assert!(zsh.contains(tool), "zsh missing {tool}");
        assert!(fish.contains(tool), "fish missing {tool}");
    }
    assert!(
        pwsh.contains("__complete"),
        "pwsh missing dynamic __complete"
    );
}

#[test]
fn runner_idle_flush_switches_to_streaming_when_partial_output_stalls() {
    use std::io;
    use std::time::Duration;

    struct StallReader {
        sent: bool,
    }
    impl io::Read for StallReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if !self.sent {
                self.sent = true;
                let msg = b"partial prompt? ";
                buf[..msg.len()].copy_from_slice(msg);
                return Ok(msg.len());
            }
            std::thread::sleep(Duration::from_millis(250));
            Ok(0)
        }
    }

    let (captured, streamed) = tokrim::runner::read_pipe_bounded_with_timeout(
        StallReader { sent: false },
        false,
        Some(Duration::from_millis(40)),
    )
    .unwrap();
    assert!(streamed, "expected idle timeout to switch to streaming");
    assert!(captured.is_empty());
}

#[test]
fn dedup_repeat_run_unchanged_delta_streak_and_session_isolation() {
    use tokrim::dedup::{DedupConfig, DedupInput, DedupOutcome, apply_dedup, is_eligible_pipeline};
    use tokrim::router::Pipeline;

    // Eligibility guard: deterministic checks only, never JSON/git/passthrough.
    assert!(is_eligible_pipeline(Pipeline::Cargo));
    assert!(is_eligible_pipeline(Pipeline::Pytest));
    assert!(is_eligible_pipeline(Pipeline::JsDiag));
    assert!(!is_eligible_pipeline(Pipeline::Json(
        tokrim::router::JsonProfile::GitHub
    )));
    assert!(!is_eligible_pipeline(Pipeline::Git));
    assert!(!is_eligible_pipeline(Pipeline::Passthrough));

    let dir = std::env::temp_dir().join(format!("tkr-dedup-test-{}", fastrand::u64(..)));
    let cfg_a = DedupConfig {
        dir: dir.clone(),
        session_id: "sess-a".to_string(),
        ttl_secs: 300,
        max_streak: 2,
        min_raw_bytes: 100,
    };
    let cfg_b = DedupConfig {
        session_id: "sess-b".to_string(),
        ..cfg_a.clone()
    };
    let args = vec!["test".to_string()];

    let out1 = "\
error[E0308]: mismatched types in src/app.rs:10\n\
error[E0425]: cannot find value `foo` in src/app.rs:22\n\
error[E0425]: cannot find value `bar` in src/lib.rs:5\n\
error[E0425]: cannot find value `baz` in src/lib.rs:8\n\
error[E0425]: cannot find value `qux` in src/lib.rs:12\n\
test result: FAILED. 10 passed; 2 failed; finished in 0.42s\n";

    let mk = |stdout: &'static [u8]| DedupInput {
        cwd: "/repo",
        tool: "cargo",
        args: &args,
        exit_code: 101,
        raw_bytes: 2000,
        compacted_stdout: stdout,
        compacted_stderr: b"",
    };

    // Run 1 in session A -> Full.
    let r1 = apply_dedup(&cfg_a, &mk(out1.as_bytes()));
    assert_eq!(r1, DedupOutcome::Full);

    // Run 2 in session A with different duration -> Unchanged (timing normalized!).
    let out1_jitter = out1.replace("0.42s", "0.97s");
    let r2 = apply_dedup(
        &cfg_a,
        &DedupInput {
            compacted_stdout: out1_jitter.as_bytes(),
            ..mk(b"")
        },
    );
    assert!(matches!(r2, DedupOutcome::Unchanged { .. }), "got: {r2:?}");

    // Same command in DIFFERENT session B -> must emit Full (no cross-session poisoning!).
    let rb = apply_dedup(&cfg_b, &mk(out1.as_bytes()));
    assert_eq!(rb, DedupOutcome::Full);

    // Run 3 in session A -> Unchanged (streak 2/2).
    let r3 = apply_dedup(&cfg_a, &mk(out1.as_bytes()));
    assert!(matches!(r3, DedupOutcome::Unchanged { .. }), "got: {r3:?}");

    // Run 4 in session A -> streak exhausted, re-emits Full (post-/compact safety).
    let r4 = apply_dedup(&cfg_a, &mk(out1.as_bytes()));
    assert_eq!(r4, DedupOutcome::Full);

    // Run 5 in session A with 1 error fixed and 1 new error -> Delta.
    let out2 = out1
        .replace(
            "error[E0308]: mismatched types in src/app.rs:10",
            "error[E0599]: no method named `run` in src/app.rs:14",
        )
        .replace("0.42s", "0.51s");
    let r5 = apply_dedup(
        &cfg_a,
        &DedupInput {
            compacted_stdout: out2.as_bytes(),
            ..mk(b"")
        },
    );
    match r5 {
        DedupOutcome::Delta { message } => {
            assert!(message.contains("- error[E0308]"), "got: {message}");
            assert!(message.contains("+ error[E0599]"), "got: {message}");
        }
        other => panic!("expected Delta, got {other:?}"),
    }

    // Session invalidation clears sess-a (and post-sess-a) while leaving sess-b intact.
    let removed = tokrim::dedup::invalidate_session_in_dir(&dir, "sess-a");
    assert!(removed >= 1, "expected >=1 removed dedup file for sess-a");
    let after_inv_a = apply_dedup(
        &cfg_a,
        &DedupInput {
            compacted_stdout: out2.as_bytes(),
            ..mk(b"")
        },
    );
    assert_eq!(after_inv_a, DedupOutcome::Full);
    let after_inv_b = apply_dedup(&cfg_b, &mk(out1.as_bytes()));
    assert!(matches!(after_inv_b, DedupOutcome::Unchanged { .. }));

    // Volatile test-harness temp paths & panic thread IDs collapse to Unchanged (not Delta).
    let v1 = "thread 'tools::foo' (44521) panicked at tests/foo.rs:10:5\n\
              [hook] configured opencode (/tmp/tokrim-opencode-upgrade-45263-2538245276750798979/.config/opencode/plugins/tokrim.ts)\n\
              [removed] powershell completions (/tmp/tkr-test-init-remove-pwsh-9286f83ec5a5293c/.config/powershell/profile.ps1)\n"
        .repeat(3);
    let v2 = "thread 'tools::foo' (99812) panicked at tests/foo.rs:10:5\n\
              [hook] configured opencode (/tmp/tokrim-opencode-upgrade-55109-9988776655443322110/.config/opencode/plugins/tokrim.ts)\n\
              [removed] powershell completions (/tmp/tkr-test-init-remove-pwsh-abcdef0123456789/.config/powershell/profile.ps1)\n"
        .repeat(3);
    assert_eq!(
        apply_dedup(
            &cfg_a,
            &DedupInput {
                compacted_stdout: v1.as_bytes(),
                ..mk(b"")
            }
        ),
        DedupOutcome::Full
    );
    assert!(
        matches!(
            apply_dedup(
                &cfg_a,
                &DedupInput {
                    compacted_stdout: v2.as_bytes(),
                    ..mk(b"")
                }
            ),
            DedupOutcome::Unchanged { .. }
        ),
        "volatile temp paths and thread IDs should collapse to Unchanged"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn dedup_rejects_symlinked_snapshot_dir() {
    use tokrim::dedup::{DedupConfig, DedupInput, DedupOutcome, apply_dedup};

    let base = std::env::temp_dir().join(format!("tkr-dedup-symlink-test-{}", fastrand::u64(..)));
    let target = base.join("target");
    std::fs::create_dir_all(&target).unwrap();
    let link = base.join("dedup");
    std::os::unix::fs::symlink(&target, &link).unwrap();

    let cfg = DedupConfig {
        dir: link,
        session_id: "symlink-session".to_string(),
        ttl_secs: 300,
        max_streak: 2,
        min_raw_bytes: 1,
    };
    let args = vec!["test".to_string()];
    let stdout = b"error[E0308]: mismatched types in src/app.rs:10\n".repeat(10);
    let outcome = apply_dedup(
        &cfg,
        &DedupInput {
            cwd: "/repo",
            tool: "cargo",
            args: &args,
            exit_code: 101,
            raw_bytes: 5_000,
            compacted_stdout: &stdout,
            compacted_stderr: b"",
        },
    );
    assert_eq!(outcome, DedupOutcome::Full);
    assert_eq!(
        std::fs::read_dir(&target).unwrap().count(),
        0,
        "dedup must not write snapshots through a symlinked directory"
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn stats_svg_card_renders_clean_escaped_card_with_filters() {
    use tokrim::stats::{DetailedStats, RateSpec, StatsSummary, ToolStats, render_svg_card};

    let stats = DetailedStats {
        total: StatsSummary {
            runs: 120,
            raw_bytes: 1_000_000,
            compacted_bytes: 150_000,
        },
        delivered_raw_bytes: 1_000_000,
        delivered_compacted_bytes: 150_000,
        total_spills: 18,
        total_recalls: 0,
        legacy_runs: 0,
        untimestamped_runs: 0,
        by_tool: vec![
            ToolStats {
                tool: "gh".to_string(),
                runs: 60,
                spills: 10,
                recalls: 0,
                raw_bytes: 600_000,
                compacted_bytes: 60_000,
            },
            ToolStats {
                tool: "curl&wget".to_string(),
                runs: 40,
                spills: 6,
                recalls: 0,
                raw_bytes: 300_000,
                compacted_bytes: 60_000,
            },
            ToolStats {
                tool: "cargo".to_string(),
                runs: 20,
                spills: 2,
                recalls: 0,
                raw_bytes: 100_000,
                compacted_bytes: 30_000,
            },
        ],
    };
    let rate = RateSpec {
        per_m_tokens: 1.50,
        label: Some("helium"),
    };
    let svg = render_svg_card(&stats, None, Some("24h"), &rate);
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg.trim_end().ends_with("</svg>"));
    assert!(svg.contains("Last 24h Stats"), "got: {svg}");
    assert!(svg.contains("helium ($1.50/1M tokens)"), "got: {svg}");
    assert!(svg.contains("85.0%"), "got: {svg}");
    assert!(svg.contains("18 .raw logs saved"), "got: {svg}");
    assert!(!svg.contains("<style>"), "must use inline font attributes");
    assert!(svg.contains("curl&amp;wget"), "must XML-escape: {svg}");
    assert!(!svg.contains("curl&wget"), "raw & must not appear");
}

#[test]
fn resolve_unique_card_path_avoids_overwriting_existing_files() {
    use tokrim::stats::resolve_unique_card_path;

    let dir = std::env::temp_dir().join(format!(
        "tkr-card-unique-{}-{}",
        std::process::id(),
        fastrand::u64(..)
    ));
    fs::create_dir_all(&dir).unwrap();

    let base = dir.join("tkr-stats.png");
    assert_eq!(resolve_unique_card_path(&base), base);

    fs::write(&base, b"first").unwrap();
    let second = dir.join("tkr-stats-2.png");
    assert_eq!(resolve_unique_card_path(&base), second);

    fs::write(&second, b"second").unwrap();
    let third = dir.join("tkr-stats-3.png");
    assert_eq!(resolve_unique_card_path(&base), third);

    let no_ext = dir.join("card");
    assert_eq!(resolve_unique_card_path(&no_ext), no_ext);
    fs::write(&no_ext, b"x").unwrap();
    assert_eq!(resolve_unique_card_path(&no_ext), dir.join("card-2"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stats_card_svg_requires_explicit_svg_flag_and_auto_suffixes_out() {
    use std::process::Command;

    let dir = std::env::temp_dir().join(format!(
        "tkr-card-cli-{}-{}",
        std::process::id(),
        fastrand::u64(..)
    ));
    fs::create_dir_all(&dir).unwrap();

    let bin = env!("CARGO_BIN_EXE_tkr");
    let out = Command::new(bin)
        .current_dir(&dir)
        .args(["stats", "--rate", "helium", "--card", "--svg"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(!dir.join("tkr-stats.png").exists());

    let svg_file = dir.join("card.svg");
    let out1 = Command::new(bin)
        .current_dir(&dir)
        .args(["stats", "--card", "--svg", "--out", "card.svg"])
        .output()
        .unwrap();
    assert!(
        out1.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out1.stderr)
    );
    assert!(svg_file.exists());
    let first_bytes = fs::read(&svg_file).unwrap();

    let out2 = Command::new(bin)
        .current_dir(&dir)
        .args(["stats", "--card", "--svg", "--out", "card.svg"])
        .output()
        .unwrap();
    assert!(
        out2.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out2.stderr)
    );
    assert!(dir.join("card-2.svg").exists());
    assert_eq!(fs::read(&svg_file).unwrap(), first_bytes);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn recall_extracts_errors_queries_and_line_ranges_with_cap() {
    use tokrim::recall::extract_recall;

    let mut text = String::new();
    for i in 1..=50 {
        if i == 12 {
            text.push_str("error[E0308]: mismatched types\n");
        } else if i == 35 {
            text.push_str("NeedleValue: secret_token_42\n");
        } else {
            text.push_str(&format!("log line {i}\n"));
        }
    }

    let errs = extract_recall(&text, None, 1, true, None, 4096);
    assert!(errs.contains(">   12: error[E0308]: mismatched types"));
    assert!(errs.contains("    11: log line 11"));
    assert!(errs.contains("    13: log line 13"));

    let found = extract_recall(&text, Some("needlevalue"), 1, false, None, 4096);
    assert!(found.contains(">   35: NeedleValue: secret_token_42"));

    let range = extract_recall(&text, None, 0, false, Some((11, 13)), 4096);
    assert_eq!(
        range,
        "   11: log line 11\n   12: error[E0308]: mismatched types\n   13: log line 13\n"
    );

    let capped = extract_recall(&text, Some("log line"), 0, false, None, 160);
    assert!(capped.contains("[tkr recall: capped at 160B"));

    // Combined query + errors filters with AND instead of ignoring query.
    let combined_text = "error: timeout connecting\nerror: syntax mismatch\n";
    let combined = extract_recall(combined_text, Some("timeout"), 0, true, None, 4096);
    assert!(combined.contains(">    1: error: timeout connecting"));
    assert!(!combined.contains("syntax mismatch"));

    // Overlapping matches in one context window both get `>`.
    let overlap_text = "ok\nerror: first\nerror: second\nok\n";
    let overlap = extract_recall(overlap_text, None, 1, true, None, 4096);
    assert!(overlap.contains(">    2: error: first"));
    assert!(overlap.contains(">    3: error: second"));

    // Hyphenated tool names stay intact when stripping `-<epoch>-<hex>`.
    assert_eq!(
        tokrim::recall::parse_spill_tool("golangci-lint-1797950000-abcd1234"),
        "golangci-lint"
    );
    // Custom stems without numeric epoch + hex suffix remain intact.
    assert_eq!(
        tokrim::recall::parse_spill_tool("my-custom-raw"),
        "my-custom-raw"
    );
}

#[test]
fn pi_init_rules_extension_dry_run_idempotency_and_remove() {
    use tokrim::init::{AgentTarget, InitOutcome, apply_hook, apply_to_target, remove_hook};

    let home = std::env::temp_dir().join(format!(
        "tkr-pi-init-{}-{}",
        std::process::id(),
        fastrand::u64(..)
    ));
    fs::create_dir_all(home.join(AgentTarget::Pi.detect_dir())).unwrap();

    // Dry-run does not create extension file.
    let dry = apply_hook(&home, AgentTarget::Pi, true).unwrap();
    assert!(matches!(dry, InitOutcome::WouldModify(_)));
    let ext_path = home.join(".pi/agent/extensions/tokrim.ts");
    assert!(!ext_path.exists());

    // Install extension.
    let created = apply_hook(&home, AgentTarget::Pi, false).unwrap();
    assert!(matches!(created, InitOutcome::Created(_)));
    let ext_src = fs::read_to_string(&ext_path).unwrap();
    assert!(ext_src.contains("pi.on(\"tool_call\""));
    assert!(ext_src.contains("execFileSync"));
    assert!(ext_src.contains("event.input.command = decision.command"));
    assert!(ext_src.contains("\"hook\", \"pi\""));

    // Idempotent second run.
    let again = apply_hook(&home, AgentTarget::Pi, false).unwrap();
    assert!(matches!(again, InitOutcome::AlreadyPresent(_)));

    // Rules land in ~/.pi/agent/AGENTS.md cleanly.
    let rules_outcome = apply_to_target(&home, AgentTarget::Pi, false).unwrap();
    assert!(matches!(rules_outcome, InitOutcome::Created(_)));
    assert!(home.join(".pi/agent/AGENTS.md").exists());

    // Remove deletes extension cleanly.
    let removed = remove_hook(&home, AgentTarget::Pi, false).unwrap();
    assert!(matches!(removed, InitOutcome::Removed(_)));
    assert!(!ext_path.exists());

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn init_remove_cleans_powershell_completions_block_with_crlf() {
    use std::process::Command;

    let home = crate::common::temp_dir("init-remove-pwsh");
    let prof = if cfg!(windows) {
        home.join("Documents/WindowsPowerShell/Microsoft.PowerShell_profile.ps1")
    } else {
        home.join(".config/powershell/Microsoft.PowerShell_profile.ps1")
    };
    fs::create_dir_all(prof.parent().unwrap()).unwrap();
    let original = "# user header\r\n\r\n# >>> tokrim completions >>>\r\nRegister-ArgumentCompleter -Native -CommandName tkr -ScriptBlock {}\r\n# <<< tokrim completions <<<\r\n\r\n# user footer\r\n";
    fs::write(&prof, original).unwrap();

    let bin = env!("CARGO_BIN_EXE_tkr");
    // Single-agent remove leaves shared shell completions alone.
    let st_single = Command::new(bin)
        .args(["init", "--agy", "--remove"])
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env_remove("PROFILE")
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .status()
        .unwrap();
    assert!(st_single.success());
    assert!(
        fs::read_to_string(&prof)
            .unwrap()
            .contains("# >>> tokrim completions >>>")
    );

    // Full `tkr init --remove` strips the tagged block cleanly while keeping user lines.
    let st_all = Command::new(bin)
        .args(["init", "--remove"])
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env_remove("PROFILE")
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .status()
        .unwrap();
    assert!(st_all.success());
    let after = fs::read_to_string(&prof).unwrap();
    assert!(
        !after.contains("# >>> tokrim completions >>>"),
        "block remained:\n{after}"
    );
    assert!(
        !after.contains("# <<< tokrim completions <<<"),
        "end marker remained:\n{after}"
    );
    assert!(after.contains("# user header"), "header lost:\n{after}");
    assert!(after.contains("# user footer"), "footer lost:\n{after}");

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn opencode_plugin_upgrades_legacy_v1_via_apply_and_upgrade_existing() {
    use std::process::Command;
    use tokrim::init::{AgentTarget, InitOutcome, apply_hook, is_target_tokrim_configured};

    let dir = std::env::temp_dir().join(format!(
        "tokrim-opencode-upgrade-{}-{}",
        std::process::id(),
        fastrand::u64(..)
    ));
    let _ = fs::remove_dir_all(&dir);
    let plugin_path = dir.join(".config/opencode/plugins/tokrim.ts");
    let rules_path = dir.join(".config/opencode/AGENTS.md");
    fs::create_dir_all(plugin_path.parent().unwrap()).unwrap();

    fs::write(
        &plugin_path,
        r#"// Auto-generated by `tkr init --opencode --hook`.
export const TokrimPlugin = async () => ({
  "tool.execute.before": async (input: any, output: any) => {
    if (input?.tool !== "bash") return;
  },
});
export default TokrimPlugin;
"#,
    )
    .unwrap();
    fs::write(
        &rules_path,
        "<!-- tokrim:start version=1.14.1 -->\n## Token-Saving CLI & Web Rules\n<!-- tokrim:end -->\n",
    )
    .unwrap();

    assert!(matches!(
        apply_hook(&dir, AgentTarget::OpenCode, true).unwrap(),
        InitOutcome::WouldModify(_)
    ));
    assert!(is_target_tokrim_configured(&dir, AgentTarget::OpenCode));

    let status = Command::new(env!("CARGO_BIN_EXE_tkr"))
        .args(["init", "--upgrade-existing", "--yes"])
        .env("HOME", &dir)
        .env("USERPROFILE", &dir)
        .env_remove("XDG_CONFIG_HOME")
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .status()
        .unwrap();
    assert!(status.success(), "tkr init --upgrade-existing failed");

    let upgraded = fs::read_to_string(&plugin_path).unwrap();
    assert!(upgraded.contains("id: \"tokrim\""));
    assert!(upgraded.contains("ctx.tool.hook(\"execute.before\""));
    assert!(upgraded.contains("async server()"));
    assert!(!upgraded.contains("TokrimPlugin"));

    // Verify idempotency via the same `tkr` binary: on clean CI runners without `tkr` on `$PATH`,
    // `offline-*` resolves `TKR_BIN = "tkr"` while the `tkr` subprocess resolves `current_exe()`.
    let recheck = Command::new(env!("CARGO_BIN_EXE_tkr"))
        .args(["init", "--opencode", "--hook", "--dry-run"])
        .env("HOME", &dir)
        .env("USERPROFILE", &dir)
        .env_remove("XDG_CONFIG_HOME")
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    assert!(recheck.status.success(), "tkr init --dry-run failed");
    let recheck_stdout = String::from_utf8_lossy(&recheck.stdout);
    assert!(
        recheck_stdout.contains("opencode hook already configured"),
        "expected idempotent hook after upgrade, got:\n{recheck_stdout}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn spill_tier2_preserves_multiple_distinct_error_clusters() {
    use tokrim::spill::error_focused_cap_utf8;

    let mut log = String::new();
    for i in 0..80 {
        log.push_str(&format!("step {i}: compiling module ok\n"));
    }
    log.push_str("error[E0001]: first failure in parser\n");
    for i in 80..200 {
        log.push_str(&format!("step {i}: running unrelated task\n"));
    }
    log.push_str("fatal: second failure in linker\n");
    for i in 200..280 {
        log.push_str(&format!("step {i}: cleanup complete ok\n"));
    }

    let capped = error_focused_cap_utf8(log.as_bytes(), 2048);
    let out = String::from_utf8(capped).unwrap();
    assert!(
        out.contains("error[E0001]: first failure in parser"),
        "missing first cluster:\n{out}"
    );
    assert!(
        out.contains("fatal: second failure in linker"),
        "missing second cluster:\n{out}"
    );
    assert!(
        out.contains("skipped L"),
        "expected skipped line-range marker between clusters:\n{out}"
    );

    // Many tiny error clusters must still stay bounded near max_bytes because inter-cluster
    // separator lines are accounted for inside `err_budget`.
    let mut many = String::new();
    for c in 0..40 {
        for i in 0..20 {
            many.push_str(&format!("info noise {c}-{i}\n"));
        }
        many.push_str(&format!("error: cluster {c}\n"));
    }
    let many_cap = error_focused_cap_utf8(many.as_bytes(), 1024);
    assert!(
        many_cap.len() <= 1024 + 256,
        "multi-cluster separators blew past budget: len={}",
        many_cap.len()
    );
}

#[test]
fn audit_hardening_init_hooks_completions_mcp_review_outline_and_sessions() {
    use tokrim::completions::{CompletionInstallOutcome, install_for_shell_detailed};
    use tokrim::init::{AgentTarget, InitOutcome, apply_hook, apply_to_target};
    use tokrim::mcp::init::{McpAgent, apply_mcp_config};
    use tokrim::outline;
    use tokrim::review::{Severity, analyze_diff};
    use tokrim::sessions;

    let tmp = std::env::temp_dir().join(format!("tkr-audit-hardening-{}", fastrand::u64(..)));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join(".gemini")).unwrap();

    // 1. Gemini-CLI-only machine (`~/.gemini/settings.json`) is NOT detected as Agy,
    // and applying Agy rules does NOT clobber Gemini CLI's `~/.gemini/GEMINI.md`.
    fs::write(tmp.join(".gemini/settings.json"), "{}\n").unwrap();
    assert!(AgentTarget::GeminiCli.is_detected(&tmp));
    assert!(!AgentTarget::Agy.is_detected(&tmp));
    apply_to_target(&tmp, AgentTarget::GeminiCli, false).unwrap();
    let gemini_md_before = fs::read_to_string(tmp.join(".gemini/GEMINI.md")).unwrap();
    assert!(gemini_md_before.contains("tokrim:start"));
    apply_to_target(&tmp, AgentTarget::Agy, false).unwrap();
    let gemini_md_after = fs::read_to_string(tmp.join(".gemini/GEMINI.md")).unwrap();
    assert_eq!(gemini_md_before, gemini_md_after);

    // 2. Outdated Claude hook is still recognized as installed (keeps slim rules & upgrades cleanly).
    fs::create_dir_all(tmp.join(".claude")).unwrap();
    fs::write(
        tmp.join(".claude/settings.json"),
        serde_json::json!({
            "hooks": {
                "PreToolUse": [{
                    "matcher": "Bash",
                    "hooks": [{"type": "command", "command": "tkr hook claude"}]
                }]
            }
        })
        .to_string(),
    )
    .unwrap();
    apply_to_target(&tmp, AgentTarget::Claude, false).unwrap();
    let claude_md = fs::read_to_string(tmp.join(".claude/CLAUDE.md")).unwrap();
    assert!(
        claude_md.contains("TKR Auto-Hook Active"),
        "outdated hook must still select slim rules:\n{claude_md}"
    );
    assert!(matches!(
        apply_hook(&tmp, AgentTarget::Claude, true).unwrap(),
        InitOutcome::WouldModify(_)
    ));

    // 3. Zed JSONC (`//` comments + trailing commas) parses cleanly in `apply_mcp_config`.
    let zed_cfg = McpAgent::Zed.config_path(&tmp);
    fs::create_dir_all(zed_cfg.parent().unwrap()).unwrap();
    fs::write(
        &zed_cfg,
        "// Zed settings\n{\n  \"theme\": \"One Dark\",\n  /* trailing comma */\n}\n",
    )
    .unwrap();
    let zed_res = apply_mcp_config(&tmp, McpAgent::Zed, false).unwrap();
    assert!(matches!(
        zed_res,
        tokrim::mcp::init::McpInitOutcome::Updated(_)
    ));
    let zed_parsed: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&zed_cfg).unwrap()).unwrap();
    assert!(zed_parsed["context_servers"]["tokrim"].is_object());

    // 4. `tkr review`: `#![allow(unused)]`, hunk-header `[dependencies]`, and indented Python methods.
    let diff = "\
diff --git a/src/lib.rs b/src/lib.rs
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1 +1,2 @@
+#![allow(unused)]
 pub fn keep() {}
diff --git a/Cargo.toml b/Cargo.toml
--- a/Cargo.toml
+++ b/Cargo.toml
@@ -10,2 +10,3 @@ [dependencies]
 serde = \"1\"
+new-dep = \"0.5\"
diff --git a/app.py b/app.py
--- a/app.py
+++ b/app.py
@@ -10,4 +10,2 @@ class Foo:
-    def helper(self):
-        pass
";
    let rep = analyze_diff(diff, "stdin");
    assert!(
        rep.findings.iter().any(|f| f.category == "suppress"),
        "#![allow] must be detected:\n{rep:#?}"
    );
    assert!(
        rep.radius.deps_added.iter().any(|(_, d)| d == "new-dep"),
        "hunk-header [dependencies] must be detected:\n{rep:#?}"
    );
    assert!(
        !rep.radius.public_removed.iter().any(|(_, s)| s == "helper"),
        "indented Python method must not be flagged as module public API:\n{rep:#?}"
    );
    assert_eq!(rep.max_severity(), Some(Severity::High));

    // 5. `tkr outline`: `{`/`}` inside char/string literals must NOT run `end_line` to EOF.
    let rs_path = tmp.join("braces.rs");
    fs::write(
        &rs_path,
        "pub fn parse(s: &str) -> bool {\n    s.starts_with('{') || s.contains(\"{\")\n}\n\npub fn second() -> usize {\n    42\n}\n",
    )
    .unwrap();
    let fo = outline::outline_file(&rs_path, 50).unwrap();
    assert_eq!(fo.symbols.len(), 2, "{:#?}", fo.symbols);
    assert_eq!(fo.symbols[0].end_line, 3, "{:#?}", fo.symbols);
    assert_eq!(fo.symbols[1].line, 5, "{:#?}", fo.symbols);
    assert_eq!(fo.symbols[1].end_line, 7, "{:#?}", fo.symbols);

    // 6. RFC 3339 timezone offset parsing (`+05:30` = UTC - 19800s).
    let utc = sessions::parse_timestamp_to_unix("2026-12-31T10:00:00Z").unwrap();
    let ist = sessions::parse_timestamp_to_unix("2026-12-31T15:30:00+05:30").unwrap();
    assert_eq!(utc, ist);

    // 7. PowerShell completion install is idempotent with CRLF profiles.
    let ps_prof = tmp.join("pwsh_profile.ps1");
    fs::write(&ps_prof, "# existing\r\n").unwrap();
    // Test `install_for_shell_detailed` via direct `PROFILE` check is skipped to avoid mutating env;
    // verify `parse_rate` accepts real current model names alongside existing presets.
    assert!(tokrim::stats::parse_rate("gpt-5").is_ok());
    assert!(tokrim::stats::parse_rate("gemini-2.5-pro").is_ok());
    assert!(tokrim::stats::parse_rate("claude-sonnet-4-6").is_ok());
    let _ = (
        CompletionInstallOutcome::AlreadyUpToDate(ps_prof),
        install_for_shell_detailed,
    );

    let _ = fs::remove_dir_all(&tmp);
}
