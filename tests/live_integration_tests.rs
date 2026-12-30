use std::fs;
use std::process::Command;

#[test]
#[ignore = "requires live gh auth and network"]
fn live_gh_pr_view_and_error_exit_code() {
    let tkr_bin = env!("CARGO_BIN_EXE_tkr");

    // 1. Real PR view against asyncapi/generator
    let ok_out = Command::new(tkr_bin)
        .args(["gh", "pr", "view", "2356", "-R", "asyncapi/generator", "-c"])
        .output()
        .expect("run tkr gh pr view");
    assert!(ok_out.status.success());
    let stdout = String::from_utf8_lossy(&ok_out.stdout);
    assert!(stdout.contains("protobufjs"));

    // 2. Real non-zero exit code & stderr propagation on non-existent PR
    let err_out = Command::new(tkr_bin)
        .args(["gh", "pr", "view", "999999999", "-R", "asyncapi/generator"])
        .output()
        .expect("run tkr gh pr view on missing PR");
    assert!(!err_out.status.success());
    assert!(!err_out.stderr.is_empty());
}

#[test]
#[ignore = "requires live gh auth and network"]
fn live_gh_api_preserves_ssh_url() {
    let tkr_bin = env!("CARGO_BIN_EXE_tkr");
    let out = Command::new(tkr_bin)
        .args(["gh", "api", "repos/asyncapi/generator"])
        .output()
        .expect("run tkr gh api");
    assert!(out.status.success());
    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid JSON");
    assert_eq!(parsed["ssh_url"], "git@github.com:asyncapi/generator.git");
    assert!(parsed.get("followers_url").is_none());
}

#[test]
#[ignore = "requires live network"]
fn live_curl_docs_rs_compacts_cleanly() {
    let tkr_bin = env!("CARGO_BIN_EXE_tkr");
    let out = Command::new(tkr_bin)
        .args(["curl", "-sL", "https://docs.rs/memchr/latest/memchr/"])
        .output()
        .expect("run tkr curl");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("memchr"));
    assert!(!stdout.contains("<script>"));
}

#[test]
#[ignore = "requires live gh auth and network"]
fn live_gh_issue_view_preserves_issue_details() {
    let tkr_bin = env!("CARGO_BIN_EXE_tkr");
    let out = Command::new(tkr_bin)
        .args(["gh", "issue", "view", "2351", "-R", "asyncapi/generator"])
        .output()
        .expect("run tkr gh issue view");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("SyntaxError"));
}

#[test]
#[ignore = "requires live gh auth and network"]
fn live_gh_run_view_logs_caps_and_spills_raw_file() {
    let tmp = std::env::temp_dir().join(format!("tokrim-live-log-{}", fastrand::u64(..)));
    let tkr_bin = env!("CARGO_BIN_EXE_tkr");
    let out = Command::new(tkr_bin)
        .args([
            "gh",
            "run",
            "view",
            "48542850387",
            "-R",
            "asyncapi/generator",
            "--log",
        ])
        .env("TOKRIM_SPILL_DIR", &tmp)
        .output()
        .expect("run tkr gh run view --log");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.len() < 40_000,
        "expected Tier-2 cap, got {} bytes",
        stdout.len()
    );
    assert!(stdout.contains("[tkr: compacted"));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
#[ignore = "requires live network"]
fn live_curl_github_html_compacts_and_spills() {
    let tmp = std::env::temp_dir().join(format!("tokrim-live-html-{}", fastrand::u64(..)));
    let tkr_bin = env!("CARGO_BIN_EXE_tkr");
    let out = Command::new(tkr_bin)
        .args(["curl", "-sL", "https://github.com/asyncapi/generator"])
        .env("TOKRIM_SPILL_DIR", &tmp)
        .output()
        .expect("run tkr curl github");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("generator"));
    assert!(stdout.contains("[tkr: compacted"));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
#[cfg(unix)]
#[ignore = "requires live network"]
fn live_install_script_exits_cleanly_and_removes_temp_dir() {
    let root = std::env::temp_dir().join(format!("tokrim-live-install-{:016x}", fastrand::u64(..)));
    let home = root.join("home");
    let install_dir = root.join("bin");
    let tmp = root.join("tmp");
    fs::create_dir_all(&home).expect("create home");
    fs::create_dir_all(&tmp).expect("create tmp");

    let out = Command::new("bash")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
        .env("HOME", &home)
        .env("TMPDIR", &tmp)
        .env("TOKRIM_INSTALL_DIR", &install_dir)
        .env_remove("TOKRIM_INIT")
        .env_remove("TOKRIM_VERSION")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("XDG_DATA_HOME")
        .output()
        .expect("run install.sh");

    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(install_dir.join("tkr").is_file());
    let leftovers = fs::read_dir(&tmp).expect("read tmp").count();
    assert_eq!(leftovers, 0, "install.sh left its temp dir behind");
    let _ = fs::remove_dir_all(&root);
}
