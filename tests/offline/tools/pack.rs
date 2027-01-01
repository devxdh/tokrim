//! Offline tests for `tkr pack` and `tkr redact`.

use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::Value;
use tokrim::pack::{PackOptions, build_pack, redact_with_summary};

#[test]
fn redact_with_summary_counts_only_new_redactions_and_never_leaks() {
    let tok = "ghp_9K3mQ7pL2vR8nW4xZ6cB1jF5hD0sT";
    let input = format!("already [REDACTED:GITHUB_TOKEN] and new {tok}");
    let summary = redact_with_summary(&input);
    assert!(!summary.text.contains(tok), "{}", summary.text);
    assert_eq!(summary.total_redactions, 1, "{summary:?}");
    assert_eq!(summary.by_kind.get("GITHUB_TOKEN"), Some(&1));

    let clean = redact_with_summary("pub fn ok() { 1 + 1 }");
    assert_eq!(clean.total_redactions, 0);
}

#[test]
fn cli_redact_handles_stdin_check_stats_and_json() {
    let bin = env!("CARGO_BIN_EXE_tkr");
    let tok = "ghp_9K3mQ7pL2vR8nW4xZ6cB1jF5hD0sT";

    // `--check` exits 1 when secret present, suppresses raw text on stdout
    let mut child = Command::new(bin)
        .args(["redact", "--check", "--stats", "--json"])
        .env("TOKRIM_REDACT", "0") // `tkr redact` must stay active even with TOKRIM_REDACT=0
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(format!("token={tok}\n").as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let val: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(val["redacted_count"], 1);
    assert!(val.get("text").is_none(), "--check must omit text");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("GITHUB_TOKEN:1"),
        "{out:?}"
    );

    // Clean stdin exits 0
    let mut clean = Command::new(bin)
        .args(["redact", "--check"])
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    clean
        .stdin
        .take()
        .unwrap()
        .write_all(b"hello world\n")
        .unwrap();
    assert_eq!(clean.wait().unwrap().code(), Some(0));

    // Typo suggestion
    let typo = Command::new(bin)
        .args(["redact", "--chck"])
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    assert_eq!(typo.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&typo.stderr).contains("--check"));
}

#[test]
fn pack_includes_target_full_outlines_neighbors_and_skips_sensitive_files() {
    let dir = crate::common::temp_dir("pack-test");
    fs::create_dir_all(dir.join("src")).unwrap();

    let tok = "ghp_9K3mQ7pL2vR8nW4xZ6cB1jF5hD0sT";
    let target = dir.join("src/target.rs");
    let neighbor = dir.join("src/neighbor.rs");
    fs::write(
        &target,
        format!("pub fn main_logic() {{\n    let k = \"{tok}\";\n    let md = \"```text\\nx\\n```\";\n}}\n"),
    )
    .unwrap();
    fs::write(
        &neighbor,
        "pub fn helper_one(a: i32) -> i32 { a + 1 }\npub fn helper_two(b: i32) -> i32 { b * 2 }\n",
    )
    .unwrap();
    fs::write(dir.join(".env"), format!("SECRET={tok}\n")).unwrap();
    fs::write(dir.join(".env.example"), "SECRET=placeholder\n").unwrap();
    fs::write(dir.join("Cargo.lock"), "huge lockfile\n").unwrap();
    fs::write(dir.join("img.bin"), b"\x00\x01\x02binary").unwrap();

    let opts = PackOptions {
        budget_bytes: 8_000,
        full_neighbors: false,
        redact_secrets: true,
        exts: vec![],
        excludes: vec![],
    };
    let res = build_pack(&[target.clone(), dir.clone()], &opts).unwrap();
    assert!(
        res.full_files.iter().any(|f| f.ends_with("target.rs")),
        "{res:#?}"
    );
    assert!(
        res.outlined_files
            .iter()
            .any(|f| f.ends_with("neighbor.rs")),
        "{res:#?}"
    );
    assert!(res.output.contains("pub fn helper_one"), "{}", res.output);
    assert!(res.output.contains("(outline)"), "{}", res.output);
    assert!(
        res.output.contains("````rust"),
        "embedded ``` must widen fence:\n{}",
        res.output
    );
    assert!(
        !res.output.contains(tok),
        "secret leaked in pack:\n{}",
        res.output
    );
    assert!(res.output.contains("[REDACTED:GITHUB_TOKEN]"));
    assert_eq!(res.redacted_secrets, 1);
    assert_eq!(res.skipped_sensitive, 1);
    assert!(!res.output.contains("Cargo.lock"));
    assert!(!res.output.contains("img.bin"));
    assert!(res.output.contains(".env.example"));

    // Tight budget degrades oversized explicit target cleanly to its outline (no mid-function chop).
    let big = dir.join("src/big.rs");
    let mut big_src = String::from("pub fn alpha() {\n");
    for i in 0..80 {
        big_src.push_str(&format!("    let v_{i} = {i} * 2;\n"));
    }
    big_src.push_str("}\npub fn beta() { let x = 1; }\n");
    fs::write(&big, big_src).unwrap();
    let tight = PackOptions {
        budget_bytes: 1_200,
        ..PackOptions::default()
    };
    let tr = build_pack(&[big], &tight).unwrap();
    assert!(tr.full_files.is_empty(), "{tr:#?}");
    assert_eq!(tr.outlined_files.len(), 1, "{tr:#?}");
    assert!(
        tr.output.contains("alpha") && tr.output.contains("beta"),
        "{}",
        tr.output
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_pack_json_and_dynamic_completions_work() {
    let bin = env!("CARGO_BIN_EXE_tkr");
    let out = Command::new(bin)
        .args(["pack", "src/ui.rs", "--budget=4k", "--ext=rs", "--json"])
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let val: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(val["full_files"][0], "src/ui.rs");
    assert!(val["bytes"].as_u64().unwrap() > 0);

    let comp_pack = Command::new(bin)
        .args(["__complete", "--", "pack", "-"])
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&comp_pack.stdout)
            .lines()
            .any(|l| l == "--budget"),
        "{comp_pack:?}"
    );

    let comp_red = Command::new(bin)
        .args(["__complete", "--", "redact", "-"])
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&comp_red.stdout)
            .lines()
            .any(|l| l == "--check"),
        "{comp_red:?}"
    );
}
