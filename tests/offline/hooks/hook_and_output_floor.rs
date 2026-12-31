//! Offline tests for Claude Code `PreToolUse`/`PostToolUse` setup,
//! declarative filter hook rewrites, recall stats, and output floors.

use std::fs;

use serde_json::Value;
use tokrim::hook;
use tokrim::init::{AgentTarget, apply_hook, remove_hook};
use tokrim::stats::{self, RateSpec};

#[test]
fn claude_hook_installs_and_removes_both_pre_and_post_tool_use() {
    let home = std::env::temp_dir().join(format!("tokrim-wiring-hook-{:016x}", fastrand::u64(..)));
    fs::create_dir_all(home.join(".claude")).unwrap();

    apply_hook(&home, AgentTarget::Claude, false).unwrap();
    let settings_path = home.join(".claude").join("settings.json");
    let val: Value = serde_json::from_str(&fs::read_to_string(&settings_path).unwrap()).unwrap();
    assert_eq!(val["hooks"]["PreToolUse"].as_array().unwrap().len(), 1);
    assert_eq!(val["hooks"]["PostToolUse"].as_array().unwrap().len(), 1);
    assert_eq!(
        val["hooks"]["PostToolUseFailure"].as_array().unwrap().len(),
        1
    );
    assert_eq!(
        val["hooks"]["PreToolUse"][0]["matcher"].as_str(),
        Some("Bash|PowerShell")
    );
    assert_eq!(
        val["hooks"]["PostToolUse"][0]["matcher"].as_str(),
        Some("Bash|PowerShell|mcp__.*|WebFetch")
    );
    assert_eq!(
        val["hooks"]["PostToolUseFailure"][0]["matcher"].as_str(),
        Some("Edit|MultiEdit")
    );

    // Second apply is idempotent.
    apply_hook(&home, AgentTarget::Claude, false).unwrap();
    let val2: Value = serde_json::from_str(&fs::read_to_string(&settings_path).unwrap()).unwrap();
    assert_eq!(val2["hooks"]["PreToolUse"].as_array().unwrap().len(), 1);
    assert_eq!(val2["hooks"]["PostToolUse"].as_array().unwrap().len(), 1);
    assert_eq!(
        val2["hooks"]["PostToolUseFailure"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // Remove cleans up all three hooks cleanly.
    remove_hook(&home, AgentTarget::Claude, false).unwrap();
    let val3: Value = serde_json::from_str(&fs::read_to_string(&settings_path).unwrap()).unwrap();
    assert!(
        val3["hooks"]["PreToolUse"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );
    assert!(
        val3["hooks"]["PostToolUse"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );
    assert!(
        val3["hooks"]["PostToolUseFailure"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn hook_rewrites_embedded_declarative_filter_commands() {
    assert_eq!(
        hook::rewrite_command("dotnet build").as_deref(),
        Some("tkr dotnet build")
    );
    assert_eq!(
        hook::rewrite_command("helm list -A").as_deref(),
        Some("tkr helm list -A")
    );
    assert_eq!(hook::rewrite_command("dotnet build --help"), None);
    assert_eq!(hook::rewrite_command("unknown_custom_bin --flag"), None);
}

#[test]
fn stats_card_renders_recall_percentage_when_recalls_exist() {
    let dir = std::env::temp_dir().join(format!("tokrim-wiring-stats-{:016x}", fastrand::u64(..)));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("stats.tsv");
    stats::record_run_to_path(&path, "rg", 10_000, 1_000, true).unwrap();
    stats::record_run_to_path(&path, "rg", 10_000, 1_000, true).unwrap();
    stats::record_recall_to_path(&path, "rg").unwrap();

    let detailed = stats::read_detailed_from_path(&path).unwrap();
    let card =
        stats::render_stats_card_with_opts(&detailed, None, None, &RateSpec::default(), false);
    assert!(card.contains("recall 50% (1)"), "got:\n{card}");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn clean_pass_spill_pointer_uses_calm_passing_lines_hint() {
    use tokrim::spill::{SpillConfig, maybe_spill_with_hint};

    let dir = std::env::temp_dir().join(format!("tokrim-wiring-spill-{:016x}", fastrand::u64(..)));
    fs::create_dir_all(&dir).unwrap();
    let cfg = SpillConfig {
        dir: dir.clone(),
        min_raw_bytes: 100,
        min_saved_bytes: 50,
        max_output_bytes: 20_480,
        ttl_secs: 3600,
        pointer_on_stdout: true,
        cap_utf8_on_overflow: true,
    };
    let raw = "test a ... ok\n".repeat(120);
    let compacted = b"ok: 120 passed, 0 failed\n";
    let outcome = maybe_spill_with_hint(raw.as_bytes(), compacted, "cargo", &cfg, true).unwrap();
    let ptr = outcome.pointer.unwrap();
    assert!(ptr.contains("passing lines hidden | raw:"), "got: {ptr}");
    assert!(!ptr.contains("compacted "), "got: {ptr}");

    // Any omitted error-like line must still fall back to the standard pointer.
    let raw_with_err = format!("{raw}error[E0001]: hidden\n");
    let outcome_err =
        maybe_spill_with_hint(raw_with_err.as_bytes(), compacted, "cargo", &cfg, true).unwrap();
    let ptr_err = outcome_err.pointer.unwrap();
    assert!(
        ptr_err.contains("err-like in raw not shown"),
        "got: {ptr_err}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ls_recursive_prunes_noise_directories_and_keeps_source_files() {
    use tokrim::transformer::{TransformContext, Transformer, fs::FsTransformer};

    let raw = ".:\nCargo.toml\nsrc\ntarget\n\n./src:\nmain.rs\nlib.rs\n\n./target:\ndebug\n\n./target/debug:\nfoo.o\nbar.o\n";
    let args = vec!["-R".to_string()];
    let ctx = TransformContext {
        tool: "ls",
        args: &args,
    };
    let res = FsTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(out.contains("main.rs"), "got:\n{out}");
    assert!(!out.contains("foo.o"), "got:\n{out}");
    assert!(out.contains("(hid target("), "got:\n{out}");
}

#[test]
fn tiny_test_runner_output_passes_through_verbatim() {
    use tokrim::router::Pipeline;
    use tokrim::transformer::apply_pipeline_with_pointer;

    let raw = b"    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.04s\n";
    let args = vec!["check".to_string(), "--locked".to_string()];
    let out = apply_pipeline_with_pointer(Pipeline::Cargo, "cargo", &args, raw.to_vec());
    assert_eq!(out.bytes, raw);
    assert!(!out.spilled);
}

#[test]
fn hook_mode_passes_small_moderate_cut_through_verbatim() {
    use tokrim::router::Pipeline;
    use tokrim::runner::set_hook_mode;
    use tokrim::transformer::apply_pipeline_with_pointer;

    // ~1.0 KB of distinct log lines where stripping ISO timestamps trims ~35% (~336 B,
    // which is < 512 B saved and < 60%): under hook mode, Do-No-Harm passes it through
    // verbatim so tiny commands never cause turn tax.
    let messages = [
        "bootstrapped HTTP listener on bind address 0.0.0.0:8080",
        "loaded TLS certificate bundle from /etc/ssl/certs",
        "initialized connection pool max_idle=12 max_open=48",
        "applied schema migration v042_add_session_tokens",
        "registered webhook handler for release-published",
        "warming LRU cache for repository metadata index",
        "started background metrics exporter on port 9091",
        "verified upstream health probe latency=4.2ms ok",
        "mounted static asset directory /var/www/public",
        "enabled graceful shutdown signal trap SIGTERM",
        "configured rate limiter burst=200 window=60s",
        "server ready accepting inbound client traffic",
    ];
    let mut raw = String::new();
    for (i, msg) in messages.iter().enumerate() {
        raw.push_str(&format!("2026-12-25T10:00:{i:02}Z INFO {msg}\n"));
    }
    assert!(raw.len() > 800 && raw.len() < 1_536, "len={}", raw.len());

    set_hook_mode(true);
    let args = vec!["logs".to_string()];
    let out = apply_pipeline_with_pointer(Pipeline::Logs, "docker", &args, raw.as_bytes().to_vec());
    set_hook_mode(false);

    assert_eq!(
        out.bytes,
        raw.as_bytes(),
        "expected verbatim passthrough in hook mode"
    );
    assert!(!out.spilled);
}

#[test]
fn min_bytes_env_override_respects_floor() {
    use std::process::Command;

    // Run `tkr pipe` with TOKRIM_MIN_BYTES=10000 on a 2 KB log payload: must pass through verbatim.
    let raw = "2026-12-25T10:00:00Z INFO repeating step ok\n".repeat(50);
    assert!(raw.len() > 1_500 && raw.len() < 10_000);

    let bin = env!("CARGO_BIN_EXE_tkr");
    let mut child = Command::new(bin)
        .args(["pipe", "--logs"])
        .env("TOKRIM_MIN_BYTES", "10000")
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn tkr pipe");
    {
        use std::io::Write;
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(raw.as_bytes())
            .unwrap();
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, raw.as_bytes());

    // The floor must still redact credentials instead of returning raw secrets.
    let token = "aaaaaaaaaaaaaaaaaaaa";
    let secret_line = format!("Authorization: BEARER {token}\n");
    let mut child = Command::new(bin)
        .args(["pipe", "--logs"])
        .env("TOKRIM_MIN_BYTES", "10000")
        .env("TOKRIM_REDACT", "1")
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn tkr pipe");
    {
        use std::io::Write;
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(secret_line.as_bytes())
            .unwrap();
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("[REDACTED:BEARER_TOKEN]"),
        "floor bypassed redaction: {stdout:?}"
    );
    assert!(!stdout.contains(token), "floor leaked token: {stdout:?}");

    // Under TOKRIM_MIN_BYTES floor, JSON with an unterminated PEM block must stay valid JSON.
    let json_pem = r#"{"msg":"-----BEGIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEAtruncated"}"#;
    let mut child = Command::new(bin)
        .args(["pipe", "--json"])
        .env("TOKRIM_MIN_BYTES", "10000")
        .env("TOKRIM_REDACT", "1")
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn tkr pipe --json");
    {
        use std::io::Write;
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(json_pem.as_bytes())
            .unwrap();
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(
        serde_json::from_slice::<serde_json::Value>(&output.stdout).is_ok(),
        "TOKRIM_MIN_BYTES floor produced invalid JSON: {}",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn cli_max_bytes_flag_and_env_override_precedence() {
    use std::process::Command;

    // ~14 KB of genuinely distinct lines (no repeated template) so `LogsTransformer`
    // does not collapse them and Tier-2 capping at `--max-bytes 9216` is directly exercised.
    let mut raw = String::new();
    let words = [
        "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel", "india",
        "juliet", "kilo", "lima", "mike", "november", "oscar", "papa",
    ];
    for i in 0..240 {
        let a = words[i % words.len()];
        let b = words[(i * 7 + 3) % words.len()];
        let c = words[(i * 11 + 5) % words.len()];
        let d = words[(i * 13 + 1) % words.len()];
        raw.push_str(&format!(
            "entry_{i:03} {a}_{b}_{c}_{d}_{} unique_val_{}\n",
            i * 97,
            i * 313
        ));
    }
    assert!(
        raw.len() > 11_000 && raw.len() < 16_000,
        "len={}",
        raw.len()
    );

    let bin = env!("CARGO_BIN_EXE_tkr");
    let run_pipe = |extra_args: &[&str], env_max: Option<&str>| {
        let mut cmd = Command::new(bin);
        cmd.args(extra_args)
            .args(["pipe", "--logs"])
            .env("TOKRIM_NO_UPDATE_CHECK", "1")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        if let Some(v) = env_max {
            cmd.env("TOKRIM_MAX_BYTES", v);
        } else {
            cmd.env_remove("TOKRIM_MAX_BYTES");
        }
        let mut child = cmd.spawn().expect("spawn tkr pipe");
        {
            use std::io::Write;
            child
                .stdin
                .as_mut()
                .unwrap()
                .write_all(raw.as_bytes())
                .unwrap();
        }
        child.wait_with_output().unwrap()
    };

    // With `--max-bytes 9216`, output is capped near 9.2 KB + pointer.
    let out_capped = run_pipe(&["--max-bytes", "9216"], None);
    assert!(out_capped.status.success());
    assert!(
        out_capped.stdout.len() < 9_800,
        "expected ~9.2 KB cap, got {}",
        out_capped.stdout.len()
    );
    let capped_text = String::from_utf8_lossy(&out_capped.stdout);
    assert!(capped_text.contains("raw:"), "{capped_text}");

    // Explicit `TOKRIM_MAX_BYTES=20000` wins over `--max-bytes 9216`.
    let out_env_wins = run_pipe(&["--max-bytes", "9216"], Some("20000"));
    assert!(out_env_wins.status.success());
    assert_eq!(out_env_wins.stdout.len(), raw.len());

    // Values below 1,024 are safely ignored rather than destroying output.
    let out_tiny = run_pipe(&["--max-bytes", "10"], None);
    assert!(out_tiny.status.success());
    assert_eq!(out_tiny.stdout.len(), raw.len());
}

#[test]
fn python_module_routing_and_unittest_compaction() {
    use tokrim::router::{self, Pipeline};
    use tokrim::transformer::{TransformContext, Transformer, pytool::PyToolTransformer};

    let py_args = vec!["-m".to_string(), "pytest".to_string(), "tests/".to_string()];
    let (m, rest) = router::python_module_invocation("python3", &py_args).unwrap();
    assert_eq!(m.module, "pytest");
    assert_eq!(m.pipeline, Pipeline::Pytest);
    assert_eq!(rest, ["tests/"]);
    assert!(!router::python_module_should_bypass(m.module, rest));
    assert!(router::python_module_should_bypass(
        "pytest",
        &["--pdb".into()]
    ));

    let unit_args = vec!["-u".to_string(), "-m".to_string(), "unittest".to_string()];
    let (u, urest) = router::python_module_invocation("/venv/bin/python3", &unit_args).unwrap();
    assert_eq!(u.module, "unittest");
    assert!(urest.is_empty());
    assert!(!router::python_module_should_bypass("unittest", urest));
    assert!(router::python_module_should_bypass(
        "unittest",
        &["--help".into()]
    ));

    // Verbose unittest output collapses passing lines and dot rows, preserving FAIL blocks verbatim.
    let mut raw = String::new();
    for i in 0..30 {
        raw.push_str(&format!(
            "test_ok_{i} (tests.test_app.AppTests.test_ok_{i}) ... ok\n"
        ));
    }
    raw.push_str("test_skip_1 (tests.test_app.AppTests.test_skip_1) ... skipped 'linux only'\n");
    raw.push_str("test_bad (tests.test_app.AppTests.test_bad) ... FAIL\n\n");
    raw.push_str("======================================================================\n");
    raw.push_str("FAIL: test_bad (tests.test_app.AppTests.test_bad)\n");
    raw.push_str("----------------------------------------------------------------------\n");
    raw.push_str("AssertionError: 1 != 2\n\n");
    raw.push_str("----------------------------------------------------------------------\n");
    raw.push_str("Ran 32 tests in 0.041s\n\nFAILED (failures=1, skipped=1)\n");

    let ctx = TransformContext {
        tool: "unittest",
        args: &[],
    };
    let res = PyToolTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(out.contains("unittest: 30 passed, 1 skipped"), "{out}");
    assert!(out.contains("AssertionError: 1 != 2"), "{out}");
    assert!(out.contains("Ran 32 tests in 0.041s"), "{out}");
    assert!(out.contains("FAILED (failures=1, skipped=1)"), "{out}");
    assert!(!out.contains("test_ok_10"), "{out}");
}
