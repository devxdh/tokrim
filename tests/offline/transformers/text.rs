use crate::common::{fixture, s};
use tokrim::transformer::logs::LogsTransformer;
use tokrim::transformer::markdown::MarkdownTransformer;
use tokrim::transformer::{TransformContext, Transformer};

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
fn markdown_malformed_summary_and_unicode_header_do_not_panic() {
    // F1: a `<summary` line whose only `>` is the closing tag's must not slice begin > end.
    let out = tokrim::transformer::markdown::compact("<summary </summary>\n");
    assert!(out.contains("<summary </summary>"), "got: {out:?}");

    // F2: a non-char-boundary at byte 10 of a created/published header value must be preserved.
    let raw = "title:\tfoo\ncreated:\tabcd-ef-€x\n--\nbody\n";
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["pr", "view"]),
    };
    let res = MarkdownTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).expect("valid utf8");
    assert!(out.contains("created:\tabcd-ef-€x"), "got: {out:?}");
}

#[test]
fn markdown_preserves_blank_runs_and_trailing_spaces_inside_code_fences() {
    // F4: global blank-line collapsing/trimming must not rewrite fenced code bodies.
    let raw = "```\nline with trailing   \n\n\nnext\n```\n";
    let out = tokrim::transformer::markdown::compact(raw);
    assert_eq!(out, raw);

    let only_blanks = "```\n\n\n```\n";
    assert_eq!(
        tokrim::transformer::markdown::compact(only_blanks),
        only_blanks
    );
}

#[test]
fn html_pre_multibyte_and_base64_code_fence_regressions() {
    use tokrim::transformer::base64::elide_markdown_outside_code_fences;
    use tokrim::transformer::html::HtmlTransformer;

    let ctx = TransformContext {
        tool: "pipe",
        args: &[],
    };

    // F3: multibyte text right after `<pre>` must not be sliced at byte 5.
    for (html, expected) in [("<pre>ࠀࠀ</pre>", "ࠀࠀ"), ("<pre>¡𐀅</pre>", "¡𐀅")] {
        let res = HtmlTransformer.transform(html.as_bytes(), &ctx);
        let out = String::from_utf8(res.output).expect("valid utf8");
        assert!(out.contains(expected), "missing {expected:?} in {out:?}");
    }

    // F5: a 4-backtick fence is not closed by a shorter 3-backtick line.
    let payload = "Ab1".repeat(400);
    let fenced = format!("````text\n```\n{payload}\n```\n````\n");
    let out = elide_markdown_outside_code_fences(&fenced);
    assert_eq!(out.as_ref(), fenced.as_str());
    assert!(
        !out.contains("[base64:"),
        "code fence payload was elided: {out}"
    );

    // F5 HTML product path: `<pre>` containing literal triple backticks must use a longer fence
    // so base64 elision does not run over the code block payload.
    let html =
        format!("<html><body><p>example doc</p><pre>```\n{payload}\n```</pre></body></html>");
    let res = HtmlTransformer.transform(html.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).expect("valid utf8");
    assert!(out.contains(&payload), "pre payload was modified: {out}");
    assert!(!out.contains("[base64:"), "pre payload was elided: {out}");
}

#[test]
fn markdown_normalizes_embedded_html_without_touching_generics_or_code_fences() {
    let raw = concat!(
        "<blockquote>\n",
        "<h2>Release 2.0</h2>\n",
        "<ul>\n",
        "<li>Fixed <code>Vec&lt;String&gt;</code> parsing (<a href=\"https://redirect.github.com/org/repo/issues/99\">#99</a>) (<a href=\"https://github.com/org/repo/commit/1234567890abcdef\"><code>1234567</code></a>)</li>\n",
        "<li>See <a href=\"https://docs.rs/memchr\">memchr docs</a> for Vec<String> and Option<T>.</li>\n",
        "</ul>\n",
        "</blockquote>\n",
        "```html\n",
        "<p><strong>untouched inside fence</strong></p>\n",
        "```\n",
    );
    let out = tokrim::transformer::markdown::compact(raw);
    assert!(out.contains("## Release 2.0"), "got:\n{out}");
    assert!(
        out.contains("- Fixed `Vec&lt;String&gt;` parsing (#99) (`1234567`)"),
        "got:\n{out}"
    );
    assert!(
        out.contains("[memchr docs](https://docs.rs/memchr) for Vec<String> and Option<T>."),
        "got:\n{out}"
    );
    assert!(!out.contains("<blockquote>"), "got:\n{out}");
    assert!(!out.contains("redirect.github.com"), "got:\n{out}");
    assert!(
        out.contains("<p><strong>untouched inside fence</strong></p>"),
        "fence body mutated:\n{out}"
    );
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
    assert!(out.contains("42\tfeat: add tkr init\tOPEN"));
    assert!(out.contains("43\tfix: bug\tMERGED"));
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
    assert!(out.contains("gitlab-org/cli!4785\tchore(deps): update\t(main) <- (renovate/jwt)\n"));
    assert!(out.contains("v1.140.0\t1d ago\n"));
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
fn deep_compaction_regressions_glab_k8s_html_and_make() {
    use tokrim::transformer::build::BuildTransformer;
    use tokrim::transformer::html::HtmlTransformer;
    use tokrim::transformer::json::JsonTransformer;
    use tokrim::transformer::list::ListTransformer;
    use tokrim::transformer::markdown::MarkdownTransformer;

    // 1. CommonMark inline triple-backtick code does not lock the rest of the doc in fence mode.
    let md_raw = "```inline```\n\n\n\n### Heading\n\n_No response_\n";
    let md_out = String::from_utf8(
        MarkdownTransformer
            .transform(
                md_raw.as_bytes(),
                &TransformContext {
                    tool: "gh",
                    args: &s(&["issue", "view"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(!md_out.contains("_No response_"), "got: {md_out:?}");

    // 2. `glab mr list` factors shared `group/project!` prefix and drops paging banner.
    let glab_raw = "\
Showing 3 open merge requests on gitlab-org/cli (Page 1)\n\
!1\tgitlab-org/cli!1\tfix one\t(main) <- (a)\n\
!2\tgitlab-org/cli!2\tfix two\t(main) <- (b)\n\
!3\tgitlab-org/cli!3\tfix three\t(main) <- (c)\n";
    let glab_out = String::from_utf8(
        ListTransformer
            .transform(
                glab_raw.as_bytes(),
                &TransformContext {
                    tool: "glab",
                    args: &s(&["mr", "list"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(glab_out.contains("(gitlab-org/cli!)\n"), "got:\n{glab_out}");
    assert!(!glab_out.contains("Showing 3 open"), "got:\n{glab_out}");
    assert!(glab_out.len() < glab_raw.len(), "should shrink");

    // 3. `kubectl events` normalizes Normal events while keeping Warning verbatim.
    let ev_raw = "\
LAST SEEN   TYPE      REASON   OBJECT        MESSAGE\n\
1m          Normal    Pulled   pod/api-aaa   Successfully pulled image in 120ms\n\
2m          Normal    Pulled   pod/api-bbb   Successfully pulled image in 450ms\n\
3m          Warning   Failed   pod/api-ccc   Error: ImagePullBackOff on api-ccc\n";
    let ev_out = String::from_utf8(
        ListTransformer
            .transform(
                ev_raw.as_bytes(),
                &TransformContext {
                    tool: "kubectl",
                    args: &s(&["events"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(ev_out.contains("(x2)"), "got:\n{ev_out}");
    assert!(
        ev_out.contains("Warning | Failed | pod/api-ccc | Error: ImagePullBackOff on api-ccc"),
        "got:\n{ev_out}"
    );

    // 4. `gh --json` folds passing `statusCheckRollup` items while keeping failing ones.
    let gh_json = r#"{"statusCheckRollup":[
        {"name":"build","conclusion":"SUCCESS"},
        {"name":"lint","conclusion":"SUCCESS"},
        {"name":"docs","conclusion":"SKIPPED"},
        {"name":"e2e","conclusion":"FAILURE","detailsUrl":"https://ci/1"}
    ],"author":{"login":"alice","id":"MDQ6","is_bot":false}}"#;
    let gh_out = String::from_utf8(
        JsonTransformer {
            profile: tokrim::router::JsonProfile::GitHub,
        }
        .transform(
            gh_json.as_bytes(),
            &TransformContext {
                tool: "gh",
                args: &s(&["pr", "view", "--json"]),
            },
        )
        .output,
    )
    .unwrap();
    assert!(gh_out.contains("2 passed, 1 skipped"), "got: {gh_out}");
    assert!(gh_out.contains("FAILURE"), "got: {gh_out}");
    assert!(!gh_out.contains("MDQ6"), "got: {gh_out}");

    // 5. HTML `<dt>`/`<dd>` definition lists keep clean `: ` spacing.
    let html = "<dl><dt><code>derive</code></dt><dd>Derive macro</dd></dl>";
    let html_out = String::from_utf8(
        HtmlTransformer
            .transform(
                html.as_bytes(),
                &TransformContext {
                    tool: "curl",
                    args: &[],
                },
            )
            .output,
    )
    .unwrap();
    assert!(
        html_out.contains("`derive`\nDerive macro"),
        "got: {html_out:?}"
    );

    // 6. `make` collapses nested passing subtests when no failure markers appear.
    let make_raw = "test a ... ok\ntest b ... ok\ntest c ... ok\n";
    let make_out = String::from_utf8(
        BuildTransformer
            .transform(
                make_raw.as_bytes(),
                &TransformContext {
                    tool: "make",
                    args: &s(&["check"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(
        make_out.contains("(3 passing tests hidden)"),
        "got: {make_out:?}"
    );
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
    assert!(out.contains("* main"));
    assert!(out.contains("unstaged:"));
    assert!(out.contains("M src/main.rs"));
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
        "1ecda9e 2026-12-18 Dev Dhanadiya: feat: expand read-only subcommands"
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
        "1ecda9e 2026-12-aø Dev: fix: utf8 date handling"
    );
}

#[test]
fn list_compacts_docker_images_and_git_branches_losslessly() {
    use tokrim::transformer::list::ListTransformer;

    let docker_raw = "\
IMAGE                                                                                  ID             DISK USAGE   CONTENT SIZE   EXTRA\n\
alpine:latest                                                                          f59abe656b69         14MB         3.94MB        \n\
kindest/node@sha256:3489c7674813ba5d8b1a9977baea8a6e553784dab7b84759d1014dbd78f7ebd5   3489c7674813       1.31GB          383MB        \n";
    let d_res = ListTransformer.transform(
        docker_raw.as_bytes(),
        &TransformContext {
            tool: "docker",
            args: &s(&["images"]),
        },
    );
    let d_out = String::from_utf8(d_res.output).unwrap();
    assert!(d_res.compacted);
    assert!(d_out.len() * 2 < docker_raw.len());
    assert!(
        d_out.contains("alpine:latest f59abe656b69 14MB"),
        "got: {d_out}"
    );
    assert!(
        d_out.contains("kindest/node 3489c7674813 1.31GB"),
        "got: {d_out}"
    );
    assert!(
        !d_out.contains("@sha256:"),
        "duplicate digest should be deduped: {d_out}"
    );
    assert!(!d_out.contains("CONTENT SIZE"), "got: {d_out}");
    assert!(!d_out.contains("EXTRA"));

    let git_raw = "\
* main\n\
  feat/x\n\
  remotes/origin/HEAD -> origin/main\n\
  remotes/origin/main\n\
  remotes/origin/feat/x\n\
  remotes/origin/only-remote\n";
    let g_res = ListTransformer.transform(
        git_raw.as_bytes(),
        &TransformContext {
            tool: "git",
            args: &s(&["branch", "-a"]),
        },
    );
    let g_out = String::from_utf8(g_res.output).unwrap();
    assert!(g_res.compacted);
    assert!(g_out.contains("* main"));
    assert!(g_out.contains("feat/x"));
    assert!(g_out.contains("remotes/origin: only-remote"));
    assert!(g_out.contains("(remotes: 2 synced)"));
}

#[test]
fn search_transformer_groups_files_and_truncates_minified_utf8_lines() {
    use tokrim::transformer::search::SearchTransformer;

    let raw = "\
src/router.rs:12:    use crate::router::{self, TargetTool};\n\
src/router.rs:15-    // context line\n\
src/router.rs:28:    pub enum TargetTool {\n\
src/hook.rs:235:        \"gh\" => TargetTool::Gh,\n\
C:\\repo\\main.rs:9:    TargetTool::Unknown\n\
src/filler_a.rs:1:    // padding so total exceeds SMALL_SEARCH_PASSTHROUGH_BYTES (512B)\n\
src/filler_a.rs:2:    // padding line 2 for realistic multi-file search output size\n\
src/filler_b.rs:1:    // padding line 3 for realistic multi-file search output size\n\
src/filler_b.rs:2:    // padding line 4 for realistic multi-file search output size\n\
src/filler_c.rs:1:    // padding line 5 for realistic multi-file search output size\n\
src/filler_c.rs:2:    // padding line 6 for realistic multi-file search output size\n";
    let res = SearchTransformer.transform(
        raw.as_bytes(),
        &TransformContext {
            tool: "rg",
            args: &s(&["-n", "TargetTool", "src/"]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(out.contains("11 matches in 6 files:"));
    assert!(out.contains("src/router.rs (3):"));
    assert!(out.contains("12:use crate::router::{self, TargetTool};"));
    assert!(out.contains("15-// context line"));
    // Single-match files must be inlined (no extra header line).
    assert!(out.contains("src/hook.rs:235:\"gh\" => TargetTool::Gh,"));
    assert!(!out.contains("src/hook.rs:\n"));
    assert!(out.contains("C:\\repo\\main.rs:9:TargetTool::Unknown"));

    // Tiny clean search output (< 512 B, no giant lines) passes through untouched.
    let tiny = "src/hook.rs:235:    \"gh\" => TargetTool::Gh,\n";
    let tiny_res = SearchTransformer.transform(
        tiny.as_bytes(),
        &TransformContext {
            tool: "rg",
            args: &s(&["-n", "TargetTool", "src/hook.rs"]),
        },
    );
    assert!(!tiny_res.compacted);
    assert_eq!(String::from_utf8(tiny_res.output).unwrap(), tiny);

    // Giant minified line with multi-byte UTF-8 right around the truncation boundary.
    let utf8_blob = "é".repeat(1200);
    let giant = format!("dist/app.min.js:1:{utf8_blob}\n");
    let g_res = SearchTransformer.transform(
        giant.as_bytes(),
        &TransformContext {
            tool: "rg",
            args: &s(&["-n", "é", "dist/"]),
        },
    );
    let g_out = String::from_utf8(g_res.output).unwrap();
    assert!(g_res.compacted);
    assert!(g_out.contains("dist/app.min.js:1:"));
    assert!(g_out.contains("... [+1000 chars]"));
    assert!(g_out.len() < 500);

    // Flood cap: > 80 total matches caps noisy files at 25 shown per file.
    let mut flood = String::new();
    for i in 1..=100 {
        flood.push_str(&format!("src/big.rs:{i}:let x_{i} = TargetTool::Gh;\n"));
    }
    let f_res = SearchTransformer.transform(
        flood.as_bytes(),
        &TransformContext {
            tool: "rg",
            args: &s(&["-n", "TargetTool", "src/"]),
        },
    );
    let f_out = String::from_utf8(f_res.output).unwrap();
    assert!(f_res.compacted);
    assert!(f_out.contains("100 matches in 1 file:"));
    assert!(f_out.contains("... (+75 more)"));
    assert!(f_out.contains("... (75 matches hidden; narrow query or grep .raw)"));

    // Single-file `rg -n` / `grep -n` output (no filename prefix) must NOT treat line numbers as files.
    let single = "17:use tokrim::router;\n42:fn main() {}\n";
    let s_res = SearchTransformer.transform(
        single.as_bytes(),
        &TransformContext {
            tool: "grep",
            args: &s(&["-n", "tokrim", "src/main.rs"]),
        },
    );
    let s_out = String::from_utf8(s_res.output).unwrap();
    assert!(!s_out.contains("17 (1):"));
    assert!(s_out.contains("17:use tokrim::router;"));
}

#[test]
fn search_and_fs_never_inflate_and_group_tree_leaves() {
    use tokrim::transformer::fs::FsTransformer;
    use tokrim::transformer::search::SearchTransformer;

    // `rg` with many single-match files must never grow line count or bytes vs raw.
    let mut single_file_matches = String::new();
    for i in 0..30 {
        single_file_matches.push_str(&format!("src/mod_{i:02}.rs:10:pub fn run_{i}() {{}}\n"));
    }
    let res = SearchTransformer.transform(
        single_file_matches.as_bytes(),
        &TransformContext {
            tool: "rg",
            args: &s(&["-n", "pub fn run_", "src/"]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(
        out.len() <= single_file_matches.len(),
        "output grew: {} > {}",
        out.len(),
        single_file_matches.len()
    );
    assert!(
        out.lines().count() <= single_file_matches.lines().count() + 1,
        "line count grew unexpectedly: {} vs {}",
        out.lines().count(),
        single_file_matches.lines().count()
    );

    // `tree` with `\u{a0}` non-breaking space indentation groups sibling leaves cleanly.
    let tree_nbsp = "\
src\n\
├── init\n\
│\u{a0}\u{a0} ├── doctor.rs\n\
│\u{a0}\u{a0} ├── hooks.rs\n\
│\u{a0}\u{a0} └── rules.rs\n\
├── lib.rs\n\
└── main.rs\n\
\n\
1 directory, 5 files\n";
    let t_res = FsTransformer.transform(
        tree_nbsp.as_bytes(),
        &TransformContext {
            tool: "tree",
            args: &s(&["-L", "2", "src"]),
        },
    );
    let t_out = String::from_utf8(t_res.output).unwrap();
    assert!(t_res.compacted);
    assert!(!t_out.contains('\u{a0}'), "nbsp should be removed: {t_out}");
    assert!(
        t_out.contains("  doctor.rs hooks.rs rules.rs"),
        "got: {t_out}"
    );
    assert!(t_out.contains("lib.rs main.rs"), "got: {t_out}");
    assert!(t_out.contains("1 directory, 5 files"));

    // `ls -la` preserves non-default modes (exec, setuid, symlink) and `-lh` human sizes.
    let ls_modes = "\
-rwxr-xr-x 1 dev dev  2048 Dec 21 20:30 run.sh\n\
-rwsr-xr-x 1 dev dev  4096 Dec 21 20:30 suid\n\
-rw-r--r-- 1 dev dev  4.2K Dec 21 20:30 notes.md\n\
drwxr-x--- 2 dev dev  4096 Dec 21 20:30 secret\n";
    let lm_res = FsTransformer.transform(
        ls_modes.as_bytes(),
        &TransformContext {
            tool: "ls",
            args: &s(&["-la"]),
        },
    );
    let lm_out = String::from_utf8(lm_res.output).unwrap();
    assert!(lm_out.contains("755 2K run.sh"), "got: {lm_out}");
    assert!(lm_out.contains("4755 4K suid"), "got: {lm_out}");
    assert!(lm_out.contains("4.2K notes.md"), "got: {lm_out}");
    assert!(lm_out.contains("750 secret/"), "got: {lm_out}");
}

#[test]
fn fs_transformer_compacts_find_ls_and_tree() {
    use tokrim::transformer::fs::FsTransformer;

    // 1. `find` hides noise dirs by default and groups by parent dir.
    let find_raw = "\
.\n\
./src/main.rs\n\
./src/router.rs\n\
./node_modules/pkg/index.js\n\
./node_modules/pkg/util.js\n\
./target/debug/tkr\n";
    let f_res = FsTransformer.transform(
        find_raw.as_bytes(),
        &TransformContext {
            tool: "find",
            args: &s(&[".", "-type", "f"]),
        },
    );
    let f_out = String::from_utf8(f_res.output).unwrap();
    assert!(f_res.compacted);
    assert!(f_out.contains("2 entries | hidden: node_modules(2), target(1):"));
    assert!(f_out.contains("src/ main.rs router.rs"));
    assert!(!f_out.contains("pkg/index.js"));

    // Explicit noise root must NOT be hidden (multiple entries so grouping actually shrinks).
    let f_explicit = FsTransformer.transform(
        "node_modules/pkg/index.js\nnode_modules/pkg/util.js\nnode_modules/pkg/helper.js\n"
            .as_bytes(),
        &TransformContext {
            tool: "find",
            args: &s(&["node_modules", "-name", "*.js"]),
        },
    );
    let fe_out = String::from_utf8(f_explicit.output).unwrap();
    assert!(fe_out.contains("node_modules/pkg/ index.js util.js helper.js"));

    // 2. `ls -la` drops owner/group/links/timestamps, preserves permissions, sizes, symlinks, and dirs.
    let ls_raw = "\
total 48\n\
drwxr-xr-x 2 dev dev  4096 Dec 21 20:30 .\n\
drwxr-xr-x 2 dev dev  4096 Dec 21 20:30 ..\n\
drwxr-xr-x 2 dev dev  4096 Dec 21 20:30 src\n\
drwxr-xr-x 2 dev dev  4096 Dec 21 20:30 .git\n\
-rw-r--r-- 1 dev dev 15300 Dec 21 20:30 README.md\n\
lrwxrwxrwx 1 dev dev     9 Dec 21 20:30 link -> README.md\n";
    let l_res = FsTransformer.transform(
        ls_raw.as_bytes(),
        &TransformContext {
            tool: "ls",
            args: &s(&["-la"]),
        },
    );
    let l_out = String::from_utf8(l_res.output).unwrap();
    assert!(l_res.compacted);
    assert!(!l_out.contains("total 48"));
    assert!(!l_out.contains("Dec 21"));
    assert!(!l_out.contains(" ./\n"));
    assert!(!l_out.contains(" ../\n"));
    assert!(l_out.contains("src/"));
    assert!(l_out.contains(".git/"));
    assert!(l_out.contains("15K README.md"));
    assert!(l_out.contains("777 9 link -> README.md"));

    // 3. `tree` prunes noise subtrees with an explicit marker and footer count.
    let tree_raw = "\
.\n\
├── src\n\
│   └── main.rs\n\
├── node_modules\n\
│   ├── lodash\n\
│   │   └── index.js\n\
│   └── react\n\
└── Cargo.toml\n\
\n\
4 directories, 3 files\n";
    let t_res = FsTransformer.transform(
        tree_raw.as_bytes(),
        &TransformContext {
            tool: "tree",
            args: &s(&["-L", "3"]),
        },
    );
    let t_out = String::from_utf8(t_res.output).unwrap();
    assert!(t_res.compacted);
    assert!(t_out.contains("src\n  main.rs"), "got: {t_out}");
    assert!(t_out.contains("node_modules/ (pruned)"), "got: {t_out}");
    assert!(!t_out.contains("lodash"));
    assert!(t_out.contains("Cargo.toml"));
    assert!(t_out.contains("... (3 lines pruned; inspect .raw)"));

    // Explicit noise root after `-L 2` must NOT be pruned.
    let te_res = FsTransformer.transform(
        ".\n├── node_modules\n│   └── lodash\n".as_bytes(),
        &TransformContext {
            tool: "tree",
            args: &s(&["-L", "2", "node_modules"]),
        },
    );
    let te_out = String::from_utf8(te_res.output).unwrap();
    assert!(!te_out.contains("(pruned)"));
    assert!(te_out.contains("node_modules\n  lodash"), "got: {te_out}");

    // `find` trailing slash must not inflate entry count.
    let ts_res = FsTransformer.transform(
        "./src/\n./src/main.rs\n./src/lib.rs\n./src/router.rs\n./src/hook.rs\n".as_bytes(),
        &TransformContext {
            tool: "find",
            args: &s(&["."]),
        },
    );
    let ts_out = String::from_utf8(ts_res.output).unwrap();
    assert!(ts_out.starts_with("4 entries:"), "got: {ts_out}");
}

#[test]
fn pr1_core_tools_accuracy_regressions() {
    use tokrim::transformer::fs::FsTransformer;
    use tokrim::transformer::git::GitTransformer;
    use tokrim::transformer::logs::LogsTransformer;
    use tokrim::transformer::markdown::MarkdownTransformer;
    use tokrim::transformer::search::SearchTransformer;

    // 1. markdown: `<td>` prose mentioning "badge" must NOT be deleted.
    let md_raw = "<table><tr>\n<td>Adds unread badge count</td>\n</tr></table>\n";
    let md_res = MarkdownTransformer.transform(
        md_raw.as_bytes(),
        &TransformContext {
            tool: "gh",
            args: &s(&["pr", "view"]),
        },
    );
    let md_out = String::from_utf8(md_res.output).unwrap();
    assert!(md_out.contains("Adds unread badge count"), "got: {md_out}");

    // 2. logs: keep `Run <cmd>` headers and don't split non-gh tabbed lines.
    let log_raw = "build\ttest\t2026-12-22T10:00:00Z ##[group]Run cargo test\n\
                   build\ttest\t2026-12-22T10:00:01Z test failed\n";
    let log_res = LogsTransformer.transform(
        log_raw.as_bytes(),
        &TransformContext {
            tool: "gh",
            args: &s(&["run", "view", "--log"]),
        },
    );
    let log_out = String::from_utf8(log_res.output).unwrap();
    assert!(log_out.contains("Run cargo test"), "got: {log_out}");

    let non_gh = "\t\treturn x\n";
    let non_gh_res = LogsTransformer.transform(
        non_gh.as_bytes(),
        &TransformContext {
            tool: "pipe",
            args: &[],
        },
    );
    let non_gh_out = String::from_utf8(non_gh_res.output).unwrap();
    assert!(!non_gh_out.contains("=== "), "got: {non_gh_out}");

    // 3. search: real `rg -C` context lines `path-line-text` stay grouped with their file.
    let mut rg_ctx = String::from(
        "src/app.rs-10-let a: i32 = 1;\n\
         src/app.rs:11:let b = 2;\n\
         src/app.rs-12-let c = 3;\n",
    );
    for i in 100..115 {
        rg_ctx.push_str(&format!(
            "src/other_module.rs:{i}:let value_{i} = \"padding for >512B search test\";\n"
        ));
    }
    let rg_res = SearchTransformer.transform(
        rg_ctx.as_bytes(),
        &TransformContext {
            tool: "rg",
            args: &s(&["-C", "1", "let b"]),
        },
    );
    let rg_out = String::from_utf8(rg_res.output).unwrap();
    assert!(rg_out.contains("src/app.rs (3):"), "got: {rg_out}");
    assert!(!rg_out.contains("src/app.rs-10-let a"), "got: {rg_out}");

    // 4. fs: `find` must keep leaf files named `build` and respect `-path` targeting noise dirs.
    let find_raw = "./scripts/build\n./node_modules/pkg/index.js\n./node_modules/pkg/util.js\n./node_modules/pkg/main.js\n";
    let find_res = FsTransformer.transform(
        find_raw.as_bytes(),
        &TransformContext {
            tool: "find",
            args: &s(&["."]),
        },
    );
    let find_out = String::from_utf8(find_res.output).unwrap();
    assert!(find_out.contains("build"), "got: {find_out}");
    assert!(
        find_out.contains("hidden: node_modules(3)"),
        "got: {find_out}"
    );

    let tree_h = ".\n├── [4.0K]  node_modules\n│   └── [1.0K]  pkg\n└── [1.0K]  src\n";
    let tree_res = FsTransformer.transform(
        tree_h.as_bytes(),
        &TransformContext {
            tool: "tree",
            args: &s(&["-h"]),
        },
    );
    let tree_out = String::from_utf8(tree_res.output).unwrap();
    assert!(tree_out.contains("(pruned)"), "got: {tree_out}");

    // 5. git log: body line starting with `commit ` (non-hex) must not split into a fake commit.
    let git_log = "commit 1234567890abcdef\n\
                   Author: Dev <dev@example.com>\n\
                   Date: Mon Dec 22 10:00:00 2026 +0000\n\n\
                       feat: real subject\n\n\
                       commit foo should be reverted later\n";
    let git_res = GitTransformer.transform(
        git_log.as_bytes(),
        &TransformContext {
            tool: "git",
            args: &s(&["log"]),
        },
    );
    let git_out = String::from_utf8(git_res.output).unwrap();
    assert_eq!(git_out.lines().count(), 1, "got: {git_out}");
}

#[test]
fn pr2_diff_strips_index_redundant_headers_and_binary_patches() {
    use tokrim::transformer::diff::DiffTransformer;

    let diff_raw = "diff --git a/src/lib.rs b/src/lib.rs\n\
                    index 1111111..2222222 100644\n\
                    --- a/src/lib.rs\n\
                    +++ b/src/lib.rs\n\
                    @@ -1,1 +1,1 @@\n\
                    -old\n\
                    +new\n\
                    diff --git a/assets/logo.png b/assets/logo.png\n\
                    index 3333333..4444444 100644\n\
                    GIT binary patch\n\
                    literal 1024\n\
                    zcmV+abc\n\
                    \n";
    let res = DiffTransformer.transform(
        diff_raw.as_bytes(),
        &TransformContext {
            tool: "git",
            args: &s(&["diff"]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(!out.contains("index 1111111..2222222"), "got: {out}");
    assert!(!out.contains("--- a/src/lib.rs"), "got: {out}");
    assert!(!out.contains("+++ b/src/lib.rs"), "got: {out}");
    assert!(out.contains("+new"), "got: {out}");
    assert!(out.contains("omitted binary patch"), "got: {out}");
    assert!(!out.contains("zcmV+abc"), "got: {out}");
}

#[test]
fn helium_8_optimizations_regression_suite() {
    use tokrim::transformer::cargo::CargoTransformer;
    use tokrim::transformer::describe::DescribeTransformer;
    use tokrim::transformer::diff::DiffTransformer;
    use tokrim::transformer::html::HtmlTransformer;
    use tokrim::transformer::jstest::JsTestTransformer;
    use tokrim::transformer::markdown::MarkdownTransformer;
    use tokrim::transformer::pytest::PytestTransformer;

    // 1. gh release view: strips default-false flags, empty keys, RFC3339 time, folds >4 assets.
    let gh_rel = "\
title:\t14.1.0\n\
tag:\t14.1.0\n\
draft:\tfalse\n\
prerelease:\tfalse\n\
immutable:\tfalse\n\
assignees:\t\n\
created:\t2024-01-06T19:33:27Z\n\
published:\t2024-01-06T19:41:59Z\n\
asset:\tripgrep-linux.tar.gz\n\
asset:\tripgrep-macos.tar.gz\n\
asset:\tripgrep-win.zip\n\
asset:\tripgrep-arm.tar.gz\n\
asset:\tripgrep-musl.tar.gz\n\
--\n\
Release highlights here.\n";
    let gh_res = MarkdownTransformer.transform(
        gh_rel.as_bytes(),
        &TransformContext {
            tool: "gh",
            args: &s(&["release", "view", "14.1.0"]),
        },
    );
    let gh_out = String::from_utf8(gh_res.output).unwrap();
    assert!(!gh_out.contains("draft:"), "got: {gh_out}");
    assert!(!gh_out.contains("assignees:"), "got: {gh_out}");
    assert!(gh_out.contains("created:\t2024-01-06"), "got: {gh_out}");
    assert!(gh_out.contains("assets:\t5 files"), "got: {gh_out}");
    assert!(gh_out.contains("Release highlights here."));

    // 2. docker info: collapses Plugins block, drops default-false/inactive/zero noise.
    let d_info = concat!(
        "Client: Docker Engine - Community\n",
        " Version:    29.10.1\n",
        " Context:    default\n",
        " Debug Mode: false\n",
        " Plugins:\n",
        "  buildx: Docker Buildx\n",
        "    Version:  v0.39.1\n",
        "    Path:     /usr/libexec/docker/cli-plugins/docker-buildx\n",
        "  compose: Docker Compose\n",
        "    Version:  v2.30.0\n",
        "Server:\n",
        " Containers: 2\n",
        " Paused: 0\n",
        " Stopped: 0\n",
        " Swarm: inactive\n",
        " Experimental: false\n",
        " Storage Driver: overlayfs\n",
    );
    let di_res = DescribeTransformer.transform(
        d_info.as_bytes(),
        &TransformContext {
            tool: "docker",
            args: &s(&["info"]),
        },
    );
    let di_out = String::from_utf8(di_res.output).unwrap();
    assert!(
        di_out.contains("Plugins: buildx v0.39.1, compose v2.30.0"),
        "got: {di_out}"
    );
    assert!(!di_out.contains("Debug Mode:"), "got: {di_out}");
    assert!(!di_out.contains("Swarm: inactive"), "got: {di_out}");
    assert!(
        di_out.contains("Storage Driver: overlayfs"),
        "got: {di_out}"
    );

    // 3. git show: compacts commit preamble while preserving message & diff.
    let g_show = "\
commit 97ee467c91a7c8d507531d1362121716acb3d1d2\n\
Author: github-actions[bot] <41898282+bot@users.noreply.github.com>\n\
Date:   Mon Dec 21 12:09:52 2026 +0530\n\
\n\
    chore(main): release 1.7.0 (#76)\n\
    Co-authored-by: someone <s@example.com>\n\
diff --git a/Cargo.toml b/Cargo.toml\n\
index 1111..2222 100644\n\
--- a/Cargo.toml\n\
+++ b/Cargo.toml\n\
@@ -1 +1 @@\n\
-version = \"1.6.0\"\n\
+version = \"1.7.0\"\n";
    let gs_res = DiffTransformer.transform(
        g_show.as_bytes(),
        &TransformContext {
            tool: "git",
            args: &s(&["show", "HEAD"]),
        },
    );
    let gs_out = String::from_utf8(gs_res.output).unwrap();
    assert!(
        gs_out.contains("97ee467c91 | 2026-12-21 | github-actions[bot]"),
        "got: {gs_out}"
    );
    assert!(!gs_out.contains("Co-authored-by:"), "got: {gs_out}");
    assert!(gs_out.contains("+version = \"1.7.0\""));

    // 4. cargo test/clippy: collapses multi-suite ok line and shortens clean Finished.
    let c_raw = "\
running 9 tests\n\
test a ... ok\n\
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n\
running 20 tests\n\
test b ... ok\n\
test result: ok. 20 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.02s\n\
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.04s\n";
    let c_res = CargoTransformer.transform(
        c_raw.as_bytes(),
        &TransformContext {
            tool: "cargo",
            args: &s(&["test"]),
        },
    );
    let c_out = String::from_utf8(c_res.output).unwrap();
    assert!(
        c_out.contains("ok: 29 passed, 0 failed, 2 ignored (2 suites)"),
        "got: {c_out}"
    );
    assert!(c_out.contains("ok (0.04s)"), "got: {c_out}");

    // Ensure passing tests that printed partial output without a trailing newline are collapsed.
    let leak_raw = "running 1 test\npartial prompt? test stalls_ok ... ok\n\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n";
    let leak_out = String::from_utf8(
        tokrim::transformer::cargo::CargoTransformer
            .transform(
                leak_raw.as_bytes(),
                &TransformContext {
                    tool: "cargo",
                    args: &s(&["test"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(
        !leak_out.contains("stalls_ok"),
        "leaked passing line: {leak_out}"
    );
    assert!(
        leak_out.contains("ok: 1 passed, 0 failed"),
        "got: {leak_out}"
    );

    // 5. pytest: deduplicates identical warnings across different line numbers.
    let p_raw = "\
============================= test session starts ==============================\n\
collecting ... collected 2 items\n\
test_pass.py::test_a PASSED\n\
test_pass.py::test_b PASSED\n\
=============================== warnings summary ===============================\n\
test_pass.py::test_a\n\
  /tmp/test_pass.py:3: DeprecationWarning: deprecated helper\n\
test_pass.py::test_b\n\
  /tmp/test_pass.py:7: DeprecationWarning: deprecated helper\n\
======================== 2 passed, 2 warnings in 0.02s =========================\n";
    let p_res = PytestTransformer.transform(
        p_raw.as_bytes(),
        &TransformContext {
            tool: "pytest",
            args: &s(&["-v"]),
        },
    );
    let p_out = String::from_utf8(p_res.output).unwrap();
    assert!(
        p_out.contains("warning: DeprecationWarning: deprecated helper (x2)"),
        "got: {p_out}"
    );

    // 6. bun test: banner-only stdout becomes empty; assertion key padding trimmed.
    let bun_banner = JsTestTransformer.transform(
        b"bun test v1.3.14 (0d9b296a)\n",
        &TransformContext {
            tool: "bun",
            args: &s(&["test"]),
        },
    );
    assert!(
        bun_banner.output.is_empty(),
        "expected empty stdout for banner-only"
    );

    let bun_fail = "\
bun test v1.3.14 (0d9b296a)\n\
debug before assert\n\
fail.test.mjs:\n\
     actual: 4,\n\
   expected: 5,\n\
   operator: \"strictEqual\",\n\
       code: \"ERR_ASSERTION\"\n";
    let bf_res = JsTestTransformer.transform(
        bun_fail.as_bytes(),
        &TransformContext {
            tool: "bun",
            args: &s(&["test"]),
        },
    );
    let bf_out = String::from_utf8(bf_res.output).unwrap();
    assert!(bf_out.contains("\nactual: 4,\n"), "got: {bf_out}");
    assert!(bf_out.contains("debug before assert"), "got: {bf_out}");

    // 8. html.rs: strips rustdoc UI chrome while keeping headings & content.
    let html_raw = "<main><h1>Crate serde Copy item path</h1><p><a href=\"../src/serde/lib.rs.html#1\">Source</a></p><p>Expand description</p><p>Real docs.</p></main>";
    let h_res = HtmlTransformer.transform(
        html_raw.as_bytes(),
        &TransformContext {
            tool: "curl",
            args: &s(&["-sL", "https://docs.rs/serde/latest/serde/"]),
        },
    );
    let h_out = String::from_utf8(h_res.output).unwrap();
    assert!(!h_out.contains("Copy item path"), "got: {h_out}");
    assert!(!h_out.contains("Expand description"), "got: {h_out}");
    assert!(h_out.contains("Real docs."), "got: {h_out}");
}

#[test]
fn kubectl_gh_glab_docker_git_optimizations() {
    use tokrim::router::JsonProfile;
    use tokrim::transformer::json::JsonTransformer;
    use tokrim::transformer::list::ListTransformer;
    use tokrim::transformer::markdown::MarkdownTransformer;

    // 1. kubectl get pods folds >=6 healthy Running pods, keeps unhealthy verbatim.
    let mut pods = String::from("NAME            READY   STATUS             RESTARTS   AGE\n");
    for i in 0..8 {
        pods.push_str(&format!(
            "web-{i}           1/1     Running            0          3d\n"
        ));
    }
    pods.push_str("api-broken      0/1     CrashLoopBackOff   5          12m\n");
    let kp_res = ListTransformer.transform(
        pods.as_bytes(),
        &TransformContext {
            tool: "kubectl",
            args: &s(&["get", "pods"]),
        },
    );
    let kp_out = String::from_utf8(kp_res.output).unwrap();
    assert!(kp_out.contains("api-broken"), "got: {kp_out}");
    assert!(kp_out.contains("CrashLoopBackOff"), "got: {kp_out}");
    assert!(
        kp_out.contains("ok: 8 Running pods (0 restarts)"),
        "got: {kp_out}"
    );
    assert!(!kp_out.contains("web-0"), "got: {kp_out}");

    // 2. kubectl events groups identical rows with (xN).
    let events = "\
LAST SEEN   TYPE      REASON   OBJECT         MESSAGE\n\
1m          Normal    Pulled   pod/web-0      Container image already present\n\
2m          Normal    Pulled   pod/web-0      Container image already present\n\
3m          Warning   Failed   pod/api-bad    Error: ImagePullBackOff\n";
    let ke_res = ListTransformer.transform(
        events.as_bytes(),
        &TransformContext {
            tool: "kubectl",
            args: &s(&["events"]),
        },
    );
    let ke_out = String::from_utf8(ke_res.output).unwrap();
    assert!(ke_out.contains("(x2)"), "got: {ke_out}");
    assert!(ke_out.contains("ImagePullBackOff"), "got: {ke_out}");

    // 3. gh pr list omits uniform OPEN column on >=3 rows.
    let prs = "\
101\tfeat: add a\tfeat/a\tOPEN\t2026-12-20T10:00:00Z\n\
102\tfix: b\tfix/b\tOPEN\t2026-12-21T10:00:00Z\n\
103\tperf: c\tperf/c\tOPEN\t2026-12-22T10:00:00Z\n";
    let gh_res = ListTransformer.transform(
        prs.as_bytes(),
        &TransformContext {
            tool: "gh",
            args: &s(&["pr", "list"]),
        },
    );
    let gh_out = String::from_utf8(gh_res.output).unwrap();
    assert!(gh_out.starts_with("(3 open)\n"), "got: {gh_out}");
    assert!(!gh_out.contains("| OPEN |"), "got: {gh_out}");
    assert!(gh_out.contains("feat/a"));

    // 4. glab relative ages compact.
    let glab = "!1\tgroup/proj!1\tfix bug\t\tabout 2 days ago\n";
    let gl_res = ListTransformer.transform(
        glab.as_bytes(),
        &TransformContext {
            tool: "glab",
            args: &s(&["mr", "list"]),
        },
    );
    let gl_out = String::from_utf8(gl_res.output).unwrap();
    assert!(gl_out.contains("2d ago"), "got: {gl_out}");

    // 5. docker ps header-only -> `0 containers`; volume ls folds 64-hex anonymous IDs.
    let dp_res = ListTransformer.transform(
        b"CONTAINER ID   IMAGE   COMMAND   CREATED   STATUS   PORTS   NAMES\n",
        &TransformContext {
            tool: "docker",
            args: &s(&["ps"]),
        },
    );
    assert_eq!(String::from_utf8(dp_res.output).unwrap(), "0 containers\n");

    let dv = format!(
        "DRIVER    VOLUME NAME\n\
         local     my_data\n\
         local     {}\n\
         local     {}\n",
        "a".repeat(64),
        "b".repeat(64)
    );
    let dv_res = ListTransformer.transform(
        dv.as_bytes(),
        &TransformContext {
            tool: "docker",
            args: &s(&["volume", "ls"]),
        },
    );
    let dv_out = String::from_utf8(dv_res.output).unwrap();
    assert!(dv_out.contains("local | my_data"), "got: {dv_out}");
    assert!(
        dv_out.contains("2 anonymous volume(s) (e.g. aaaaaaaaaaaa...)"),
        "got: {dv_out}"
    );

    // 6. gh markdown strips Dependabot command checkbox menus.
    let dep = "Real bump note.\n- [ ] `@dependabot rebase` will rebase this PR\n- [ ] `@dependabot recreate` will recreate this PR\n";
    let dm_res = MarkdownTransformer.transform(
        dep.as_bytes(),
        &TransformContext {
            tool: "gh",
            args: &s(&["pr", "view", "10"]),
        },
    );
    let dm_out = String::from_utf8(dm_res.output).unwrap();
    assert!(dm_out.contains("Real bump note."));
    assert!(!dm_out.contains("@dependabot rebase"), "got: {dm_out}");

    // 7. JsonProfile::GitHub strips default-false PR/repo flags & REST author_association: NONE.
    let gh_json = r#"{"number":1,"title":"hi","draft":false,"locked":false,"archived":false,"author_association":"NONE","mergeable_state":"clean","body":"keep"}"#;
    let gj_res = JsonTransformer {
        profile: JsonProfile::GitHub,
    }
    .transform(
        gh_json.as_bytes(),
        &TransformContext {
            tool: "gh",
            args: &s(&["api", "repos/a/b/pulls/1"]),
        },
    );
    let gj_out = String::from_utf8(gj_res.output).unwrap();
    assert!(!gj_out.contains("draft"), "got: {gj_out}");
    assert!(!gj_out.contains("author_association"), "got: {gj_out}");
    assert!(!gj_out.contains("mergeable_state"), "got: {gj_out}");
    assert!(gj_out.contains("\"title\":\"hi\""), "got: {gj_out}");
}

#[test]
fn html_pre_preserves_blank_runs_and_trailing_spaces_like_markdown_fences() {
    use tokrim::transformer::html::HtmlTransformer;

    let ctx = TransformContext {
        tool: "pipe",
        args: &[],
    };
    let raw = "<html><body><pre>line with trailing   \n\n\nnext</pre></body></html>";
    let res = HtmlTransformer.transform(raw.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).expect("valid utf8");
    assert!(
        out.contains("line with trailing   \n\n\nnext"),
        "fenced pre body changed: {out:?}"
    );
}

#[test]
fn logs_fold_vendor_stack_frames_and_drain_lite_templates_while_keeping_errors() {
    use tokrim::transformer::logs::LogsTransformer;

    let mut raw =
        String::from("TypeError: boom in user handler\n    at myApp (src/handler.ts:42:9)\n");
    for i in 0..6 {
        raw.push_str(&format!(
            "    at Router.handle (node_modules/express/lib/router.js:{i}:5)\n"
        ));
    }
    raw.push_str("    at main (src/server.ts:10:1)\n");
    for i in 1..=8 {
        raw.push_str(&format!("INFO processed shard {i}/8 in {}ms\n", i * 10));
    }
    raw.push_str("ERROR failed on shard 9 in 90ms\n");
    raw.push_str("ERROR failed on shard 10 in 100ms\n");
    raw.push_str("ERROR failed on shard 11 in 110ms\n");
    raw.push_str("ERROR failed on shard 12 in 120ms\n");

    let res = LogsTransformer.transform(
        raw.as_bytes(),
        &TransformContext {
            tool: "pipe",
            args: &[],
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(out.contains("src/handler.ts:42:9"), "{out}");
    assert!(out.contains("src/server.ts:10:1"), "{out}");
    assert!(out.contains("internal/vendor frame lines folded"), "{out}");
    assert!(!out.contains("router.js:3:5"), "{out}");
    assert!(out.contains("INFO processed shard 1/8"), "{out}");
    assert!(out.contains("similar lines"), "{out}");
    assert!(out.contains("INFO processed shard 8/8"), "{out}");
    // Error lines are NEVER collapsed by Drain-lite template dedup.
    for n in 9..=12 {
        assert!(out.contains(&format!("ERROR failed on shard {n}")), "{out}");
    }
}

#[test]
fn diff_large_multi_file_prepends_compact_file_index() {
    use tokrim::transformer::diff::DiffTransformer;

    let mut raw = String::new();
    for i in 0..4 {
        raw.push_str(&format!(
            "diff --git a/src/mod_{i}.rs b/src/mod_{i}.rs\n\
             index 1111111..2222222 100644\n\
             --- a/src/mod_{i}.rs\n\
             +++ b/src/mod_{i}.rs\n\
             @@ -1,2 +1,2 @@\n"
        ));
        for j in 0..80 {
            raw.push_str(&format!("+let line_{i}_{j} = \"{}\";\n", "x".repeat(55)));
        }
    }
    let res = DiffTransformer.transform(
        raw.as_bytes(),
        &TransformContext {
            tool: "git",
            args: &s(&["diff"]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(out.starts_with("[tkr: diff index (4 files): "), "{out}");
    assert!(out.contains("src/mod_3.rs (+80/-0)"), "{out}");
}

#[test]
fn markdown_strips_empty_github_template_sections_outside_code_fences() {
    let md = "\
### Bug description

Crash when input is empty.

### Screenshots

_No response_

### Additional context

N/A

### Example

```markdown
### Example template

_No response_
```
";
    let res = MarkdownTransformer.transform(
        md.as_bytes(),
        &TransformContext {
            tool: "gh",
            args: &s(&["issue", "view", "42"]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(out.contains("### Bug description"), "{out}");
    assert!(out.contains("Crash when input is empty."), "{out}");
    assert!(!out.contains("### Screenshots"), "{out}");
    assert!(!out.contains("### Additional context"), "{out}");
    assert!(
        out.contains("```markdown\n### Example template\n\n_No response_\n```"),
        "fenced code block must stay untouched: {out}"
    );
}

#[test]
fn diff_large_single_file_tightens_unchanged_context_while_keeping_all_changes() {
    use tokrim::transformer::diff::DiffTransformer;

    let mut raw = String::from(
        "commit 1234567890abcdef1234567890abcdef12345678\nAuthor: Dev <dev@example.com>\nDate:   Fri Dec 25 10:00:00 2026 +0000\n\n    big refactor\n\ndiff --git a/src/big.rs b/src/big.rs\nindex 1111111..2222222 100644\n--- a/src/big.rs\n+++ b/src/big.rs\n",
    );
    for i in 0..45 {
        raw.push_str(&format!(
            "@@ -{l},7 +{l},7 @@ fn block_{i}()\n\
             \x20// outer_before_{i} padding line to exceed twelve kilobytes easily\n\
             \x20// outer_before_2_{i} second outer context line dropped on large diffs\n\
             \x20// immediate_before_{i} kept\n\
             -let old_{i} = 1;\n\
             +let new_{i} = 2;\n\
             \x20// immediate_after_{i} kept\n\
             \x20// outer_after_{i} dropped on large diffs\n",
            l = i * 20 + 1
        ));
    }
    assert!(raw.len() > 12_288);

    let res = DiffTransformer.transform(
        raw.as_bytes(),
        &TransformContext {
            tool: "git",
            args: &s(&["show", "HEAD"]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(
        out.len() < raw.len() * 75 / 100,
        "expected >=25% cut: {} -> {}",
        raw.len(),
        out.len()
    );
    assert!(out.contains("-let old_0 = 1;"));
    assert!(out.contains("+let new_44 = 2;"));
    assert!(out.contains(" // immediate_before_0 kept"));
    assert!(out.contains(" // immediate_after_0 kept"));
    assert!(!out.contains("outer_before_0"));
    assert!(!out.contains("outer_after_0"));
}

#[test]
fn diff_transformer_hard_converges_massive_multi_file_commit_under_15kb() {
    use tokrim::transformer::diff::DiffTransformer;
    let mut raw = String::from(
        "commit 1234567890abcdef1234567890abcdef12345678\nAuthor: Dev <dev@example.com>\nDate: Fri Dec 26 12:00:00 2026 +0530\n\n    chore: large multi-file refactor\n\n",
    );
    for f in 0..40 {
        raw.push_str(&format!(
            "diff --git a/src/mod_{f}.rs b/src/mod_{f}.rs\n--- a/src/mod_{f}.rs\n+++ b/src/mod_{f}.rs\n@@ -1,20 +1,20 @@\n"
        ));
        for l in 0..24 {
            raw.push_str(&format!(
                "+let line_{f}_{l} = \"{}\";\n",
                "x".repeat(if l == 3 { 600 } else { 40 })
            ));
        }
    }
    assert!(raw.len() > 45_000, "raw len={}", raw.len());

    let res = DiffTransformer.transform(
        raw.as_bytes(),
        &TransformContext {
            tool: "git",
            args: &s(&["show", "HEAD~1"]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(
        out.len() <= 9_728,
        "expected hard-budget diff <= 9.5 KB (under ~10 KB harness cliff), got {}B",
        out.len()
    );
    assert!(
        out.contains("[tkr: diff index (40 files):"),
        "missing diff index:\n{}",
        &out[..out.len().min(300)]
    );
}

#[test]
fn make_compacts_cc_cargo_and_mixed_failures_while_keeping_failing_cmd() {
    use tokrim::transformer::build::BuildTransformer;

    let raw = "\
make[1]: Entering directory '/repo/sub'\n\
make[1]: Nothing to be done for 'headers'.\n\
gcc -Wall -O2 -Iinclude -c ok1.c -o ok1.o\n\
gcc -Wall -O2 -Iinclude -c ok2.c -o ok2.o\n\
ar rcs libok.a ok1.o ok2.o\n\
gcc -Wall -O2 -Imissing -c bad.c -o bad.o\n\
bad.c:12:5: error: 'nope' undeclared (first use in this function)\n\
make[1]: *** [Makefile:42: bad.o] Error 1\n\
make[1]: Leaving directory '/repo/sub'\n\
   Compiling serde v1.0.210\n\
    Checking tokrim v1.33.4\n\
     Fresh memchr v2.7.4\n\
     Running unittests src/lib.rs (target/debug/deps/tokrim-abc123)\n\
running 22 tests\n\
test a ... ok\n\
test b ... ok\n\
test c ... ignored\n\
test d ... FAILED\n\
failures:\n\
    d\n\
test result: FAILED. 2 passed; 1 failed; 1 ignored\n";

    let res = BuildTransformer.transform(
        raw.as_bytes(),
        &TransformContext {
            tool: "make",
            args: &s(&["check"]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(res.compacted);
    assert!(out.len() < raw.len());
    // Noise dropped
    assert!(!out.contains("Entering directory"), "{out}");
    assert!(!out.contains("Leaving directory"), "{out}");
    assert!(!out.contains("Nothing to be done"), "{out}");
    assert!(!out.contains("ok1.c -o ok1.o"), "{out}");
    assert!(!out.contains("Compiling serde"), "{out}");
    assert!(!out.contains("Checking tokrim"), "{out}");
    assert!(!out.contains("Fresh memchr"), "{out}");
    assert!(!out.contains("test a ... ok"), "{out}");
    assert!(!out.contains("test c ... ignored"), "{out}");
    // Decision-critical lines preserved verbatim
    assert!(
        out.contains("gcc -Wall -O2 -Imissing -c bad.c -o bad.o"),
        "failing compiler command must be preserved:\n{out}"
    );
    assert!(
        out.contains("bad.c:12:5: error: 'nope' undeclared"),
        "{out}"
    );
    assert!(
        out.contains("make[1]: *** [Makefile:42: bad.o] Error 1"),
        "{out}"
    );
    assert!(out.contains("test d ... FAILED"), "{out}");
    assert!(out.contains("test result: FAILED."), "{out}");
    assert!(out.contains("2 passing, 1 skipped tests hidden"), "{out}");
    assert!(out.contains("build steps"), "{out}");
}

#[test]
fn glab_list_and_view_compact_headers_timestamps_and_uniform_state() {
    use tokrim::transformer::list::ListTransformer;
    use tokrim::transformer::markdown::MarkdownTransformer;

    // 1. Uniform `opened` column dropped, numeric timezone ISO timestamps shortened, space-padded table handled.
    let list_raw = "\
!10\torg/app!10\topened\tfix auth\t2026-12-28T10:15:30+00:00\n\
!11\torg/app!11\topened\tadd metrics\t2026-12-29T11:20:00-05:30\n\
!12\torg/app!12\topened\tclean logs\t2026-12-30T12:00:00Z\n";
    let list_out = String::from_utf8(
        ListTransformer
            .transform(
                list_raw.as_bytes(),
                &TransformContext {
                    tool: "glab",
                    args: &s(&["mr", "list"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(list_out.contains("(org/app!)\n"), "{list_out}");
    assert!(!list_out.contains("\topened\t"), "{list_out}");
    assert!(list_out.contains("2026-12-28"), "{list_out}");
    assert!(list_out.contains("2026-12-29"), "{list_out}");
    assert!(list_out.contains("2026-12-30"), "{list_out}");
    assert!(!list_out.contains("T10:15:30"), "{list_out}");

    // 2. Mixed states (`opened` + `merged`) MUST keep the state column verbatim.
    let mixed_raw = "\
!1\torg/app!1\topened\ta\n\
!2\torg/app!2\tmerged\tb\n\
!3\torg/app!3\topened\tc\n";
    let mixed_out = String::from_utf8(
        ListTransformer
            .transform(
                mixed_raw.as_bytes(),
                &TransformContext {
                    tool: "glab",
                    args: &s(&["mr", "list"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(mixed_out.contains("opened"), "{mixed_out}");
    assert!(mixed_out.contains("merged"), "{mixed_out}");

    // 3. Free-form `glab ci list` parenthesized age shortening.
    let ci_raw = "(success) • 3m12s • #99 • main (created 2 days ago)\n";
    let ci_out = String::from_utf8(
        ListTransformer
            .transform(
                ci_raw.as_bytes(),
                &TransformContext {
                    tool: "glab",
                    args: &s(&["ci", "list"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(ci_out.contains("(2d ago)"), "{ci_out}");

    // 4. `glab mr view` header compaction preserves fenced code blocks untouched.
    let view_raw = "\
title:\tFix refresh\n\
state:\topen\n\
assignees:\t\n\
milestone:\t\n\
draft:\tfalse\n\
locked:\tfalse\n\
confidential:\tfalse\n\
created_at:\t2026-12-28T09:00:00Z\n\
updated_at:\t2026-12-30T11:30:00+05:30\n\
--\n\
```text\n\
draft:\tfalse\n\
```\n";
    let view_out = String::from_utf8(
        MarkdownTransformer
            .transform(
                view_raw.as_bytes(),
                &TransformContext {
                    tool: "glab",
                    args: &s(&["mr", "view", "10"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(!view_out.contains("assignees:"), "{view_out}");
    assert!(!view_out.contains("milestone:"), "{view_out}");
    assert!(!view_out.contains("locked:"), "{view_out}");
    assert!(view_out.contains("created_at:\t2026-12-28\n"), "{view_out}");
    assert!(view_out.contains("updated_at:\t2026-12-30\n"), "{view_out}");
    assert!(
        view_out.contains("```text\ndraft:\tfalse\n```"),
        "code block must remain untouched:\n{view_out}"
    );
}

#[test]
fn audit_hardening_panics_redaction_and_transformer_accuracy() {
    use tokrim::router::{JsonProfile, Pipeline};
    use tokrim::transformer::apply_pipeline_with_pointer;
    use tokrim::transformer::build::BuildTransformer;
    use tokrim::transformer::cargo::CargoTransformer;
    use tokrim::transformer::go::GoTransformer;
    use tokrim::transformer::infra::InfraTransformer;
    use tokrim::transformer::jsdiag::JsDiagTransformer;
    use tokrim::transformer::list::ListTransformer;
    use tokrim::transformer::logs::LogsTransformer;
    use tokrim::transformer::markdown::MarkdownTransformer;
    use tokrim::transformer::pytool::PyToolTransformer;
    use tokrim::transformer::search::SearchTransformer;

    // 1. UTF-8 panic regression in `strip_ansi` on `\x1b(` followed by multibyte UTF-8.
    let ansi_out = String::from_utf8(
        LogsTransformer
            .transform(
                "\x1b(éhello\x1b)日world\n".as_bytes(),
                &TransformContext {
                    tool: "gh",
                    args: &s(&["run", "view"]),
                },
            )
            .output,
    )
    .unwrap();
    assert_eq!(ansi_out.trim(), "helloworld");

    // 2. Integer underflow panic regression in `parse_mypy_line` on `10:20: error: foo`.
    let mypy_in = "10:20: error: bogus\nsrc/app.py:12:5: error: Incompatible types [assignment]\nFound 1 error in 1 file\n";
    let mypy_out = String::from_utf8(
        PyToolTransformer
            .transform(
                mypy_in.as_bytes(),
                &TransformContext {
                    tool: "mypy",
                    args: &s(&["src"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(mypy_out.contains("src/app.py"), "{mypy_out}");

    // 3. Centralized secret redaction on compacted non-Logs pipelines (git diff + JSON).
    let secret = format!("{}{}", "ghp_", "9876543210abcdef1234567890abcdef1234");
    let mut big_diff = format!(
        "diff --git a/Cargo.lock b/Cargo.lock\n{}\n\
         diff --git a/src/cfg.rs b/src/cfg.rs\n--- a/src/cfg.rs\n+++ b/src/cfg.rs\n@@ -1 +1,2 @@\n+const T: &str = \"{secret}\";\n",
        "+line\n".repeat(400)
    );
    big_diff.push('\n');
    let diff_res =
        apply_pipeline_with_pointer(Pipeline::Diff, "git", &s(&["diff"]), big_diff.into_bytes());
    let diff_str = String::from_utf8(diff_res.bytes).unwrap();
    assert!(
        !diff_str.contains(&secret),
        "diff leaked secret:\n{diff_str}"
    );
    assert!(diff_str.contains("[REDACTED:GITHUB_TOKEN]"), "{diff_str}");

    let json_secret = serde_json::json!({
        "token": secret,
        "pem": "-----BEGIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEAtruncated",
        "items": (0..30).map(|i| serde_json::json!({"id": i, "empty": null, "v": "a  b"})).collect::<Vec<_>>()
    })
    .to_string();
    let j_res = apply_pipeline_with_pointer(
        Pipeline::Json(JsonProfile::Generic),
        "curl",
        &[],
        json_secret.into_bytes(),
    );
    let j_str = String::from_utf8(j_res.bytes).unwrap();
    let j_val: serde_json::Value = serde_json::from_str(&j_str).expect("valid JSON");
    assert_eq!(j_val["token"], "[REDACTED:GITHUB_TOKEN]");
    assert_eq!(j_val["pem"], "[REDACTED:PRIVATE_KEY]");
    assert_eq!(j_val["items"][0]["v"], "a  b");

    // 4. Failing `cargo test` must NOT emit `ok (...)` or hide failures under `passing lines hidden`.
    let fail_cargo = "\
   Compiling app v0.1.0\n\
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1.23s\n\
     Running unittests src/lib.rs (target/debug/deps/app-123)\n\
running 2 tests\n\
test a ... ok\n\
test b ... FAILED\n\
failures:\n\
---- b stdout ----\n\
assertion failed\n\
test result: FAILED. 1 passed; 1 failed; 0 ignored\n";
    let fail_out = String::from_utf8(
        CargoTransformer
            .transform(
                fail_cargo.as_bytes(),
                &TransformContext {
                    tool: "cargo",
                    args: &s(&["test"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(
        !fail_out.contains("ok (1.23s)"),
        "failing cargo emitted ok:\n{fail_out}"
    );
    assert!(fail_out.contains("test b ... FAILED"), "{fail_out}");

    // 5. `eslint` preserves errors in file paths containing spaces.
    let eslint_in =
        "C:\\Users\\John Doe\\src\\app.ts\n  10:5  error  Bad  spacing  semi\n\n✖ 1 problem\n";
    let eslint_out = String::from_utf8(
        JsDiagTransformer
            .transform(
                eslint_in.as_bytes(),
                &TransformContext {
                    tool: "eslint",
                    args: &s(&["src"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(eslint_out.contains("John Doe"), "{eslint_out}");
    assert!(eslint_out.contains("Bad  spacing"), "{eslint_out}");

    // 6. `markdown` protects inline backticks, single-letter generics, comparisons, and `<svg-icon>`.
    let md_in = "Use `Option<P>` and `<code>x</code>`.\n\
                 Check Option<P> and if (i < b && b > 0) works.\n\
                 <svg><path/></svg> Keep trailing text\n\
                 <svg-icon name=\"ok\"/>\n\
                 Still here after svg-icon.\n";
    let md_out = String::from_utf8(
        MarkdownTransformer
            .transform(
                md_in.as_bytes(),
                &TransformContext {
                    tool: "gh",
                    args: &s(&["pr", "view", "1"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(md_out.contains("`Option<P>`"), "{md_out}");
    assert!(md_out.contains("`<code>x</code>`"), "{md_out}");
    assert!(md_out.contains("Option<P>"), "{md_out}");
    assert!(md_out.contains("i < b && b > 0"), "{md_out}");
    assert!(md_out.contains("Keep trailing text"), "{md_out}");
    assert!(md_out.contains("Still here after svg-icon."), "{md_out}");

    // 7. `search` preserves filenames with `-<digits>-` dates.
    let rg_in = "migrations/2026-01-01-init.sql:10:SELECT 1;\nmigrations/2026-01-01-init.sql:20:SELECT 2;\n";
    let rg_out = String::from_utf8(
        SearchTransformer
            .transform(
                rg_in.as_bytes(),
                &TransformContext {
                    tool: "rg",
                    args: &s(&["-n", "SELECT"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(
        rg_out.contains("migrations/2026-01-01-init.sql"),
        "{rg_out}"
    );

    // 8. `kubectl api-resources` handles empty SHORTNAMES without shifting NAMESPACED into APIVERSION.
    let api_res = "\
NAME          SHORTNAMES   APIVERSION   NAMESPACED   KIND\n\
bindings                   v1           true         Binding\n\
configmaps    cm           v1           true         ConfigMap\n\
endpoints     ep           v1           true         Endpoints\n\
secrets                    v1           true         Secret\n\
deployments   deploy       apps/v1      true         Deployment\n\
daemonsets    ds           apps/v1      true         DaemonSet\n";
    let api_out = String::from_utf8(
        ListTransformer
            .transform(
                api_res.as_bytes(),
                &TransformContext {
                    tool: "kubectl",
                    args: &s(&["api-resources"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(
        api_out.contains("v1: bindings, configmaps, endpoints, secrets"),
        "{api_out}"
    );
    assert!(!api_out.contains("true:"), "{api_out}");

    // 9. `terraform` resets `diff_nest_depth` on `]` and across resources.
    let tf_in = "\
  # aws_s3_bucket.a will be updated in-place\n\
  ~ resource \"aws_s3_bucket\" \"a\" {\n\
      ~ tags = [\n\
          + \"new\",\n\
        ]\n\
        unchanged_attr = \"keep_hidden\"\n\
    }\n\
  # aws_s3_bucket.b will be updated in-place\n\
  ~ resource \"aws_s3_bucket\" \"b\" {\n\
        unchanged_b = \"also_hidden\"\n\
      ~ acl = \"private\" -> \"public\"\n\
    }\n\
Plan: 0 to add, 2 to change, 0 to destroy.\n";
    let tf_out = String::from_utf8(
        InfraTransformer
            .transform(
                tf_in.as_bytes(),
                &TransformContext {
                    tool: "terraform",
                    args: &s(&["plan"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(!tf_out.contains("unchanged_attr"), "{tf_out}");
    assert!(!tf_out.contains("unchanged_b"), "{tf_out}");

    // 10. `go test -v` handles nested `t.Run` and `t.Parallel()` without leaking passing logs.
    let go_in = "\
=== RUN   TestParent\n\
=== PAUSE TestParent\n\
=== CONT  TestParent\n\
=== RUN   TestParent/sub_ok\n\
    sub_test.go:10: noisy passing log\n\
--- PASS: TestParent/sub_ok (0.00s)\n\
--- PASS: TestParent (0.00s)\n\
PASS\n\
ok  \texample.com/pkg\t0.010s\n";
    let go_out = String::from_utf8(
        GoTransformer
            .transform(
                go_in.as_bytes(),
                &TransformContext {
                    tool: "go",
                    args: &s(&["test", "-v", "./..."]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(!go_out.contains("noisy passing log"), "{go_out}");
    assert!(!go_out.contains("=== RUN"), "{go_out}");

    // 11. `ctest -V -j2` keeps failing logs under interleaved parallel output & preserves Timeout.
    let ctest_in = "\
Start  1: fast_pass\n\
Start  2: slow_fail\n\
1: ok detail\n\
2: fatal mismatch at line 42\n\
1/2 Test  #1: fast_pass ........   Passed    0.01 sec\n\
2/2 Test  #2: slow_fail ........***Timeout   5.00 sec\n";
    let ctest_out = String::from_utf8(
        BuildTransformer
            .transform(
                ctest_in.as_bytes(),
                &TransformContext {
                    tool: "ctest",
                    args: &s(&["-V", "-j2"]),
                },
            )
            .output,
    )
    .unwrap();
    assert!(
        ctest_out.contains("FAIL #2 slow_fail [Timeout   5.00 sec]"),
        "{ctest_out}"
    );
    assert!(
        ctest_out.contains("fatal mismatch at line 42"),
        "{ctest_out}"
    );
    assert!(!ctest_out.contains("ok detail"), "{ctest_out}");
}

#[test]
fn cargo_custom_target_dir_per_suite_counts_and_failure_dedup() {
    use tokrim::transformer::cargo::CargoTransformer;

    let ctx = TransformContext {
        tool: "cargo",
        args: &[],
    };

    // 1. Custom CARGO_TARGET_DIR (`cargo-target-tkr/` without `target/`) + multi-suite summary
    //    emits per-suite counts and strips `Compiling`/`Running` boilerplate cleanly.
    let multi = "\
   Compiling rtk-engine v0.49.0 (/tmp/wt/engine)\n\
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.39s\n\
     Running unittests src/lib.rs (/tmp/cargo-target-tkr/debug/deps/rtk_engine-abc)\n\
running 299 tests\n\
test a::ok_one ... ok\n\
test result: ok. 299 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s\n\
     Running tests/guide_examples.rs (/tmp/cargo-target-tkr/debug/deps/guide_examples-def)\n\
running 1 test\n\
test guide_ok ... ok\n\
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n\
   Doc-tests rtk_engine\n\
running 0 tests\n\
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n";
    let out = String::from_utf8(CargoTransformer.transform(multi.as_bytes(), &ctx).output).unwrap();
    assert!(!out.contains("Running unittests"), "{out}");
    assert!(!out.contains("Compiling "), "{out}");
    assert!(
        out.contains("ok: 300 passed, 0 failed (2 suites) [lib 299, guide_examples 1]"),
        "{out}"
    );

    // 2. Failing test run keeps panic location/assertion verbatim while dropping duplicate trailing list.
    let failing = "\
running 2 tests\n\
test ok_case ... ok\n\
test methods::truncate::tests::test_long_line_capped ... FAILED\n\
\n\
failures:\n\
\n\
---- methods::truncate::tests::test_long_line_capped stdout ----\n\
thread 'methods::truncate::tests::test_long_line_capped' panicked at engine/src/methods/truncate.rs:92:9:\n\
assertion failed: out.chars().count() <= MAX_LINE_CHARS\n\
\n\
failures:\n\
    methods::truncate::tests::test_long_line_capped\n\
\n\
test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out\n";
    let fout =
        String::from_utf8(CargoTransformer.transform(failing.as_bytes(), &ctx).output).unwrap();
    assert!(
        fout.contains("engine/src/methods/truncate.rs:92:9"),
        "{fout}"
    );
    assert!(
        fout.contains("test result: FAILED. 1 passed; 1 failed"),
        "{fout}"
    );
    assert_eq!(
        fout.matches("failures:").count(),
        1,
        "duplicate trailing failures: block should be dropped:\n{fout}"
    );
}

#[test]
fn diff_omitted_cargo_lock_summarizes_changed_package_versions() {
    use tokrim::transformer::diff::DiffTransformer;

    let diff = concat!(
        "diff --git a/Cargo.lock b/Cargo.lock\n",
        "--- a/Cargo.lock\n",
        "+++ b/Cargo.lock\n",
        "@@ -10,7 +10,7 @@\n",
        " [[package]]\n",
        " name = \"htmd\"\n",
        "-version = \"0.5.6\"\n",
        "+version = \"0.7.0\"\n",
        " source = \"registry+https://github.com/rust-lang/crates.io-index\"\n",
        "diff --git a/engine/Cargo.toml b/engine/Cargo.toml\n",
        "--- a/engine/Cargo.toml\n",
        "+++ b/engine/Cargo.toml\n",
        "@@ -18,1 +18,1 @@\n",
        "-htmd = \"0.5.6\"\n",
        "+htmd = \"0.7.0\"\n",
    );
    let ctx = TransformContext {
        tool: "git",
        args: &[],
    };
    let out = String::from_utf8(DiffTransformer.transform(diff.as_bytes(), &ctx).output).unwrap();
    assert!(
        out.contains("[tkr: omitted lockfile diff Cargo.lock (")
            && out.contains("changed: htmd 0.5.6 -> 0.7.0"),
        "expected lockfile bump summary, got:\n{out}"
    );
}

#[test]
fn cargo_clippy_clean_summary_and_failing_test_prelude_dedup() {
    use tokrim::transformer::cargo::CargoTransformer;

    let clippy_args = vec![
        "clippy".to_string(),
        "-p".to_string(),
        "rtk-engine".to_string(),
    ];
    let clippy_ctx = TransformContext {
        tool: "cargo",
        args: &clippy_args,
    };
    let clippy_raw = "    Checking rtk-engine v0.49.0\n    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.42s\n";
    let cout = String::from_utf8(
        CargoTransformer
            .transform(clippy_raw.as_bytes(), &clippy_ctx)
            .output,
    )
    .unwrap();
    assert_eq!(cout, "cargo clippy: ok (0 warnings, 0 errors, 0.42s)\n");

    let test_ctx = TransformContext {
        tool: "cargo",
        args: &[],
    };
    let failing = concat!(
        "running 2 tests\n",
        "test ok_case ... ok\n",
        "test methods::truncate::tests::test_long_line_capped ... FAILED\n",
        "\n",
        "failures:\n",
        "\n",
        "---- methods::truncate::tests::test_long_line_capped stdout ----\n",
        "thread 'methods::truncate::tests::test_long_line_capped' panicked at engine/src/methods/truncate.rs:92:9:\n",
        "assertion failed: out.chars().count() <= MAX_LINE_CHARS\n",
        "\n",
        "failures:\n",
        "    methods::truncate::tests::test_long_line_capped\n",
        "\n",
        "test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out\n",
    );
    let fout = String::from_utf8(
        CargoTransformer
            .transform(failing.as_bytes(), &test_ctx)
            .output,
    )
    .unwrap();
    assert!(
        fout.contains("engine/src/methods/truncate.rs:92:9"),
        "{fout}"
    );
    assert_eq!(
        fout.matches("failures:").count(),
        1,
        "duplicate trailing failures: block should be dropped:\n{fout}"
    );
}

#[test]
fn gh_pr_view_compacts_header_to_two_dense_lines() {
    use tokrim::transformer::markdown::MarkdownTransformer;

    let pr_raw = concat!(
        "title:\tbuild(proxy): add a release profile\n",
        "state:\tMERGED\n",
        "author:\tyacineb (Yacine)\n",
        "labels:\t\n",
        "assignees:\t\n",
        "reviewers:\taeppling (Approved), muradsalamov208-ship-it (Approved), bob (Changes requested)\n",
        "projects:\t\n",
        "milestone:\t\n",
        "number:\t5534\n",
        "url:\thttps://github.com/rtk-ai/rtk/pull/5534\n",
        "additions:\t11\n",
        "deletions:\t0\n",
        "auto-merge:\tdisabled\n",
        "--\n",
        "## Summary\n\nAdds LTO.\n",
    );
    let args = vec!["pr".to_string(), "view".to_string(), "5534".to_string()];
    let ctx = TransformContext {
        tool: "gh",
        args: &args,
    };
    let out = String::from_utf8(
        MarkdownTransformer
            .transform(pr_raw.as_bytes(), &ctx)
            .output,
    )
    .unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[0],
        "[MERGED] #5534 build(proxy): add a release profile"
    );
    assert_eq!(
        lines[1],
        "yacineb | +11/-0 | rev: 2 approved, changes requested: bob | https://github.com/rtk-ai/rtk/pull/5534"
    );
    assert_eq!(lines[2], "--");
    assert!(out.contains("Adds LTO."), "{out}");
    assert!(!out.contains("auto-merge"), "{out}");
}
