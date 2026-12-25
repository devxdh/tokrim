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
