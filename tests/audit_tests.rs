//! Offline tests for `tkr audit`.

use std::fs;
use std::path::PathBuf;

use tokrim::audit::{
    AuditEntry, AuditOptions, AuditReport, SkippedEntry, detect_project_kinds, render_human,
    render_json, render_share_markdown, run_audit_in_dir, run_audit_with_options,
};
use tokrim::stats::RateSpec;

fn make_temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("tokrim-audit-test-{}-{}", std::process::id(), name));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn default_opts(dir: PathBuf) -> AuditOptions {
    AuditOptions {
        dir,
        checks: false,
        with_tests: false,
        online: false,
        sample: false,
        share: false,
        json: false,
        no_color: true,
        out_path: None,
        rate: RateSpec::default(),
        timeout_secs: Some(5),
        file: None,
        custom_cmd: None,
    }
}

#[test]
fn detects_common_project_kinds() {
    let dir = make_temp_dir("kinds");
    fs::create_dir_all(dir.join(".git")).unwrap();
    fs::write(dir.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    fs::write(dir.join("pyproject.toml"), "[project]\nname = \"demo\"\n").unwrap();
    fs::write(dir.join("package.json"), "{}").unwrap();
    fs::write(dir.join("tsconfig.json"), "{}").unwrap();
    fs::write(dir.join("go.mod"), "module demo\n").unwrap();

    let kinds = detect_project_kinds(&dir);
    for expected in ["git", "rust", "python", "js/ts", "typescript", "go"] {
        assert!(
            kinds.iter().any(|k| k == expected),
            "missing {expected} in {kinds:?}"
        );
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn renders_human_share_and_json_reports() {
    let report = AuditReport {
        dir: PathBuf::from("/tmp/my-app"),
        mode_label: "read-only, fast".to_string(),
        detected: vec!["git".to_string(), "rust".to_string()],
        with_tests: false,
        checks: false,
        online: false,
        may_write_cache_tools: vec![],
        elapsed_ms: 420,
        rate: RateSpec {
            per_m_tokens: 2.0,
            label: Some("sonnet"),
        },
        entries: vec![AuditEntry {
            label: "git log -n 40".to_string(),
            tool: "git".to_string(),
            raw_bytes: 4000,
            compacted_bytes: 800,
            exit_code: 0,
            duration_ms: 55,
            kept_note: "120 -> 40 lines (exit 0)".to_string(),
            raw_sample: "commit abc\nAuthor: dev\n".to_string(),
            compacted_sample: "abc fix thing\n".to_string(),
        }],
        skipped: vec![
            SkippedEntry {
                label: "cargo check".to_string(),
                reason: "skipped by default (pass --checks)".to_string(),
            },
            SkippedEntry {
                label: "cargo test".to_string(),
                reason: "skipped by default (pass --with-tests)".to_string(),
            },
        ],
        also_available: vec!["docker".to_string()],
    };

    let human = render_human(&report, true, false);
    assert!(human.contains("tkr audit"));
    assert!(human.contains("my-app"));
    assert!(human.contains("git log -n 40"));
    assert!(human.contains("80%"));
    assert!(human.contains("120 -> 40 lines (exit 0)"));
    assert!(human.contains("Sample: git log -n 40"));
    assert!(human.contains("cargo check"));
    assert!(human.contains("cargo test"));
    assert!(human.contains("Also detected in this repo"));
    assert!(human.contains("docker"));
    assert!(human.contains("tkr audit --checks --with-tests"));
    assert!(human.contains("tkr init --hook"));

    let share = render_share_markdown(&report);
    assert!(share.contains("### `tkr audit` — `my-app`"));
    assert!(share.contains("| `git log -n 40` |"));
    assert!(share.contains("| **Total** |"));

    let json_text = render_json(&report, true);
    let parsed: serde_json::Value = serde_json::from_str(&json_text).unwrap();
    assert_eq!(parsed["totals"]["raw_bytes"], 4000);
    assert_eq!(parsed["totals"]["tkr_bytes"], 800);
    assert_eq!(parsed["totals"]["saved_bytes"], 3200);
    assert_eq!(parsed["totals"]["saved_pct"], 80);
    assert_eq!(parsed["totals"]["est_tokens_saved"], 800);
    assert_eq!(parsed["commands"][0]["kept"], "120 -> 40 lines (exit 0)");
    assert_eq!(parsed["also_available"][0], "docker");
    assert_eq!(parsed["sample"]["command"], "git log -n 40");
    assert_eq!(parsed["skipped"][0]["command"], "cargo check");
}

#[test]
fn skips_checks_and_tests_by_default_on_non_git_dir() {
    let dir = make_temp_dir("empty");
    fs::write(dir.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    fs::write(dir.join("lib.rs"), "pub fn hello() {}\n").unwrap();

    let report = run_audit_in_dir(&default_opts(dir.clone()));

    assert!(report.skipped.iter().any(|s| s.label == "git"));
    assert!(report.skipped.iter().any(|s| s.label == "cargo check"));
    assert!(report.skipped.iter().any(|s| s.label == "cargo test"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn detects_repo_signals_without_leaking_unrelated_tools() {
    let dir = make_temp_dir("signals");
    fs::create_dir_all(dir.join(".git")).unwrap();
    fs::write(
        dir.join(".git").join("config"),
        "[remote \"origin\"]\n\turl = https://github.com/acme/demo.git\n",
    )
    .unwrap();
    fs::write(dir.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    fs::write(dir.join("Dockerfile"), "FROM rust:1.80\n").unwrap();
    fs::write(
        dir.join("pyproject.toml"),
        "[project]\nname = \"demo\"\n[tool.ruff]\nline-length = 100\n",
    )
    .unwrap();
    fs::write(
        dir.join("package.json"),
        r#"{"scripts":{"test":"vitest"},"devDependencies":{"vitest":"^1.0","eslint":"^9.0"}}"#,
    )
    .unwrap();

    let sig = tokrim::audit::RepoSignals::detect(&dir);
    assert!(sig.git && sig.is_github && !sig.is_gitlab);
    assert!(sig.rust && sig.docker && !sig.k8s && !sig.terraform);
    assert!(sig.python && sig.python_ruff && !sig.python_mypy);
    assert!(sig.js_ts && sig.has_npm_test && sig.vitest && sig.eslint && !sig.jest);

    // Ensure a plain Cargo repo never reports docker/kubectl/glab as skipped.
    let rust_only = make_temp_dir("rust-only");
    fs::write(rust_only.join("Cargo.toml"), "[package]\nname = \"solo\"\n").unwrap();
    let report = run_audit_in_dir(&default_opts(rust_only.clone()));
    assert!(!report.skipped.iter().any(|s| s.label.starts_with("docker")));
    assert!(
        !report
            .skipped
            .iter()
            .any(|s| s.label.starts_with("kubectl"))
    );
    assert!(!report.skipped.iter().any(|s| s.label.starts_with("gh ")));

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&rust_only);
}

#[test]
fn file_replay_scores_saved_json_without_commands() {
    let dir = make_temp_dir("file-replay");
    let json_path = dir.join("sample.json");
    let payload = r#"[
  {"id": 1, "name": "alpha", "empty": null, "notes": ""},
  {"id": 2, "name": "beta", "empty": null, "notes": ""}
]"#;
    fs::write(&json_path, payload).unwrap();

    let mut opts = default_opts(dir.clone());
    opts.file = Some(json_path);
    let report = run_audit_with_options(&opts);

    assert_eq!(report.mode_label, "file replay");
    assert_eq!(report.entries.len(), 1);
    assert!(report.entries[0].compacted_bytes < report.entries[0].raw_bytes);
    assert!(report.entries[0].kept_note.contains("valid JSON"));

    let _ = fs::remove_dir_all(&dir);
}
