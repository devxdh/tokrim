use tokrim::transformer::logs::LogsTransformer;
use tokrim::transformer::markdown::MarkdownTransformer;
use tokrim::transformer::{TransformContext, Transformer};

fn s(slice: &[&str]) -> Vec<String> {
    slice.iter().map(|v| (*v).to_string()).collect()
}

fn fixture(name: &str) -> Vec<u8> {
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests/fixtures");
    path.push(name);
    std::fs::read(path).expect("fixture missing")
}

#[test]
fn markdown_compacts_gh_pr_view_and_preserves_code_and_details() {
    let raw = fixture("gh_pr_view.md");
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["pr", "view", "42"]),
    };
    let res = MarkdownTransformer.transform(&raw, &ctx);
    let out = String::from_utf8(res.output).expect("valid utf8");

    assert!(res.compacted);
    // Bloat removed
    assert!(!out.contains("bot-telemetry"));
    assert!(!out.contains("img.shields.io"));
    assert!(!out.contains("PHN2Zy"));
    assert!(!out.contains("<svg width=\"24\""));
    // <details> unfolded so review findings are visible
    assert!(out.contains("Review findings (1 critical)"));
    assert!(out.contains("stderr` should be inherited"));
    assert!(!out.contains("<details>"));
    // Code block 100% preserved
    assert!(out.contains("const SVG: &str = \"<svg><path d=\\\"M0 0\\\"/></svg>\";"));
    assert!(out.contains("<!-- keep this inside code block -->"));
    assert!(out.contains("data:image/png;base64,iVBORw0KGgoAAAANSUhEUg=="));
    // Meaningful size reduction
    assert!(
        out.len() * 100 <= raw.len() * 60,
        "expected >=40% reduction, got {} -> {}",
        raw.len(),
        out.len()
    );
}

#[test]
fn logs_compacts_ci_failure_and_keeps_compiler_error() {
    let raw = fixture("gh_run_failed.log");
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["run", "view", "100", "--log-failed"]),
    };
    let res = LogsTransformer.transform(&raw, &ctx);
    let out = String::from_utf8(res.output).expect("valid utf8");

    assert!(res.compacted);
    // Timestamps and ANSI escapes stripped
    assert!(!out.contains("2026-12-10T12:00:01"));
    assert!(!out.contains("\x1b["));
    // Repeated "Downloading crates..." deduplicated
    assert_eq!(out.matches("Downloading crates...").count(), 1);
    // Compiler error preserved verbatim
    assert!(out.contains("error[E0308]: mismatched types"));
    assert!(out.contains("expected `Pipeline`, found integer"));
    assert!(
        out.len() * 100 <= raw.len() * 65,
        "expected >=35% reduction, got {} -> {}",
        raw.len(),
        out.len()
    );
}

#[test]
fn logs_strips_gh_tab_delimited_job_step_and_bom() {
    let raw = "Build\tRun tests\t\u{feff}2026-12-10T12:10:40.1521623Z ##[group]Setup\nBuild\tRun tests\t2026-12-10T12:10:40.1550000Z Compiling dens\nBuild\tRun tests\t2026-12-10T12:10:40.1560000Z error[E0308]: mismatched types\n";
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["run", "view", "1", "--log"]),
    };
    let res = LogsTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(out.contains("=== Build / Run tests ==="));
    assert!(!out.contains("2026-12-10T12:10:40"));
    assert!(!out.contains("##[group]"));
    assert!(out.contains("error[E0308]: mismatched types"));
}

#[test]
fn logs_strip_rfc3339_offset_timestamps_without_mangling_z_in_message() {
    let raw = "\
2026-12-20T09:15:00+01:00 ERROR: Zaptec OCPP failed\n\
2026-12-20T09:15:00.123456-05:00 WARN: Zero rows\n\
2026-12-20T09:15:00+0100 INFO: Zone ready\n\
2026-12-20T09:15:00 ERROR: Zero\n\
2026-12-20T09:15:00+01:00 æøå Z\n\
2026-12-20T09:15:00.1000000Z DEBUG: Zip complete\n";
    let ctx = TransformContext {
        tool: "pipe",
        args: &s(&["--log"]),
    };
    let res = LogsTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert_eq!(
        out,
        "\
ERROR: Zaptec OCPP failed\n\
WARN: Zero rows\n\
INFO: Zone ready\n\
2026-12-20T09:15:00 ERROR: Zero\n\
æøå Z\n\
DEBUG: Zip complete\n"
    );
}

#[test]
fn markdown_unfolds_quoted_details_with_picture_and_strips_empty_alt_icons() {
    let raw = "![](https://sonarsource.github.io/passed-16px.png '') [0 New issues](https://sonarcloud.io)\n> <details>\n> <summary><strong><picture><img src=\"x\"></picture> Run configuration</strong></summary>\n> <dl><dd>\n> - Mode: Auto\n> </dd></dl>\n> </details>\n";
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["pr", "view", "2356", "-c"]),
    };
    let res = MarkdownTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(!out.contains("passed-16px.png"));
    assert!(!out.contains("<picture>"));
    assert!(!out.contains("<dl>"));
    assert!(out.contains("### Run configuration"));
    assert!(out.contains("Mode: Auto"));
}

// ============================================================================
// 3. Spill-to-File Tests
// ============================================================================

#[test]
fn markdown_strips_bot_promo_footers_when_enabled() {
    let raw = "Real review comment.\n\nThanks for using [CodeRabbit](https://coderabbit.ai)! It's free for OSS.\n[![Add Dosu to your team](https://img.shields.io/badge/Add%20Dosu-1f6feb)](https://app.dosu.dev)\n";
    let out = tokrim::transformer::markdown::compact_with_options(raw, true);
    assert!(out.contains("Real review comment."));
    assert!(!out.contains("Thanks for using [CodeRabbit]"));
    assert!(!out.contains("Add Dosu to your team"));
}

#[test]
fn markdown_empty_input_passes_through_as_zero_bytes() {
    assert_eq!(tokrim::transformer::markdown::compact(""), "");
    assert_eq!(tokrim::transformer::markdown::compact("   \n\n"), "");
}

#[test]
fn diff_omits_lockfiles_and_preserves_source_code_diffs() {
    use tokrim::transformer::diff::DiffTransformer;

    let raw = "\
diff --git a/Cargo.lock b/Cargo.lock
index 1111111..2222222 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -1,4 +1,4 @@
 [[package]]
 name = \"serde\"
-version = \"1.0.0\"
+version = \"1.0.1\"
diff --git a/src/main.rs b/src/main.rs
index 3333333..4444444 100644
--- a/src/main.rs
+++ b/src/main.rs
@@ -1,3 +1,3 @@
-fn old() {}
+fn new() {}
";
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["pr", "diff", "42"]),
    };
    let res = DiffTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(out.contains("[tkr: omitted lockfile diff Cargo.lock"));
    assert!(!out.contains("version = \"1.0.1\""));
    assert!(out.contains("diff --git a/src/main.rs b/src/main.rs"));
    assert!(out.contains("+fn new() {}"));
}

#[test]
fn diff_keeps_small_lockfile_only_pr_inline() {
    use tokrim::transformer::diff::DiffTransformer;

    let raw = "\
diff --git a/package-lock.json b/package-lock.json
index 1111111..2222222 100644
--- a/package-lock.json
+++ b/package-lock.json
@@ -10,2 +10,2 @@
-  \"version\": \"7.6.5\"
+  \"version\": \"7.6.6\"
";
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["pr", "diff", "2356"]),
    };
    let res = DiffTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(!res.compacted);
    assert!(out.contains("7.6.6"));
}

#[test]
fn list_compacts_tabular_gh_output() {
    use tokrim::transformer::list::ListTransformer;

    let raw = "42\tfeat: add tkr init\tOPEN\t\t\t2026-12-10T00:00:00Z\n43\tfix: bug\tMERGED\t\t2026-12-10T01:00:00Z\n";
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["pr", "list"]),
    };
    let res = ListTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(out.contains("42 | feat: add tkr init | OPEN"));
    assert!(out.contains("43 | fix: bug | MERGED"));
}

#[test]
fn markdown_handles_uppercase_svg_and_summary_with_attributes() {
    let raw = "<SVG width=\"16\"><path/></SVG>\n<details>\n<summary class=\"x\">Check details</summary>\nFound bug\n</details>\n";
    let out = tokrim::transformer::markdown::compact(raw);
    assert!(!out.contains("<SVG"));
    assert!(out.contains("### Check details"));
    assert!(out.contains("Found bug"));
}

#[test]
fn logs_strips_ansi_osc_hyperlinks() {
    let raw = b"\x1b]8;;https://example.com\x1b\\Click here\x1b]8;;\x1b\\\nerror: failed\n";
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["run", "view", "1", "--log"]),
    };
    let res = LogsTransformer.transform(raw, &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(out.contains("Click here"));
    assert!(!out.contains("\x1b]"));
    assert!(out.contains("error: failed"));
}

#[test]
fn list_trims_iso_timestamps_and_shrinks_piped_gh_pr_list() {
    use tokrim::transformer::list::ListTransformer;

    let raw = "2350\tfix: clear stop event\tzdantea:fix/ws\tOPEN\t2026-12-06T20:08:21Z\n\
               2347\tci: prevent duplicate prs\tuser:fix/docs\tOPEN\t2026-12-05T10:33:40Z\n";
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["pr", "list"]),
    };
    let res = ListTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(out.len() < raw.len());
    assert!(out.contains("2026-12-06\n"));
    assert!(!out.contains("T20:08:21Z"));
}

#[test]
fn pr_checks_summarizes_passing_and_preserves_failing_with_urls() {
    use tokrim::transformer::list::ListTransformer;

    let all_green = "\
Analyze (actions)\tpass\t40s\thttps://github.com/org/repo/actions/runs/1/job/10\t\n\
Lint\tpass\t12s\thttps://github.com/org/repo/actions/runs/1/job/11\t\n\
CodeRabbit\tskipping\t0\thttps://app.coderabbit.ai/pr/1\t\n";
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["-R", "org/repo", "pr", "checks", "2356"]),
    };
    let green_res = ListTransformer.transform(all_green.as_bytes(), &ctx);
    let green_out = String::from_utf8(green_res.output).unwrap();
    assert!(green_res.compacted);
    assert_eq!(green_out, "Checks: 2 passed, 1 skipped\n");

    let mixed = "\
Analyze (actions)\tpass\t40s\thttps://github.com/org/repo/actions/runs/1/job/10\t\n\
Unit tests (ubuntu)\tfail\t1m12s\thttps://github.com/org/repo/actions/runs/2/job/20\t\n\
Acceptance tests (py)\tpending\t0\thttps://github.com/org/repo/actions/runs/2/job/21\t\n\
CodeRabbit\tskipping\t0\thttps://app.coderabbit.ai/pr/1\t\n";
    let mixed_res = ListTransformer.transform(mixed.as_bytes(), &ctx);
    let mixed_out = String::from_utf8(mixed_res.output).unwrap();
    assert!(mixed_out.contains(
        "Unit tests (ubuntu) | fail | 1m12s | https://github.com/org/repo/actions/runs/2/job/20"
    ));
    assert!(mixed_out.contains(
        "Acceptance tests (py) | pending | 0 | https://github.com/org/repo/actions/runs/2/job/21"
    ));
    assert!(!mixed_out.contains("job/10"));
    assert!(mixed_out.ends_with("Checks: 1 passed, 1 skipped, 2 attention\n"));
}

#[test]
fn list_compacts_kubectl_space_padded_tables_losslessly() {
    use tokrim::transformer::list::ListTransformer;

    let raw = "\
NAME                          READY   STATUS             RESTARTS        AGE\n\
web-deployment-7d9f8b-abcde   1/1     Running            0               5d\n\
worker-0                      0/1     CrashLoopBackOff   4 (12m ago)     1h\n";
    let ctx = TransformContext {
        tool: "kubectl",
        args: &s(&["get", "pods"]),
    };
    let res = ListTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(out.len() < raw.len());
    assert!(out.contains("NAME | READY | STATUS | RESTARTS | AGE\n"));
    assert!(out.contains("worker-0 | 0/1 | CrashLoopBackOff | 4 (12m ago) | 1h\n"));
}

#[test]
fn describe_compacts_kubectl_describe_output_losslessly() {
    use tokrim::transformer::describe::DescribeTransformer;

    let raw = concat!(
        "Name:                 coredns-abc\n",
        "Namespace:            kube-system\n",
        "Priority:             2000000000\n",
        "Annotations:          <none>\n",
        "                      kubectl.kubernetes.io/last-applied-configuration: {\"kind\":\"Pod\"}\n",
        "IP:                   \n",
        "Taints:               <none>\n",
        "Containers:\n",
        "  coredns:\n",
        "    Image:            registry.k8s.io/coredns/coredns:v1.14.2\n",
        "    Container ID:     \n",
        "Events:\n",
        "  Type    Reason     Age   From               Message\n",
        "  Normal  Scheduled  14s   default-scheduler  Successfully assigned pod\n",
    );

    let ctx = TransformContext {
        tool: "kubectl",
        args: &s(&["describe", "pod", "coredns-abc"]),
    };
    let res = DescribeTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(out.len() < raw.len());
    assert!(out.contains("Name: coredns-abc\n"));
    assert!(out.contains("  coredns:\n    Image: registry.k8s.io/coredns/coredns:v1.14.2\n"));
    assert!(out.contains("kubectl.kubernetes.io/last-applied-configuration: <omitted>\n"));
    assert!(!out.contains("<none>"));
    assert!(!out.contains("Container ID:"));
    assert!(
        out.contains(
            "  Normal | Scheduled | 14s | default-scheduler | Successfully assigned pod\n"
        )
    );
}

#[test]
fn list_deduplicates_glab_mr_and_release_columns() {
    use tokrim::transformer::list::ListTransformer;

    let raw = "\
!4785\tgitlab-org/cli!4785\tchore(deps): update\t(main) <- (renovate/jwt)\n\
v1.140.0\tv1.140.0\tabout 1 day ago\n";
    let ctx = TransformContext {
        tool: "glab",
        args: &s(&["mr", "list"]),
    };
    let res = ListTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(out.contains("gitlab-org/cli!4785 | chore(deps): update | (main) <- (renovate/jwt)\n"));
    assert!(out.contains("v1.140.0 | 1 day ago\n"));
}

#[test]
fn logs_handles_non_ascii_near_timestamp_boundary_without_panicking() {
    let raw = "2026-12-10T12:00:\u{00e9}Z first line\n2026-12-10T12:00:0\u{00e9}Z second line\n";
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["run", "view", "--log"]),
    };
    let res = LogsTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(out.contains("first line"));
    assert!(out.contains("second line"));
}

#[test]
fn markdown_strips_gh_empty_comment_meta_and_bot_links() {
    let raw = "\
author:\tchangeset-bot\n\
association:\tnone\n\
edited:\tfalse\n\
status:\tnone\n\
--\n\
### No Changeset found\n\
[Click here to learn what changesets are](https://changesets.dev/faq)\n\
author:\treviewer\n\
association:\tmember\n\
edited:\ttrue\n\
--\n\
Looks good!\n";
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["pr", "view", "1", "-c"]),
    };
    let res = MarkdownTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(!out.contains("association:\tnone"));
    assert!(!out.contains("edited:\tfalse"));
    assert!(!out.contains("status:\tnone"));
    assert!(!out.contains("changesets.dev/faq"));
    assert!(out.contains("association:\tmember"));
    assert!(out.contains("edited:\ttrue"));
    assert!(out.contains("Looks good!"));
}

#[test]
fn git_status_strips_hints_and_keeps_all_files() {
    use tokrim::transformer::git::GitTransformer;

    let raw = "\
On branch main\n\
Your branch is up to date with 'origin/main'.\n\
\n\
Changes not staged for commit:\n\
  (use \"git add <file>...\" to update what will be committed)\n\
  (use \"git restore <file>...\" to discard changes)\n\
\tmodified:   src/main.rs\n\
\n\
Untracked files:\n\
  (use \"git add <file>...\" to include in what will be committed)\n\
\tsrc/new_file.rs\n";
    let ctx = TransformContext {
        tool: "git",
        args: &s(&["status"]),
    };
    let res = GitTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(!out.contains("use \"git add"));
    assert!(!out.contains("use \"git restore"));
    assert!(out.contains("On branch main"));
    assert!(out.contains("modified:   src/main.rs"));
    assert!(out.contains("src/new_file.rs"));
}

#[test]
fn git_log_compacts_commits_preserving_sha_date_author_subject() {
    use tokrim::transformer::git::GitTransformer;

    let raw = "\
commit 1ecda9e1234567890abcdef1234567890abcdef12 (HEAD -> main)\n\
Author: Dev Dhanadiya <dev@example.com>\n\
Date:   Fri Dec 18 19:38:00 2026 +0530\n\
\n\
    feat: expand read-only subcommands\n\
\n\
    Signed-off-by: Dev <dev@example.com>\n";
    let ctx = TransformContext {
        tool: "git",
        args: &s(&["log", "-n", "1"]),
    };
    let res = GitTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert_eq!(
        out.trim(),
        "1ecda9e123 | 2026-12-18 | Dev Dhanadiya | feat: expand read-only subcommands"
    );
}

#[test]
fn git_log_preserves_non_ascii_date_without_panicking() {
    use tokrim::transformer::git::GitTransformer;

    let raw = "\
commit 1ecda9e1234567890abcdef1234567890abcdef12\n\
Author: Dev <dev@example.com>\n\
Date:   2026-12-aø\n\
\n\
    fix: utf8 date handling\n";
    let ctx = TransformContext {
        tool: "git",
        args: &s(&["log", "-n", "1"]),
    };
    let res = GitTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert_eq!(
        out.trim(),
        "1ecda9e123 | 2026-12-aø | Dev | fix: utf8 date handling"
    );
}

#[test]
fn pytest_passing_run_collapses_to_summary_line() {
    use tokrim::transformer::pytest::PytestTransformer;

    let raw = "\
============================= test session starts ==============================\n\
platform linux -- Python 3.15.2, pytest-9.2.0, pluggy-1.7.0\n\
cachedir: .pytest_cache\n\
rootdir: /tmp/app\n\
collecting ... \rcollected 3 items\n\
\n\
tests/test_a.py::test_one PASSED                                         [ 33%]\n\
tests/test_a.py::test_two PASSED                                         [ 66%]\n\
tests/test_a.py::test_skip SKIPPED (win only)                            [100%]\n\
\n\
=============================== warnings summary ===============================\n\
tests/test_a.py::test_one\n\
  /tmp/app/tests/test_a.py:4: DeprecationWarning: old api\n\
    warnings.warn('old api')\n\
-- Docs: https://docs.pytest.org/en/stable/how-to/capture-warnings.html\n\
=================== 2 passed, 1 skipped, 1 warning in 0.08s ====================\n";
    let ctx = TransformContext {
        tool: "pytest",
        args: &s(&["-v"]),
    };
    let res = PytestTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(!out.contains("platform linux"));
    assert!(!out.contains("test_one PASSED"));
    assert!(!out.contains("docs.pytest.org"));
    assert!(out.contains("2 passed, 1 skipped, 1 warning in 0.08s"));
    assert!(out.contains("DeprecationWarning: old api"));
}

#[test]
fn pytest_failing_run_keeps_all_errors_diffs_and_captured_stdout() {
    use tokrim::transformer::pytest::PytestTransformer;

    let raw = "\
============================= test session starts ==============================\n\
platform linux -- Python 3.15.2, pytest-9.2.0, pluggy-1.7.0\n\
rootdir: /tmp/app\n\
collected 3 items\n\
\n\
tests/test_fail.py::test_ok PASSED                                       [ 33%]\n\
tests/test_fail.py::test_add FAILED                                      [ 66%]\n\
tests/test_fail.py::test_err ERROR                                       [100%]\n\
\n\
==================================== ERRORS ====================================\n\
______________________ ERROR at setup of test_err ______________________________\n\
    raise RuntimeError(\"db connection refused\")\n\
E   RuntimeError: db connection refused\n\
=================================== FAILURES ===================================\n\
___________________________________ test_add ___________________________________\n\
    print(\"debug before assert\")\n\
>   assert 2 + 2 == 5\n\
E   AssertionError: assert 4 == 5\n\
----------------------------- Captured stdout call -----------------------------\n\
debug before assert\n\
=========================== short test summary info ============================\n\
FAILED tests/test_fail.py::test_add - AssertionError: assert 4 == 5\n\
ERROR tests/test_fail.py::test_err - RuntimeError: db connection refused\n\
==================== 1 failed, 1 passed, 1 error in 0.07s ======================\n";
    let ctx = TransformContext {
        tool: "pytest",
        args: &s(&["-v"]),
    };
    let res = PytestTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(!out.contains("platform linux"));
    assert!(!out.contains("test_ok PASSED"));
    assert!(out.contains("=== ERRORS ==="));
    assert!(out.contains("db connection refused"));
    assert!(out.contains("=== FAILURES ==="));
    assert!(out.contains("debug before assert"));
    assert!(out.contains("AssertionError: assert 4 == 5"));
    assert!(out.contains("[test_add]"));
    assert!(out.contains("1 failed, 1 passed, 1 error in 0.07s"));
}

#[test]
fn cargo_transformer_strips_progress_and_dedups_warnings_keeping_errors() {
    use tokrim::transformer::cargo::CargoTransformer;

    let raw = "\
   Compiling libc v0.2.155\n\
   Compiling memchr v2.7.4\n\
   Checking tokrim v1.0.1 (/home/dev/projects/dens)\n\
warning: unused variable: `x`\n\
  --> src/lib.rs:10:9\n\
   |\n\
10 |     let x = 1;\n\
   |         ^ help: if this is intentional, prefix it with an underscore: `_x`\n\
\n\
warning: unused variable: `x`\n\
  --> src/lib.rs:10:9\n\
   |\n\
10 |     let x = 1;\n\
   |         ^ help: if this is intentional, prefix it with an underscore: `_x`\n\
\n\
error[E0308]: mismatched types\n\
  --> src/lib.rs:20:5\n\
   |\n\
20 |     \"hello\"\n\
   |     ^^^^^^^ expected `usize`, found `&str`\n\
\n\
warning: `tokrim` (lib) generated 2 warnings\n\
error: could not compile `tokrim` (lib) due to 1 previous error; 2 warnings emitted\n";

    let ctx = TransformContext {
        tool: "cargo",
        args: &s(&["check"]),
    };
    let res = CargoTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(!out.contains("Compiling libc"));
    assert!(!out.contains("Checking tokrim"));
    assert!(out.contains("warning: unused variable: `x` (x2)"));
    assert!(out.contains("error[E0308]: mismatched types"));
    assert!(out.contains("expected `usize`, found `&str`"));
    assert!(out.contains("could not compile `tokrim`"));
}

#[test]
fn cargo_transformer_collapses_passing_tests_and_preserves_failures() {
    use tokrim::transformer::cargo::CargoTransformer;

    let raw = "\
running 0 tests\n\
\n\
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n\
\n\
running 3 tests\n\
test alpha ... ok\n\
test beta ... ignored\n\
test gamma ... FAILED\n\
\n\
failures:\n\
\n\
---- gamma stdout ----\n\
thread 'gamma' panicked at src/lib.rs:42:9:\n\
assertion `left == right` failed\n\
  left: 1\n\
 right: 2\n\
\n\
failures:\n\
    gamma\n\
\n\
test result: FAILED. 1 passed; 1 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.01s\n";

    let ctx = TransformContext {
        tool: "cargo",
        args: &s(&["test"]),
    };
    let res = CargoTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(!out.contains("running 0 tests"));
    assert!(!out.contains("test alpha ... ok"));
    assert!(!out.contains("test beta ... ignored"));
    assert!(out.contains("test gamma ... FAILED"));
    assert!(out.contains("assertion `left == right` failed"));
    assert!(out.contains("test result: FAILED. 1 passed; 1 failed; 1 ignored"));
}

#[test]
fn cargo_transformer_summarizes_fmt_check_diffs_per_file() {
    use tokrim::transformer::cargo::CargoTransformer;

    let raw = "\
Diff in /repo/src/a.rs:10:\n\
-fn a(x: i32) {}\n\
+fn a(\n\
+    x: i32,\n\
+) {}\n\
Diff in /repo/src/a.rs:25:\n\
-let y = 1;\n\
+let y = 2;\n\
Diff in /repo/src/b.rs:7:\n\
-let z = 3;\n\
+let z = 4;\n";

    let ctx = TransformContext {
        tool: "cargo",
        args: &s(&["fmt", "--all", "--", "--check"]),
    };
    let res = CargoTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(out.contains("cargo fmt --check: 2 file(s), 3 diff hunk(s)"));
    assert!(out.contains("/repo/src/a.rs (2 hunks, lines 10, 25)"));
    assert!(out.contains("/repo/src/b.rs (1 hunk, lines 7)"));
}

#[test]
fn jstest_transformer_compacts_bun_and_node_test_output_keeping_failures() {
    use tokrim::transformer::jstest::JsTestTransformer;

    let bun_raw = "\
bun test v1.3.14 (0d9b296a)\n\
\n\
test/fail.test.js:\n\
(pass) bun passes one [0.11ms]\n\
debug before assert\n\
6 |   expect(2 + 2).toBe(5);\n\
                    ^\n\
error: expect(received).toBe(expected)\n\
Expected: 5\n\
Received: 4\n\
      at <anonymous> (/tmp/fail.test.js:6:17)\n\
✗ bun adds numbers [2.08ms]\n\
\n\
 1 pass\n\
 1 fail\n\
 1 expect() calls\n\
Ran 2 tests across 1 file. [20.00ms]\n";

    let bun_res = JsTestTransformer.transform(
        bun_raw.as_bytes(),
        &TransformContext {
            tool: "bun",
            args: &s(&["test"]),
        },
    );
    let bun_out = String::from_utf8(bun_res.output).unwrap();
    assert!(bun_res.compacted);
    assert!(!bun_out.contains("bun test v1.3.14"));
    assert!(!bun_out.contains("(pass) bun passes one"));
    assert!(!bun_out.contains("expect() calls"));
    assert!(bun_out.contains("debug before assert"));
    assert!(bun_out.contains("Expected: 5"));
    assert!(bun_out.contains("✗ bun adds numbers"));
    assert!(bun_out.contains("Ran 2 tests across 1 file."));

    let node_raw = "\
debug before assert\n\
✔ passes one (1.45ms)\n\
✖ adds numbers (2.47ms)\n\
ℹ tests 2\n\
ℹ suites 0\n\
ℹ pass 1\n\
ℹ fail 1\n\
ℹ cancelled 0\n\
ℹ skipped 0\n\
ℹ todo 0\n\
ℹ duration_ms 105.28\n\
\n\
✖ failing tests:\n\
\n\
test at file:///tmp/fail.test.mjs:5:1\n\
✖ adds numbers (2.47ms)\n\
  AssertionError [ERR_ASSERTION]: 4 !== 5\n\
      at TestContext.<anonymous> (file:///tmp/fail.test.mjs:7:10)\n\
      at Test.run (node:internal/test_runner/test:1325:25)\n\
      at Test.runInAsyncScope (node:async_hooks:227:14)\n";

    let node_res = JsTestTransformer.transform(
        node_raw.as_bytes(),
        &TransformContext {
            tool: "node",
            args: &s(&["--test"]),
        },
    );
    let node_out = String::from_utf8(node_res.output).unwrap();
    assert!(node_res.compacted);
    assert!(!node_out.contains("✔ passes one"));
    assert!(!node_out.contains("node:internal/test_runner"));
    assert!(!node_out.contains("node:async_hooks"));
    assert!(node_out.contains("tests 2: 1 pass, 1 fail (105ms)"));
    assert!(node_out.contains("debug before assert"));
    assert!(node_out.contains("AssertionError [ERR_ASSERTION]: 4 !== 5"));
    assert!(node_out.contains("file:///tmp/fail.test.mjs:7:10"));
}

#[test]
fn jsdiag_transformer_compacts_tsc_eslint_biome_and_prettier() {
    use tokrim::transformer::jsdiag::JsDiagTransformer;

    let tsc_raw = "src/a.ts(10,5): error TS2322: Type 'string' is not assignable to type 'number'.\n  Types of property 'id' are incompatible.\n    Type 'string' is not assignable to type 'number'.\nsrc/a.ts(14,5): error TS2322: Type 'string' is not assignable to type 'number'.\n  Types of property 'id' are incompatible.\n    Type 'string' is not assignable to type 'number'.\nsrc/b.ts(22,3): error TS2345: Argument of type 'null' is not assignable to parameter.\n\nFound 3 errors in 2 files.\n";
    let tsc_res = JsDiagTransformer.transform(
        tsc_raw.as_bytes(),
        &TransformContext {
            tool: "tsc",
            args: &s(&["--noEmit"]),
        },
    );
    let tsc_out = String::from_utf8(tsc_res.output).unwrap();
    assert!(tsc_res.compacted);
    assert!(tsc_out.contains("src/a.ts error TS2322 (x2, lines 10, 14):"));
    assert!(tsc_out.contains("Types of property 'id' are incompatible."));
    assert!(tsc_out.contains("src/b.ts:22 error TS2345"));
    assert!(tsc_out.contains("tsc: 3 error(s) [TS2322 x2, TS2345]"));

    let prettier_raw = "Checking formatting...\nsrc/a.ts[warn] src/a.ts\nsrc/b.ts[warn] src/b.ts\n[warn] Code style issues found in 2 files. Run Prettier with --write to fix.\n";
    let pr_res = JsDiagTransformer.transform(
        prettier_raw.as_bytes(),
        &TransformContext {
            tool: "prettier",
            args: &s(&["--check", "."]),
        },
    );
    let pr_out = String::from_utf8(pr_res.output).unwrap();
    assert!(pr_res.compacted);
    assert!(pr_out.contains("prettier --check: 2 file(s) need formatting"));
    assert!(pr_out.contains("src/a.ts"));
    assert!(pr_out.contains("src/b.ts"));
    assert!(!pr_out.contains("Checking formatting..."));

    let eslint_raw = "/repo/src/a.ts\n  10:5  error  'x' is unused  no-unused-vars\n  12:5  error  'y' is unused  no-unused-vars\n\n✖ 2 problems (2 errors, 0 warnings)\n";
    let es_res = JsDiagTransformer.transform(
        eslint_raw.as_bytes(),
        &TransformContext {
            tool: "eslint",
            args: &s(&["src/"]),
        },
    );
    let es_out = String::from_utf8(es_res.output).unwrap();
    assert!(es_res.compacted);
    assert!(es_out.contains("no-unused-vars (x2, lines 10, 12):"));
    assert!(es_out.contains("✖ 2 problems"));

    let biome_raw = "src/a.js:1:1 lint/style/useConst  FIXABLE  ━━━\n  ! This let declares a variable that is only assigned once.\n  > 1 │ let a = 1\n  i Safe fix: Use const instead.\nsrc/a.js:3:1 lint/style/useConst  FIXABLE  ━━━\n  ! This let declares a variable that is only assigned once.\nChecked 1 file in 2ms.\n";
    let bm_res = JsDiagTransformer.transform(
        biome_raw.as_bytes(),
        &TransformContext {
            tool: "biome",
            args: &s(&["check", "src/"]),
        },
    );
    let bm_out = String::from_utf8(bm_res.output).unwrap();
    assert!(bm_res.compacted);
    assert!(bm_out.contains("src/a.js lint/style/useConst (x2, lines 1, 3) [fixable]"));
    assert!(bm_out.contains("Safe fix: Use const instead."));
    assert!(!bm_out.contains("│"));
}

#[test]
fn jspkg_transformer_delegates_tests_strips_funding_and_collapses_bundlers() {
    use tokrim::transformer::jspkg::JsPkgTransformer;

    // 1. npm test delegates to JsTestTransformer (node --test)
    let npm_test_raw = "> app@1.0.0 test\n> node --test\n\n✔ case 1 (1.1ms)\n✔ case 2 (0.2ms)\nℹ tests 2\nℹ suites 0\nℹ pass 2\nℹ fail 0\nℹ cancelled 0\nℹ skipped 0\nℹ todo 0\nℹ duration_ms 40.5\n";
    let nt_res = JsPkgTransformer.transform(
        npm_test_raw.as_bytes(),
        &TransformContext {
            tool: "npm",
            args: &s(&["test"]),
        },
    );
    let nt_out = String::from_utf8(nt_res.output).unwrap();
    assert!(nt_res.compacted);
    assert!(!nt_out.contains("✔ case 1"));
    assert!(nt_out.contains("tests 2: 2 pass (40ms)") || nt_out.contains("tests 2: 2 pass (41ms)"));

    // 2. npm install drops funding notices and keeps ERESOLVE conflicts
    let install_raw = "up to date in 228ms\n\n25 packages are looking for funding\n  run `npm fund` for details\nnpm error code ERESOLVE\nnpm error ERESOLVE unable to resolve dependency tree\n";
    let in_res = JsPkgTransformer.transform(
        install_raw.as_bytes(),
        &TransformContext {
            tool: "npm",
            args: &s(&["install"]),
        },
    );
    let in_out = String::from_utf8(in_res.output).unwrap();
    assert!(in_res.compacted);
    assert!(!in_out.contains("looking for funding"));
    assert!(!in_out.contains("npm fund"));
    assert!(in_out.contains("ERESOLVE unable to resolve dependency tree"));

    // 3. vite build collapses >4 hashed chunk rows while keeping index.html, largest, warning, and time
    let vite_raw = "vite v8.4.4 building client environment for production...\n✓ 14 modules transformed.\nrendering chunks (1)...\ncomputing gzip size...\ndist/index.html                  0.13 kB │ gzip: 0.13 kB\ndist/assets/chunk_1-a.js         0.04 kB │ gzip: 0.06 kB\ndist/assets/chunk_2-b.js         0.04 kB │ gzip: 0.06 kB\ndist/assets/chunk_3-c.js         0.04 kB │ gzip: 0.06 kB\ndist/assets/chunk_4-d.js         0.04 kB │ gzip: 0.06 kB\ndist/assets/index-big.js         3.10 kB │ gzip: 1.41 kB\n\n[INEFFECTIVE_DYNAMIC_IMPORT] dynamic import warning\n\n✓ built in 60ms\n";
    let vb_res = JsPkgTransformer.transform(
        vite_raw.as_bytes(),
        &TransformContext {
            tool: "vite",
            args: &s(&["build"]),
        },
    );
    let vb_out = String::from_utf8(vb_res.output).unwrap();
    assert!(vb_res.compacted);
    assert!(!vb_out.contains("rendering chunks"));
    assert!(!vb_out.contains("chunk_1-a.js"));
    assert!(vb_out.contains("dist/index.html"));
    assert!(vb_out.contains("index-big.js"));
    assert!(vb_out.contains("INEFFECTIVE_DYNAMIC_IMPORT"));
    assert!(vb_out.contains("✓ built in 60ms"));

    // 4. esbuild preserves full error blocks verbatim
    let es_err = "✘ [ERROR] Could not resolve \"./missing\"\n\n    src/broken.ts:1:24:\n      1 │ import { x } from \"./missing\";\n\n1 error\n";
    let es_res = JsPkgTransformer.transform(
        es_err.as_bytes(),
        &TransformContext {
            tool: "esbuild",
            args: &s(&["src/broken.ts", "--bundle"]),
        },
    );
    let es_out = String::from_utf8(es_res.output).unwrap();
    assert!(es_out.contains("Could not resolve \"./missing\""));
    assert!(es_out.contains("src/broken.ts:1:24:"));
}
