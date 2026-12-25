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
fn completions_include_audit_mcp_and_key_flags() {
    for shell in ["bash", "zsh", "fish", "powershell"] {
        let script = completions::generate(shell).expect("supported shell");
        assert!(script.contains("audit"), "{shell} missing audit");
        assert!(script.contains("mcp"), "{shell} missing mcp");
    }

    let bash = completions::generate("bash").unwrap();
    assert!(bash.contains("--with-tests"));
    assert!(bash.contains("--share"));
    assert!(bash.contains("--install"));
    assert!(bash.contains("--out"));
    assert!(bash.contains("--fix"));

    let fish = completions::generate("fish").unwrap();
    assert!(fish.contains("-l with-tests"));
    assert!(fish.contains("-l install"));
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
