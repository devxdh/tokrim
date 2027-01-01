//! Offline tests for `tokrim::ui` and upgraded `tokrim::completions`.

use tokrim::completions;
use tokrim::ui::{Palette, did_you_mean};

#[test]
fn did_you_mean_catches_common_typos_and_ignores_unrelated() {
    let cmds = ["audit", "init", "doctor", "stats", "update", "completions"];
    assert_eq!(did_you_mean("audt", &cmds), Some("audit"));
    assert_eq!(did_you_mean("sttas", &cmds), Some("stats"));
    assert_eq!(did_you_mean("doctr", &cmds), Some("doctor"));
    assert_eq!(did_you_mean("init", &cmds), None);
    assert_eq!(did_you_mean("zzzzzzzz", &cmds), None);

    let flags = ["--hook", "--checks", "--with-tests", "--share"];
    assert_eq!(did_you_mean("--hoks", &flags), Some("--hook"));
    assert_eq!(did_you_mean("--chcks", &flags), Some("--checks"));
}

#[test]
fn palette_respects_enabled_flag() {
    let off = Palette::new(false);
    assert_eq!(off.bold, "");
    assert_eq!(off.green, "");
    assert_eq!(off.reset, "");

    let on = Palette::new(true);
    assert!(!on.bold.is_empty());
    assert!(!on.green.is_empty());
    assert_eq!(on.reset, "\x1b[0m");
}

#[test]
fn completions_generate_dynamic_wrappers_and_complete_live_values() {
    for shell in ["bash", "zsh", "fish", "powershell"] {
        let script = completions::generate(shell).expect("supported shell");
        assert!(script.contains("__complete"), "{shell} missing __complete");
    }

    let bash = completions::generate("bash").unwrap();
    assert!(
        bash.contains("_command_offset"),
        "bash missing native delegation"
    );
    assert!(
        bash.contains("complete -o default"),
        "bash missing file fallback"
    );

    let zsh = completions::generate("zsh").unwrap();
    assert!(zsh.contains("_normal -P"), "zsh missing native delegation");
    assert!(
        zsh.contains("//:/\\\\:"),
        "zsh must escape colons in descriptions"
    );

    let fish = completions::generate("fish").unwrap();
    assert!(
        fish.contains("complete -C"),
        "fish missing native delegation"
    );
    assert!(
        fish.contains("__fish_complete_path"),
        "fish missing file fallback"
    );

    // Verify `tkr __complete` returns rich dynamic candidates across builtins, flags, and sessions.
    let bin = env!("CARGO_BIN_EXE_tkr");
    let home = crate::common::temp_dir("complete-dyn");
    let claude_dir = home.join(".claude/projects/-app");
    std::fs::create_dir_all(&claude_dir).unwrap();
    std::fs::write(
        claude_dir.join("deadbeef-1111-2222-3333-444455556666.jsonl"),
        serde_json::json!({
            "type": "user",
            "cwd": "/home/dev/app",
            "timestamp": "2026-12-30T10:00:00Z",
            "message": { "content": "Fix ghp_abcdefghijklmnopqrstuvwxyz123456 bug" }
        })
        .to_string(),
    )
    .unwrap();

    let run = |args: &[&str]| -> String {
        let out = std::process::Command::new(bin)
            .args(args)
            .env("HOME", &home)
            .env("TOKRIM_NO_UPDATE_CHECK", "1")
            .output()
            .expect("spawn tkr __complete");
        assert!(out.status.success(), "{out:?}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    };

    let top = run(&["__complete", "--", ""]);
    for cmd in [
        "session", "handoff", "xray", "audit", "mcp", "git", "cargo", "ls",
    ] {
        assert!(
            top.lines().any(|l| l.starts_with(&format!("{cmd}\t"))),
            "missing {cmd}:\n{top}"
        );
    }

    let sess_sub = run(&["__complete", "--", "session", ""]);
    assert!(sess_sub.contains("handoff\t"), "{sess_sub}");
    assert!(sess_sub.contains("resume\t"), "{sess_sub}");

    let handoff_ids = run(&["__complete", "--", "handoff", "dead"]);
    assert!(handoff_ids.starts_with("deadbeef\t"), "{handoff_ids}");
    assert!(
        !handoff_ids.contains("ghp_abcd"),
        "completion leaked secret: {handoff_ids}"
    );
    assert!(
        handoff_ids.contains("[REDACTED:GITHUB_TOKEN]"),
        "{handoff_ids}"
    );

    let rates = run(&["__complete", "--", "stats", "--rate", ""]);
    assert!(rates.contains("sonnet\t$2.00/1M input"), "{rates}");

    let agents = run(&["__complete", "--", "handoff", "--to", ""]);
    assert!(
        agents.contains("claude\t") && agents.contains("cline\t"),
        "{agents}"
    );

    let git_sub = run(&["__complete", "--", "git", "ch"]);
    assert!(git_sub.contains("checkout\t"), "{git_sub}");

    let files = run(&["__complete", "--", "outline", ""]);
    assert_eq!(files.trim(), "__FILES__");

    // Verify dynamic flag lists match real subcommand parsers (no stale flags).
    let disc_flags = run(&["__complete", "--", "discover", "-"]);
    assert!(
        disc_flags.contains("--days") && !disc_flags.contains("--since"),
        "{disc_flags}"
    );
    let outline_flags = run(&["__complete", "--", "outline", "-"]);
    assert!(
        outline_flags.contains("--max-symbols") && !outline_flags.contains("--max-lines"),
        "{outline_flags}"
    );
    let map_flags = run(&["__complete", "--", "map", "-"]);
    assert!(
        map_flags.contains("--depth") && map_flags.contains("--max-files"),
        "{map_flags}"
    );
    let recall_flags = run(&["__complete", "--", "recall", "-"]);
    assert!(
        recall_flags.contains("--errors") && recall_flags.contains("--json-path"),
        "{recall_flags}"
    );
    let init_flags = run(&["__complete", "--", "init", "-"]);
    assert!(
        init_flags.contains("--gemini-cli") && init_flags.contains("--cline"),
        "{init_flags}"
    );

    // Verify `tkr session handoff` alias and `--no-tmp` filter work end-to-end.
    let tmp_sess = home.join(".claude/projects/-tmp-scratch");
    std::fs::create_dir_all(&tmp_sess).unwrap();
    std::fs::write(
        tmp_sess.join("bbbb2222-1111-2222-3333-444455556666.jsonl"),
        serde_json::json!({
            "type": "user",
            "cwd": "/tmp/scratch-bench",
            "timestamp": "2026-12-31T10:00:00Z",
            "message": { "content": "Scratch benchmark" }
        })
        .to_string(),
    )
    .unwrap();

    let no_tmp = std::process::Command::new(bin)
        .args(["session", "list", "--no-tmp", "--json"])
        .env("HOME", &home)
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    let no_tmp_str = String::from_utf8_lossy(&no_tmp.stdout);
    assert!(no_tmp_str.contains("deadbeef"), "{no_tmp_str}");
    assert!(
        !no_tmp_str.contains("bbbb2222"),
        "--no-tmp must hide /tmp:\n{no_tmp_str}"
    );

    let alias = std::process::Command::new(bin)
        .args(["session", "handoff", "deadbeef", "--budget", "2k"])
        .env("HOME", &home)
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    assert!(alias.status.success(), "{alias:?}");
    assert!(String::from_utf8_lossy(&alias.stdout).contains("# Session Handoff"));

    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn user_facing_commands_reject_unknown_flags_with_suggestions() {
    let bin = env!("CARGO_BIN_EXE_tkr");
    let cases: &[(&[&str], &str)] = &[
        (&["stats", "--jsno"], "--json"),
        (&["doctor", "--fxi"], "--fix"),
        (&["discover", "--reaply"], "--replay"),
        (&["completions", "--instll"], "--install"),
        (&["mcp", "init", "--remov"], "--remove"),
        (&["outline", "--jsno", "README.md"], "--json"),
        (&["map", "--deth", "2"], "--depth"),
        (&["trust", "--revok"], "--revoke"),
        (&["filter", "tst"], "test"),
        (&["audit", "--chcks"], "--checks"),
        (&["update", "--dryrun"], "--dry-run"),
        (&["session", "hndoff"], "handoff"),
        (&["session", "list", "--notmp"], "--no-tmp"),
        (&["handoff", "--cpy"], "--copy"),
        (&["xray", "--dys", "7"], "--days"),
    ];

    for (args, expected_hint) in cases {
        let out = std::process::Command::new(bin)
            .args(*args)
            .env("TOKRIM_NO_UPDATE_CHECK", "1")
            .output()
            .expect("spawn tkr");
        assert_eq!(
            out.status.code(),
            Some(2),
            "expected exit 2 for `tkr {}`, got {:?} (stdout: {}, stderr: {})",
            args.join(" "),
            out.status.code(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(expected_hint),
            "expected suggestion `{expected_hint}` for `tkr {}`, got: {stderr}",
            args.join(" ")
        );
    }
}

#[test]
fn init_prompt_does_not_mutate_on_eof_or_decline_and_skips_when_already_configured() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let bin = env!("CARGO_BIN_EXE_tkr");
    let tmp = crate::common::temp_dir("init-ux");
    std::fs::create_dir_all(tmp.join(".claude")).unwrap();

    // 1. Immediate EOF on stdin must not silently create files.
    let eof_out = Command::new(bin)
        .args(["init", "--claude"])
        .env("HOME", &tmp)
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .stdin(Stdio::null())
        .output()
        .expect("spawn tkr init EOF");
    assert_eq!(eof_out.status.code(), Some(0));
    assert!(
        !tmp.join(".claude/CLAUDE.md").exists(),
        "EOF stdin must not create CLAUDE.md without --yes"
    );
    let eof_err = String::from_utf8_lossy(&eof_out.stderr);
    assert!(eof_err.contains("--yes"), "expected --yes hint: {eof_err}");

    // 2. Declining `Proceed? [Y/n]:` must also skip `--code-mode` and never prompt for hooks.
    let mut decl_child = Command::new(bin)
        .args(["init", "--claude", "--code-mode"])
        .env("HOME", &tmp)
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn tkr init decline");
    decl_child.stdin.take().unwrap().write_all(b"n\n").unwrap();
    let decl_out = decl_child.wait_with_output().unwrap();
    assert_eq!(decl_out.status.code(), Some(0));
    assert!(!tmp.join(".claude/CLAUDE.md").exists());
    let decl_stdout = String::from_utf8_lossy(&decl_out.stdout);
    assert!(
        !decl_stdout.contains("Install automatic tkr hooks"),
        "declining rules should not nag with hook prompt: {decl_stdout}"
    );

    // 3. Accepting both prompts installs hook + slim rules without interleaving `[ok]` before prompts.
    let mut ok_child = Command::new(bin)
        .args(["init", "--claude"])
        .env("HOME", &tmp)
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn tkr init accept");
    ok_child.stdin.take().unwrap().write_all(b"y\ny\n").unwrap();
    let ok_out = ok_child.wait_with_output().unwrap();
    assert_eq!(ok_out.status.code(), Some(0));
    let ok_stdout = String::from_utf8_lossy(&ok_out.stdout);
    let hook_prompt_pos = ok_stdout
        .find("Install automatic tkr hooks for claude-code? [y/N]:")
        .expect("hook prompt should list only pending target");
    let created_pos = ok_stdout
        .find("[created] claude-code")
        .expect("expected created line");
    assert!(
        hook_prompt_pos < created_pos,
        "all prompts must complete before final status lines print:\n{ok_stdout}"
    );

    // 4. Re-running `tkr init --claude` when already configured must not prompt at all.
    let rerun_out = Command::new(bin)
        .args(["init", "--claude"])
        .env("HOME", &tmp)
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .stdin(Stdio::null())
        .output()
        .expect("spawn tkr init rerun");
    assert_eq!(rerun_out.status.code(), Some(0));
    let rerun_stdout = String::from_utf8_lossy(&rerun_out.stdout);
    assert!(
        !rerun_stdout.contains("[Y/n]") && !rerun_stdout.contains("[y/N]"),
        "already-configured init must not prompt:\n{rerun_stdout}"
    );
    assert!(rerun_stdout.contains("[ok]"));

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn doctor_hides_hook_off_for_uninstalled_agents_and_supports_no_color() {
    let bin = env!("CARGO_BIN_EXE_tkr");
    let tmp = crate::common::temp_dir("doctor-ux");
    let out = std::process::Command::new(bin)
        .args(["doctor", "--no-color"])
        .env("HOME", &tmp)
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .output()
        .expect("spawn tkr doctor");
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        !stdout.contains("not installed, hook: off"),
        "uninstalled agents should not display `, hook: off`:\n{stdout}"
    );
    assert!(
        !stdout.contains("\x1b["),
        "--no-color must omit ANSI escapes"
    );
    let _ = std::fs::remove_dir_all(&tmp);
}
