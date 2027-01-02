use crate::common::{fixture, s};
use std::fs;
use std::process::Command;
use tokrim::router::{
    JsonProfile, Pipeline, TargetTool, parse_invocation, parse_shim_invocation, select_pipeline,
    should_bypass,
};
use tokrim::transformer::{TransformContext, Transformer};

#[test]
fn router_parses_explicit_and_shim_invocations() {
    let explicit_gh = s(&["tkr", "gh", "pr", "view", "42"]);
    assert_eq!(
        parse_invocation(&explicit_gh),
        Some((TargetTool::Gh, s(&["pr", "view", "42"])))
    );

    let explicit_curl = s(&["/usr/local/bin/tkr", "curl", "-s", "https://example.com"]);
    assert_eq!(
        parse_invocation(&explicit_curl),
        Some((TargetTool::Curl, s(&["-s", "https://example.com"])))
    );

    let shim_gh = s(&["/home/dev/.local/bin/gh", "issue", "view", "7"]);
    assert_eq!(
        parse_invocation(&shim_gh),
        Some((TargetTool::Gh, s(&["issue", "view", "7"])))
    );

    let shim_curl = s(&["curl", "https://docs.rs"]);
    assert_eq!(
        parse_invocation(&shim_curl),
        Some((TargetTool::Curl, s(&["https://docs.rs"])))
    );
}

#[test]
fn router_parses_shim_invocation_before_builtins() {
    assert_eq!(
        parse_shim_invocation(&s(&["git", "init"])),
        Some((TargetTool::Git, s(&["init"])))
    );
    assert_eq!(
        parse_shim_invocation(&s(&["/usr/local/bin/docker", "stats", "--no-stream"])),
        Some((TargetTool::Docker, s(&["stats", "--no-stream"])))
    );
    assert_eq!(
        parse_shim_invocation(&s(&["cargo", "update"])),
        Some((TargetTool::Cargo, s(&["update"])))
    );
    assert_eq!(parse_shim_invocation(&s(&["tkr", "init"])), None);
    assert_eq!(parse_shim_invocation(&s(&["tkr", "git", "status"])), None);
}

#[cfg(unix)]
#[test]
fn shim_symlink_proxies_builtin_named_args_to_upstream_tool() {
    let temp_dir = std::env::temp_dir().join(format!("tokrim-shim-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    let shim_path = temp_dir.join("git");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_tkr"), &shim_path).unwrap();

    let out = Command::new(&shim_path)
        .env("TOKRIM_NO_UPDATE_CHECK", "1")
        .arg("--version")
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&temp_dir);

    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("git version"),
        "unexpected stdout: {stdout}"
    );
    assert!(
        !stdout.starts_with("tkr "),
        "unexpected tkr output: {stdout}"
    );
}

#[test]
fn router_bypasses_machine_and_file_flags() {
    assert!(should_bypass(
        TargetTool::Gh,
        &s(&["api", "repos/a/b", "--jq", ".name"])
    ));
    assert!(should_bypass(
        TargetTool::Gh,
        &s(&["pr", "view", "1", "-q", ".title"])
    ));
    assert!(should_bypass(TargetTool::Gh, &s(&["auth", "status"])));
    assert!(should_bypass(TargetTool::Gh, &s(&["pr", "checkout", "42"])));
    assert!(!should_bypass(TargetTool::Gh, &s(&["pr", "view", "42"])));
    assert!(!should_bypass(TargetTool::Gh, &s(&["api", "repos/a/b"])));

    assert!(should_bypass(
        TargetTool::Curl,
        &s(&["-o", "page.html", "https://example.com"])
    ));
    assert!(should_bypass(
        TargetTool::Curl,
        &s(&["-I", "https://example.com"])
    ));
    assert!(!should_bypass(
        TargetTool::Curl,
        &s(&["-s", "https://example.com"])
    ));
}

#[test]
fn router_selects_expected_pipelines() {
    assert_eq!(
        select_pipeline(TargetTool::Gh, &s(&["pr", "view", "42"]), b"# PR"),
        Pipeline::Markdown
    );
    assert_eq!(
        select_pipeline(
            TargetTool::Gh,
            &s(&["run", "view", "1", "--log-failed"]),
            b"2026-12-10T00:00:00Z err"
        ),
        Pipeline::Logs
    );
    assert_eq!(
        select_pipeline(TargetTool::Gh, &s(&["api", "repos/a/b"]), b"{\"id\":1}"),
        Pipeline::Json(JsonProfile::GitHub)
    );
    assert_eq!(
        select_pipeline(
            TargetTool::Gh,
            &s(&["pr", "view", "--json", "title"]),
            b"{\"title\":\"x\"}"
        ),
        Pipeline::Json(JsonProfile::GitHub)
    );
    assert_eq!(
        select_pipeline(
            TargetTool::Curl,
            &s(&["-s", "https://example.com"]),
            b"<!DOCTYPE html><html></html>"
        ),
        Pipeline::Html
    );
    assert_eq!(
        select_pipeline(
            TargetTool::Curl,
            &s(&["-s", "https://api.search.com"]),
            b"{\"results\":[]}"
        ),
        Pipeline::Json(JsonProfile::Generic)
    );
    // Non-UTF8 binary payload must always pass through untouched
    assert_eq!(
        select_pipeline(
            TargetTool::Curl,
            &s(&["-s", "https://example.com/bin"]),
            &[0xff, 0xfe, 0x00, 0x80]
        ),
        Pipeline::Passthrough
    );
}

// ============================================================================
// 2. Transformer Fixture Tests (Realistic Benchmarks)
// ============================================================================

#[test]
fn router_supports_wget_pr_diff_and_pr_list() {
    assert_eq!(
        parse_invocation(&s(&["tkr", "wget", "-qO-", "https://example.com"])),
        Some((TargetTool::Wget, s(&["-qO-", "https://example.com"])))
    );
    assert!(should_bypass(
        TargetTool::Wget,
        &s(&["-O", "out.html", "https://example.com"])
    ));
    assert!(!should_bypass(
        TargetTool::Wget,
        &s(&["-qO-", "https://example.com"])
    ));
    assert_eq!(
        select_pipeline(
            TargetTool::Wget,
            &s(&["-qO-", "https://example.com"]),
            b"<html><body><p>hi</p></body></html>"
        ),
        Pipeline::Html
    );
    assert_eq!(
        select_pipeline(
            TargetTool::Gh,
            &s(&["pr", "diff", "42"]),
            b"diff --git a/x b/x"
        ),
        Pipeline::Diff
    );
    assert_eq!(
        select_pipeline(TargetTool::Gh, &s(&["pr", "list"]), b"42\ttitle\tOPEN"),
        Pipeline::List
    );
}

#[test]
fn cli_supports_version_help_and_completions() {
    let tkr_bin = env!("CARGO_BIN_EXE_tkr");

    let ver = Command::new(tkr_bin).arg("--version").output().unwrap();
    assert!(ver.status.success());
    assert!(String::from_utf8_lossy(&ver.stdout).contains(env!("CARGO_PKG_VERSION")));

    let ver_short = Command::new(tkr_bin).arg("-v").output().unwrap();
    assert!(ver_short.status.success());
    assert_eq!(ver_short.stdout, ver.stdout);

    let bare = Command::new(tkr_bin).output().unwrap();
    assert!(
        bare.status.success(),
        "bare `tkr` should print help and exit 0"
    );

    let help = Command::new(tkr_bin).arg("--help").output().unwrap();
    assert!(help.status.success());
    assert_eq!(bare.stdout, help.stdout);
    let help_out = String::from_utf8_lossy(&help.stdout);
    assert!(
        help_out.contains("Usage:")
            && help_out.contains("tkr <command> [options]")
            && help_out.contains("For You (Humans):")
            && help_out.contains("For Both (Humans & AI Agents):")
            && help_out.contains("For AI Agents (CLI wrappers")
            && help_out.contains("review")
            && help_out.contains("handoff")
            && help_out.contains("pack")
            && help_out.contains("redact")
            && !help_out.contains("—")
            && !help_out.contains("\x1b["),
        "{help_out}"
    );

    let comp = Command::new(tkr_bin)
        .args(["completions", "bash"])
        .output()
        .unwrap();
    assert!(comp.status.success());
    assert!(String::from_utf8_lossy(&comp.stdout).contains("_tkr_completions"));
}

#[test]
fn hook_rewrites_allowlisted_and_rtk_gh_curl_without_breaking_other_tools() {
    use tokrim::hook::rewrite_command;

    assert_eq!(
        rewrite_command("gh pr view 42 -R org/repo"),
        Some("tkr gh pr view 42 -R org/repo".to_string())
    );
    assert_eq!(
        rewrite_command("rtk gh api repos/org/repo"),
        Some("tkr gh api repos/org/repo".to_string())
    );
    assert_eq!(
        rewrite_command("curl -sL \"https://docs.rs/memchr\""),
        Some("tkr curl -sL \"https://docs.rs/memchr\"".to_string())
    );
    assert_eq!(
        rewrite_command("wget -qO- https://example.com"),
        Some("tkr wget -qO- https://example.com".to_string())
    );

    // Must NOT touch other tools, bypassable flags, pipes, redirects, or already-tkr commands
    assert_eq!(
        rewrite_command("rtk git status"),
        Some("tkr git status".to_string())
    );
    assert_eq!(
        rewrite_command("cargo test").as_deref(),
        Some("tkr cargo test")
    );
    assert_eq!(rewrite_command("gh auth status"), None);
    assert_eq!(rewrite_command("gh api repos/a/b --jq .name"), None);
    assert_eq!(
        rewrite_command("curl -o page.html https://example.com"),
        None
    );
    assert_eq!(rewrite_command("gh pr view 1 > out.md"), None);
    assert_eq!(rewrite_command("gh pr view 1 | head -n 5"), None);
    assert_eq!(rewrite_command("tkr gh pr view 1"), None);
}

#[test]
fn router_handles_bundled_curl_flags_and_gh_leading_repo_flag() {
    assert!(should_bypass(
        TargetTool::Curl,
        &s(&["-sI", "https://example.com"])
    ));
    assert!(should_bypass(
        TargetTool::Curl,
        &s(&["-sLo", "out.html", "https://example.com"])
    ));
    assert!(should_bypass(
        TargetTool::Gh,
        &s(&["pr", "view", "42", "--web"])
    ));

    // `-R <owner/repo>` before `pr view` must not confuse positional subcommand detection.
    let gh_leading_r = s(&["-R", "asyncapi/generator", "pr", "view", "2356"]);
    assert!(!should_bypass(TargetTool::Gh, &gh_leading_r));
    assert_eq!(
        select_pipeline(TargetTool::Gh, &gh_leading_r, b"# PR"),
        Pipeline::Markdown
    );
}

#[test]
fn pipe_sniffs_formats_and_respects_explicit_flags() {
    use tokrim::router::sniff_pipe_pipeline;

    assert_eq!(
        sniff_pipe_pipeline(&[], b"{\"results\":[{\"title\":\"ok\"}]}"),
        Pipeline::Json(JsonProfile::Generic)
    );
    assert_eq!(
        sniff_pipe_pipeline(
            &[],
            b"<!DOCTYPE html><html><body><main><p>hi</p></main></body></html>"
        ),
        Pipeline::Html
    );
    assert_eq!(
        sniff_pipe_pipeline(&[], b"diff --git a/Cargo.lock b/Cargo.lock\n"),
        Pipeline::Diff
    );
    assert_eq!(
        sniff_pipe_pipeline(&[], b"2026-12-10T12:00:00Z error: boom\n"),
        Pipeline::Logs
    );
    assert_eq!(
        sniff_pipe_pipeline(
            &[],
            b"<!-- bot -->\n<details><summary>Hi</summary></details>\n"
        ),
        Pipeline::Markdown
    );
    assert_eq!(
        sniff_pipe_pipeline(&[], b"Just plain prose from a script.\n"),
        Pipeline::Passthrough
    );
    // Explicit flag overrides auto-sniffing
    assert_eq!(
        sniff_pipe_pipeline(&s(&["--md"]), b"plain text"),
        Pipeline::Markdown
    );
}

#[test]
fn cli_pipe_compacts_stdin_html_and_json() {
    use std::io::Write;
    use std::process::Stdio;

    let tkr_bin = env!("CARGO_BIN_EXE_tkr");
    let html_fixture = fixture("curl_search.html");

    let mut child = Command::new(tkr_bin)
        .arg("pipe")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn tkr pipe");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&html_fixture)
        .unwrap();
    let out = child.wait_with_output().unwrap();

    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("# memchr"));
    assert!(!stdout.contains("__NEXT_DATA__"));
    assert!(stdout.len() < html_fixture.len() / 2);
}

#[test]
fn router_and_diff_handle_expanded_gh_subcommands_and_generated_files() {
    use tokrim::transformer::diff::DiffTransformer;

    assert!(!should_bypass(TargetTool::Gh, &s(&["pr", "checks", "42"])));
    assert!(!should_bypass(
        TargetTool::Gh,
        &s(&["search", "issues", "tokrim"])
    ));
    assert!(!should_bypass(
        TargetTool::Gh,
        &s(&["release", "view", "v0.4.0"])
    ));
    assert!(!should_bypass(TargetTool::Gh, &s(&["repo", "view"])));
    assert_eq!(
        select_pipeline(
            TargetTool::Gh,
            &s(&["pr", "checks", "42"]),
            b"ci\tpass\t1m\n"
        ),
        Pipeline::List
    );
    assert_eq!(
        select_pipeline(
            TargetTool::Gh,
            &s(&["release", "view", "v0.4.0"]),
            b"## Notes\n"
        ),
        Pipeline::Markdown
    );

    let diff = "diff --git a/dist/app.min.js b/dist/app.min.js\n+minified()\n\
                diff --git a/src/lib.rs b/src/lib.rs\n+pub fn ok() {}\n";
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["pr", "diff"]),
    };
    let res = DiffTransformer.transform(diff.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(out.contains("[tkr: omitted generated diff dist/app.min.js (2 lines)]"));
    assert!(out.contains("+pub fn ok() {}"));
}

#[test]
fn cli_pipe_handles_oversized_json_and_keeps_valid_stdout() {
    use serde_json::{Value, json};
    use std::io::Write;
    use std::process::{Command, Stdio};

    let items: Vec<Value> = (0..800)
        .map(|i| json!({"id": i, "name": format!("release-0.1.{}", i), "notes": "changelog entry"}))
        .collect();
    let payload = serde_json::to_vec(&json!({"crate": "tokrim", "versions": items})).unwrap();
    assert!(payload.len() > 32_768);

    let tmp_spill = std::env::temp_dir().join(format!("tokrim-pipe-json-{}", fastrand::u64(..)));
    let bin = env!("CARGO_BIN_EXE_tkr");
    let mut child = Command::new(bin)
        .args(["pipe", "--json"])
        .env("TOKRIM_SPILL_DIR", &tmp_spill)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn tkr pipe --json");
    child.stdin.take().unwrap().write_all(&payload).unwrap();
    let out = child.wait_with_output().unwrap();

    assert!(out.status.success());
    assert!(out.stdout.len() <= 32_768);
    let parsed: Value = serde_json::from_slice(&out.stdout).expect("stdout must stay valid JSON");
    assert_eq!(parsed["crate"], "tokrim");
    assert_eq!(parsed["_tkr_truncated"], json!(true));
    assert!(parsed["versions"].as_array().unwrap().len() < 800);

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("[tkr: compacted "));
    assert!(stderr.contains("| raw: "));

    let _ = fs::remove_dir_all(&tmp_spill);
}

#[test]
fn router_and_hook_support_glab_allowlist_and_bypass_rules() {
    use tokrim::hook::rewrite_command;

    assert_eq!(
        parse_invocation(&s(&["tkr", "glab", "mr", "view", "42"])),
        Some((TargetTool::Glab, s(&["mr", "view", "42"])))
    );
    assert_eq!(
        parse_invocation(&s(&["glab", "ci", "trace", "100"])),
        Some((TargetTool::Glab, s(&["ci", "trace", "100"])))
    );

    // Interactive TUI, auth, and --web stay bypassed
    assert!(should_bypass(TargetTool::Glab, &s(&["auth", "status"])));
    assert!(should_bypass(TargetTool::Glab, &s(&["ci", "view"])));
    assert!(should_bypass(
        TargetTool::Glab,
        &s(&["mr", "view", "42", "--web"])
    ));

    // Allowlisted subcommands are compacted
    assert!(!should_bypass(
        TargetTool::Glab,
        &s(&["-R", "group/proj", "mr", "diff", "42"])
    ));
    assert!(!should_bypass(
        TargetTool::Glab,
        &s(&["api", "projects/1/merge_requests"])
    ));

    assert_eq!(
        select_pipeline(
            TargetTool::Glab,
            &s(&["api", "projects/1/merge_requests"]),
            b"[]"
        ),
        Pipeline::Json(JsonProfile::GitLab)
    );
    assert_eq!(
        select_pipeline(
            TargetTool::Glab,
            &s(&["mr", "view", "42", "-F", "json"]),
            b"{}"
        ),
        Pipeline::Json(JsonProfile::GitLab)
    );
    assert_eq!(
        select_pipeline(TargetTool::Glab, &s(&["mr", "diff", "42"]), b"diff --git"),
        Pipeline::Diff
    );
    assert_eq!(
        select_pipeline(TargetTool::Glab, &s(&["mr", "list"]), b"1\tfeat\n"),
        Pipeline::List
    );
    assert_eq!(
        select_pipeline(TargetTool::Glab, &s(&["ci", "trace", "100"]), b"log line"),
        Pipeline::Logs
    );
    assert_eq!(
        select_pipeline(TargetTool::Glab, &s(&["mr", "view", "42"]), b"# MR"),
        Pipeline::Markdown
    );

    assert_eq!(
        rewrite_command("glab mr view 42").as_deref(),
        Some("tkr glab mr view 42")
    );
    assert_eq!(rewrite_command("glab ci view"), None);
}

#[test]
fn router_and_hook_support_kubectl_allowlist_and_bypass_rules() {
    use tokrim::hook::rewrite_command;

    assert_eq!(
        parse_invocation(&s(&["tkr", "kubectl", "get", "pods", "-n", "prod"])),
        Some((TargetTool::Kubectl, s(&["get", "pods", "-n", "prod"])))
    );
    assert_eq!(
        parse_invocation(&s(&["kubectl", "logs", "my-pod"])),
        Some((TargetTool::Kubectl, s(&["logs", "my-pod"])))
    );

    // Streaming, interactive, mutating, and custom-format commands stay bypassed
    assert!(should_bypass(
        TargetTool::Kubectl,
        &s(&["logs", "-f", "my-pod"])
    ));
    assert!(should_bypass(
        TargetTool::Kubectl,
        &s(&["get", "pods", "--watch"])
    ));
    assert!(should_bypass(
        TargetTool::Kubectl,
        &s(&["exec", "-it", "my-pod", "--", "sh"])
    ));
    assert!(should_bypass(
        TargetTool::Kubectl,
        &s(&["apply", "-f", "deploy.yaml"])
    ));
    assert!(should_bypass(
        TargetTool::Kubectl,
        &s(&["get", "pods", "-o", "yaml"])
    ));
    assert!(should_bypass(
        TargetTool::Kubectl,
        &s(&["get", "pods", "-o", "jsonpath={.items[*].metadata.name}"])
    ));

    // Read-only allowlisted commands are compacted
    assert!(!should_bypass(
        TargetTool::Kubectl,
        &s(&["-n", "kube-system", "get", "pods", "-o", "json"])
    ));
    assert!(!should_bypass(
        TargetTool::Kubectl,
        &s(&["describe", "pod", "api-123"])
    ));
    assert!(!should_bypass(
        TargetTool::Kubectl,
        &s(&["logs", "api-123", "--tail=200"])
    ));

    assert_eq!(
        select_pipeline(
            TargetTool::Kubectl,
            &s(&["get", "pods", "-o", "json"]),
            b"{}"
        ),
        Pipeline::Json(JsonProfile::Kubernetes)
    );
    assert_eq!(
        select_pipeline(TargetTool::Kubectl, &s(&["logs", "api-123"]), b"log line"),
        Pipeline::Logs
    );
    assert_eq!(
        select_pipeline(
            TargetTool::Kubectl,
            &s(&["get", "pods", "-A"]),
            b"NAMESPACE   NAME\n"
        ),
        Pipeline::List
    );

    assert_eq!(
        rewrite_command("kubectl get pods -n default").as_deref(),
        Some("tkr kubectl get pods -n default")
    );
    assert_eq!(rewrite_command("kubectl logs -f api-123"), None);
    assert_eq!(rewrite_command("kubectl exec -it api-123 -- sh"), None);
}

#[test]
fn hook_handles_windows_exe_and_backslash_paths() {
    use tokrim::hook::rewrite_command;

    assert_eq!(rewrite_command(r"C:\bin\tkr.exe gh pr view 1"), None);
    assert_eq!(
        rewrite_command("tkr.exe curl -sL https://example.com"),
        None
    );
    assert_eq!(
        rewrite_command("gh.exe pr view 1").as_deref(),
        Some("tkr gh.exe pr view 1")
    );
    assert_eq!(
        rewrite_command("rtk.exe curl -sL https://example.com").as_deref(),
        Some("tkr curl -sL https://example.com")
    );
}

#[test]
fn expanded_readonly_subcommands_route_and_bypass_safely() {
    use tokrim::hook::rewrite_command;

    // Newly added `gh` read-only subcommands
    assert!(!should_bypass(TargetTool::Gh, &s(&["workflow", "list"])));
    assert!(!should_bypass(
        TargetTool::Gh,
        &s(&["workflow", "view", "ci.yml"])
    ));
    assert!(!should_bypass(TargetTool::Gh, &s(&["repo", "list"])));
    assert!(!should_bypass(TargetTool::Gh, &s(&["cache", "list"])));
    assert!(!should_bypass(TargetTool::Gh, &s(&["label", "list"])));
    assert!(!should_bypass(TargetTool::Gh, &s(&["gist", "list"])));
    assert!(!should_bypass(TargetTool::Gh, &s(&["status"])));
    // Code-printing or mutating `gh` subcommands stay bypassed
    assert!(should_bypass(TargetTool::Gh, &s(&["gist", "view", "abc"])));
    assert!(should_bypass(
        TargetTool::Gh,
        &s(&["workflow", "run", "ci.yml"])
    ));

    assert_eq!(
        select_pipeline(
            TargetTool::Gh,
            &s(&["workflow", "list"]),
            b"CI\tactive\t1\n"
        ),
        Pipeline::List
    );
    assert_eq!(
        select_pipeline(
            TargetTool::Gh,
            &s(&["workflow", "view", "ci.yml", "--yaml"]),
            b"name: CI\n"
        ),
        Pipeline::Passthrough
    );
    assert_eq!(
        select_pipeline(TargetTool::Gh, &s(&["status"]), b"Assigned Issues\n"),
        Pipeline::List
    );

    // Newly added `glab` read-only subcommands
    assert!(!should_bypass(TargetTool::Glab, &s(&["ci", "get"])));
    assert!(!should_bypass(TargetTool::Glab, &s(&["repo", "list"])));
    assert!(!should_bypass(TargetTool::Glab, &s(&["label", "list"])));
    assert_eq!(
        select_pipeline(
            TargetTool::Glab,
            &s(&["ci", "get", "--output", "json"]),
            b"{}"
        ),
        Pipeline::Json(JsonProfile::GitLab)
    );
    assert_eq!(
        select_pipeline(TargetTool::Glab, &s(&["repo", "list"]), b"path\turl\n"),
        Pipeline::List
    );

    // Newly added `kubectl` read-only subcommands (`explain`, `rollout history/status`)
    assert!(!should_bypass(
        TargetTool::Kubectl,
        &s(&["explain", "pods"])
    ));
    assert!(!should_bypass(
        TargetTool::Kubectl,
        &s(&["rollout", "history", "deploy/api"])
    ));
    assert!(!should_bypass(
        TargetTool::Kubectl,
        &s(&["rollout", "status", "deploy/api"])
    ));
    // Mutating `rollout` subcommands must stay bypassed
    assert!(should_bypass(
        TargetTool::Kubectl,
        &s(&["rollout", "restart", "deploy/api"])
    ));
    assert!(should_bypass(
        TargetTool::Kubectl,
        &s(&["rollout", "undo", "deploy/api"])
    ));

    assert_eq!(
        select_pipeline(
            TargetTool::Kubectl,
            &s(&["explain", "pods"]),
            b"KIND:     Pod\n"
        ),
        Pipeline::Describe
    );
    assert_eq!(
        select_pipeline(
            TargetTool::Kubectl,
            &s(&["rollout", "history", "deploy/api"]),
            b"REVISION  CHANGE-CAUSE\n"
        ),
        Pipeline::List
    );
    assert_eq!(rewrite_command("kubectl rollout restart deploy/api"), None);
    assert_eq!(
        rewrite_command("kubectl rollout history deploy/api").as_deref(),
        Some("tkr kubectl rollout history deploy/api")
    );
}

#[test]
fn docker_allowlist_bypasses_mutations_and_routes_readonly_commands() {
    use tokrim::hook::rewrite_command;

    assert!(!should_bypass(TargetTool::Docker, &s(&["ps", "-a"])));
    assert!(!should_bypass(TargetTool::Docker, &s(&["images"])));
    assert!(!should_bypass(TargetTool::Docker, &s(&["logs", "web"])));
    assert!(!should_bypass(TargetTool::Docker, &s(&["inspect", "web"])));
    assert!(!should_bypass(
        TargetTool::Docker,
        &s(&["stats", "--no-stream"])
    ));
    assert!(!should_bypass(
        TargetTool::Docker,
        &s(&["compose", "-f", "compose.yml", "ps"])
    ));
    assert!(!should_bypass(TargetTool::Docker, &s(&["system", "df"])));

    // Streaming, interactive, custom-format, and mutating commands must bypass.
    assert!(should_bypass(
        TargetTool::Docker,
        &s(&["logs", "-f", "web"])
    ));
    assert!(should_bypass(
        TargetTool::Docker,
        &s(&["compose", "logs", "--follow"])
    ));
    assert!(should_bypass(TargetTool::Docker, &s(&["stats"])));
    assert!(should_bypass(
        TargetTool::Docker,
        &s(&["ps", "--format", "{{.Names}}"])
    ));
    assert!(should_bypass(TargetTool::Docker, &s(&["run", "alpine"])));
    assert!(should_bypass(
        TargetTool::Docker,
        &s(&["exec", "-it", "web", "sh"])
    ));
    assert!(should_bypass(TargetTool::Docker, &s(&["build", "."])));

    assert_eq!(
        select_pipeline(TargetTool::Docker, &s(&["inspect", "web"]), b"[{}]"),
        Pipeline::Json(JsonProfile::Docker)
    );
    assert_eq!(
        select_pipeline(
            TargetTool::Docker,
            &s(&["ps", "--format", "json"]),
            b"{\"ID\":\"1\"}"
        ),
        Pipeline::Json(JsonProfile::Docker)
    );
    assert_eq!(
        select_pipeline(TargetTool::Docker, &s(&["logs", "web"]), b"log\n"),
        Pipeline::Logs
    );
    assert_eq!(
        select_pipeline(TargetTool::Docker, &s(&["info"]), b"Server:\n"),
        Pipeline::Describe
    );
    assert_eq!(
        select_pipeline(TargetTool::Docker, &s(&["ps"]), b"CONTAINER ID\n"),
        Pipeline::List
    );

    assert_eq!(
        rewrite_command("docker ps -a").as_deref(),
        Some("tkr docker ps -a")
    );
    assert_eq!(
        rewrite_command("docker compose -f compose.yml ps").as_deref(),
        Some("tkr docker compose -f compose.yml ps")
    );
    assert_eq!(rewrite_command("docker logs -f web"), None);
    assert_eq!(rewrite_command("docker exec -it web sh"), None);
}

#[test]
fn audit_security_and_bypass_regressions() {
    use tokrim::hook::rewrite_command;

    // Mutating gh/glab api calls must bypass.
    assert!(should_bypass(
        TargetTool::Gh,
        &s(&["api", "repos/o/r/issues", "-f", "title=bug"])
    ));
    assert!(!should_bypass(
        TargetTool::Gh,
        &s(&["api", "-X", "GET", "search/issues", "-f", "q=bug"])
    ));
    assert!(should_bypass(
        TargetTool::Glab,
        &s(&["api", "-X", "POST", "projects/1/issues"])
    ));
    assert!(should_bypass(
        TargetTool::Glab,
        &s(&["api", "projects/1/issues", "-f", "title=bug"])
    ));

    // Bundled streaming flags must bypass; compose -f <file> logs must still compact.
    assert!(should_bypass(
        TargetTool::Docker,
        &s(&["logs", "-ft", "web"])
    ));
    assert!(!should_bypass(
        TargetTool::Docker,
        &s(&["compose", "-f", "compose.yml", "logs"])
    ));
    assert!(should_bypass(
        TargetTool::Docker,
        &s(&["inspect", "-f", "{{.State.Running}}", "web"])
    ));
    assert!(should_bypass(
        TargetTool::Kubectl,
        &s(&["logs", "-ft", "pod"])
    ));
    assert!(should_bypass(
        TargetTool::Kubectl,
        &s(&["get", "pods", "-o", "name"])
    ));

    // Cloud mutating verbs with "list"/"show" names must bypass.
    assert!(should_bypass(
        TargetTool::Gcloud,
        &s(&["compute", "instances", "delete", "list", "--format=json"])
    ));
    assert!(should_bypass(
        TargetTool::Az,
        &s(&["group", "delete", "--name", "show"])
    ));

    // Curl attached values must not falsely bypass.
    assert!(!should_bypass(
        TargetTool::Curl,
        &s(&["-sL", "-HOrigin:https://x.io", "https://x.io"])
    ));
    assert!(!should_bypass(
        TargetTool::Wget,
        &s(&["-qO-", "--header=FOO-", "https://x.io"])
    ));

    // Path-prefixed commands and whitespace-only chain segments.
    assert_eq!(
        rewrite_command("/usr/bin/git status").as_deref(),
        Some("tkr /usr/bin/git status")
    );
    assert_eq!(
        rewrite_command("git status &&   && git log").as_deref(),
        Some("tkr git status &&   && tkr git log")
    );

    // Node script args containing --test must bypass; --watch-path must bypass.
    assert!(should_bypass(
        TargetTool::Node,
        &s(&["my-cli.js", "--test"])
    ));
    assert!(should_bypass(
        TargetTool::Node,
        &s(&["--test", "--watch-path=src"])
    ));

    // Cargo --open / --fix must bypass.
    assert!(should_bypass(TargetTool::Cargo, &s(&["doc", "--open"])));
    assert!(should_bypass(TargetTool::Cargo, &s(&["clippy", "--fix"])));

    // Terraform -raw must bypass.
    assert!(should_bypass(
        TargetTool::Terraform,
        &s(&["output", "-raw", "db_url"])
    ));

    // Tree -Ifoo should not falsely bypass on 'f', while -o must bypass.
    assert!(!should_bypass(TargetTool::Tree, &s(&["-Ifoo"])));
    assert!(should_bypass(TargetTool::Tree, &s(&["-o", "out.txt"])));

    // AWS s3 ls uses List pipeline instead of Json.
    assert_eq!(
        select_pipeline(TargetTool::Aws, &s(&["s3", "ls"]), b"2026-01-01 file\n"),
        Pipeline::List
    );

    // Leading safe env vars rewrite cleanly; TOKRIM_BYPASS=1 must never rewrite.
    assert_eq!(
        rewrite_command("CI=true vitest run").as_deref(),
        Some("CI=true tkr vitest run")
    );
    assert_eq!(
        rewrite_command("GIT_PAGER=cat git log").as_deref(),
        Some("GIT_PAGER=cat tkr git log")
    );
    assert_eq!(rewrite_command("TOKRIM_BYPASS=1 git status"), None);

    // JS package manager value flags before subcommand must not falsely bypass.
    assert!(!should_bypass(
        TargetTool::Npm,
        &s(&["--prefix", "apps/web", "test"])
    ));
    assert!(!should_bypass(
        TargetTool::Pnpm,
        &s(&["--filter", "@org/pkg", "test"])
    ));
    assert!(!should_bypass(
        TargetTool::Bun,
        &s(&["--cwd", "apps/web", "test"])
    ));

    // Bracketed timestamp log lines must not sniff as JSON.
    assert_ne!(
        tokrim::router::sniff_pipe_pipeline(&[], b"[2026-12-22 10:00:00] error: boom\n"),
        Pipeline::Json(JsonProfile::Generic)
    );
}

#[test]
fn pr3_untapped_routes_rg_files_tree_a_git_grep_graphql_and_curl_profiles() {
    // rg --files / -l route to Pipeline::Fs; grep -l stays bypassed.
    assert!(!should_bypass(TargetTool::Rg, &s(&["--files"])));
    assert_eq!(
        select_pipeline(TargetTool::Rg, &s(&["--files"]), b"src/main.rs\n"),
        Pipeline::Fs
    );
    assert!(!should_bypass(TargetTool::Rg, &s(&["-l", "foo"])));
    assert_eq!(
        select_pipeline(TargetTool::Rg, &s(&["-l", "foo"]), b"src/main.rs\n"),
        Pipeline::Fs
    );
    assert!(should_bypass(TargetTool::Grep, &s(&["-l", "foo"])));

    // tree -a is now allowlisted (FsTransformer prunes .git while keeping dotfiles).
    assert!(!should_bypass(TargetTool::Tree, &s(&["-a"])));

    // git grep routes to Pipeline::Search; git grep -c / -l stay bypassed.
    assert!(!should_bypass(TargetTool::Git, &s(&["grep", "foo"])));
    assert_eq!(
        select_pipeline(TargetTool::Git, &s(&["grep", "foo"]), b"src/a.rs:1:foo\n"),
        Pipeline::Search
    );
    assert!(should_bypass(TargetTool::Git, &s(&["grep", "-l", "foo"])));

    // Read-only gh api graphql is allowed; mutations stay bypassed.
    assert!(!should_bypass(
        TargetTool::Gh,
        &s(&["api", "graphql", "-f", "query=query { viewer { login } }"])
    ));
    assert!(should_bypass(
        TargetTool::Gh,
        &s(&[
            "api",
            "graphql",
            "-f",
            "query=mutation { closeIssue(input:{}) { clientMutationId } }"
        ])
    ));

    // gh api diff Accept header routes to Pipeline::Diff.
    assert_eq!(
        select_pipeline(
            TargetTool::Gh,
            &s(&[
                "api",
                "-H",
                "Accept: application/vnd.github.diff",
                "repos/o/r/pulls/1"
            ]),
            b"diff --git a/a b/a\n"
        ),
        Pipeline::Diff
    );

    // URL-aware curl profiles for GitHub JSON, GitLab JSON, and raw Markdown.
    assert_eq!(
        select_pipeline(
            TargetTool::Curl,
            &s(&["-sL", "https://api.github.com/repos/devxdh/tokrim"]),
            b"{}"
        ),
        Pipeline::Json(JsonProfile::GitHub)
    );
    assert_eq!(
        select_pipeline(
            TargetTool::Curl,
            &s(&["-sL", "https://gitlab.com/api/v4/projects/1"]),
            b"{}"
        ),
        Pipeline::Json(JsonProfile::GitLab)
    );
    assert_eq!(
        select_pipeline(
            TargetTool::Curl,
            &s(&[
                "-sL",
                "https://raw.githubusercontent.com/devxdh/tokrim/main/README.md"
            ]),
            b"# tokrim\n"
        ),
        Pipeline::Markdown
    );
}

#[test]
fn git_allowlist_bypasses_mutations_and_routes_readonly_commands() {
    use tokrim::hook::rewrite_command;

    assert!(!should_bypass(TargetTool::Git, &s(&["diff"])));
    assert!(!should_bypass(
        TargetTool::Git,
        &s(&["-C", "/tmp/repo", "diff", "HEAD~1"])
    ));
    assert!(!should_bypass(TargetTool::Git, &s(&["show", "HEAD"])));
    assert!(!should_bypass(TargetTool::Git, &s(&["log", "-n", "10"])));
    assert!(!should_bypass(TargetTool::Git, &s(&["status"])));
    assert!(!should_bypass(TargetTool::Git, &s(&["branch", "-a"])));
    assert!(!should_bypass(TargetTool::Git, &s(&["stash", "list"])));
    assert!(!should_bypass(
        TargetTool::Git,
        &s(&["stash", "show", "-p"])
    ));

    // Mutating, plumbing, and already-short/machine-format flags must bypass.
    assert!(should_bypass(
        TargetTool::Git,
        &s(&["status", "--porcelain"])
    ));
    assert!(should_bypass(
        TargetTool::Git,
        &s(&["status", "--porcelain=v1"])
    ));
    assert!(should_bypass(
        TargetTool::Git,
        &s(&["status", "--porcelain=v2"])
    ));
    assert!(should_bypass(TargetTool::Git, &s(&["status", "-s"])));
    assert!(should_bypass(TargetTool::Git, &s(&["status", "-sb"])));
    assert!(should_bypass(TargetTool::Git, &s(&["status", "-su"])));
    assert!(should_bypass(TargetTool::Git, &s(&["log", "--oneline"])));
    assert!(should_bypass(TargetTool::Git, &s(&["log", "--format=%H"])));
    assert!(should_bypass(TargetTool::Git, &s(&["diff", "--name-only"])));
    assert!(should_bypass(TargetTool::Git, &s(&["diff", "--stat=120"])));
    assert!(!should_bypass(
        TargetTool::Git,
        &s(&["-C", "/tmp/repo", "branch"])
    ));
    assert!(should_bypass(
        TargetTool::Git,
        &s(&["-C", "/tmp/repo", "branch", "-D", "old"])
    ));
    assert!(!should_bypass(
        TargetTool::Git,
        &s(&["branch", "--list", "feat/*"])
    ));
    assert!(!should_bypass(
        TargetTool::Git,
        &s(&["branch", "--merged", "main"])
    ));
    assert!(should_bypass(TargetTool::Git, &s(&["branch", "-D", "old"])));
    assert!(should_bypass(
        TargetTool::Git,
        &s(&["branch", "-f", "main", "HEAD"])
    ));
    assert!(should_bypass(
        TargetTool::Git,
        &s(&["branch", "new-feature"])
    ));
    assert!(should_bypass(TargetTool::Git, &s(&["add", "."])));
    assert!(should_bypass(TargetTool::Git, &s(&["commit", "-m", "msg"])));
    assert!(should_bypass(TargetTool::Git, &s(&["push"])));

    assert_eq!(
        select_pipeline(TargetTool::Git, &s(&["diff"]), b"diff --git a/a b/a\n"),
        Pipeline::Diff
    );
    assert_eq!(
        select_pipeline(TargetTool::Git, &s(&["show", "HEAD"]), b"commit 123\n"),
        Pipeline::Diff
    );
    assert_eq!(
        select_pipeline(TargetTool::Git, &s(&["log", "-p"]), b"commit 123\n"),
        Pipeline::Diff
    );
    assert_eq!(
        select_pipeline(TargetTool::Git, &s(&["log", "-n", "5"]), b"commit 123\n"),
        Pipeline::Git
    );
    assert_eq!(
        select_pipeline(TargetTool::Git, &s(&["status"]), b"On branch main\n"),
        Pipeline::Git
    );
    assert_eq!(
        select_pipeline(TargetTool::Git, &s(&["branch", "-a"]), b"* main\n"),
        Pipeline::List
    );

    assert_eq!(
        rewrite_command("git diff HEAD~1").as_deref(),
        Some("tkr git diff HEAD~1")
    );
    assert_eq!(rewrite_command("git status --porcelain"), None);
    assert_eq!(rewrite_command("git commit -m test"), None);
}

#[test]
fn cli_update_dry_run_detects_installer_cleanly() {
    use std::process::Command;

    let out = Command::new(env!("CARGO_BIN_EXE_tkr"))
        .args(["update", "--dry-run"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("[dry-run] detected "));
}

#[test]
fn hook_cursor_codex_and_rewrite_cli() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let bin = env!("CARGO_BIN_EXE_tkr");

    // Cursor beforeShellExecution rewrite (snake_case updated_input)
    let mut child = Command::new(bin)
        .args(["hook", "cursor"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(br#"{"command":"git status"}"#)
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(val["permission"], "allow");
    let expected_cursor = if cfg!(windows) {
        "tkr --hook git status"
    } else {
        "TOKRIM_HOOK=1 tkr git status"
    };
    assert_eq!(val["updated_input"]["command"], expected_cursor);

    // Cursor pass-through on non-allowlisted command
    let mut child = Command::new(bin)
        .args(["hook", "cursor"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(br#"{"command":"git commit -m hi"}"#)
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(val["permission"], "allow");
    assert!(val.get("updated_input").is_none());

    // Cursor malformed JSON fails open cleanly
    let mut child = Command::new(bin)
        .args(["hook", "cursor"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"not-json")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap().trim(),
        r#"{"permission":"allow"}"#
    );

    // Codex PreToolUse rewrite (`hookSpecificOutput` envelope matching openai/codex output_parser.rs)
    let mut child = Command::new(bin)
        .args(["hook", "codex"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(br#"{"tool_name":"Bash","tool_input":{"command":"cargo test --locked"}}"#)
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(val["hookSpecificOutput"]["hookEventName"], "PreToolUse");
    assert_eq!(val["hookSpecificOutput"]["permissionDecision"], "allow");
    let expected_codex = if cfg!(windows) {
        "tkr --hook cargo test --locked"
    } else {
        "TOKRIM_HOOK=1 tkr cargo test --locked"
    };
    assert_eq!(
        val["hookSpecificOutput"]["updatedInput"]["command"],
        expected_codex
    );

    // Codex pass-through returns empty JSON object
    let mut child = Command::new(bin)
        .args(["hook", "codex"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(br#"{"tool_name":"Bash","tool_input":{"command":"echo hi"}}"#)
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), "{}");

    // `tkr rewrite` for plugin shims (exit 0 when rewritten, exit 1 when unchanged)
    let rw = Command::new(bin)
        .args(["rewrite", "cargo test --locked"])
        .output()
        .unwrap();
    assert!(rw.status.success());
    assert_eq!(
        String::from_utf8(rw.stdout).unwrap().trim(),
        "tkr cargo test --locked"
    );

    let rw_skip = Command::new(bin)
        .args(["rewrite", "git commit -m test"])
        .output()
        .unwrap();
    assert_eq!(rw_skip.status.code(), Some(1));
    assert!(rw_skip.stdout.is_empty());
}

#[test]
fn rewrite_command_handles_safe_and_and_semicolon_chains() {
    use tokrim::hook::rewrite_command;

    assert_eq!(
        rewrite_command("cd web && npm test").as_deref(),
        Some("cd web && tkr npm test")
    );
    assert_eq!(
        rewrite_command("git status && git diff").as_deref(),
        Some("tkr git status && tkr git diff")
    );
    assert_eq!(
        rewrite_command("cargo check; cargo test --locked").as_deref(),
        Some("tkr cargo check; tkr cargo test --locked")
    );
    assert_eq!(
        rewrite_command("git status && git commit -m \"a && b\"").as_deref(),
        Some("tkr git status && git commit -m \"a && b\"")
    );
    assert_eq!(
        rewrite_command("echo \"a; b\" && git status").as_deref(),
        Some("echo \"a; b\" && tkr git status")
    );
    assert_eq!(
        rewrite_command("git status && tkr git diff").as_deref(),
        Some("tkr git status && tkr git diff")
    );

    // No eligible segments changed -> None.
    assert_eq!(rewrite_command("cd web && echo done"), None);
    assert_eq!(rewrite_command("tkr git status && tkr git diff"), None);

    // Harmless `2>&1` fd-merge, safe multi-line commands, and clean sibling segments in chains rewrite.
    assert_eq!(
        rewrite_command("cargo test --locked 2>&1").as_deref(),
        Some("tkr cargo test --locked 2>&1")
    );
    assert_eq!(
        rewrite_command("cargo test --locked && echo ok | cat").as_deref(),
        Some("tkr cargo test --locked && echo ok | cat")
    );
    assert_eq!(
        rewrite_command("git status\ngit diff").as_deref(),
        Some("tkr git status\ntkr git diff")
    );

    // Unsafe operators / control flow / heredocs -> untouched.
    assert_eq!(rewrite_command("cd web && cargo test | tail -n 5"), None);
    assert_eq!(rewrite_command("cd web && cargo test > out.txt"), None);
    assert_eq!(rewrite_command("cargo test || echo failed"), None);
    assert_eq!(rewrite_command("cargo test & echo bg"), None);
    assert_eq!(rewrite_command("cat <<EOF\ngit status\nEOF"), None);
    assert_eq!(rewrite_command("if true; then\ngit status\nfi"), None);
    assert_eq!(rewrite_command("echo \"unclosed && git status"), None);
    assert_eq!(rewrite_command("echo $(git status && git diff)"), None);
    assert_eq!(rewrite_command("(cd web && npm test)"), None);
    assert_eq!(rewrite_command("echo `git status && git diff`"), None);
}

#[test]
fn rg_and_grep_routing_and_bypass() {
    use tokrim::hook::rewrite_command;
    use tokrim::router::{Pipeline, TargetTool, parse_invocation, select_pipeline, should_bypass};

    let (tool, args) = parse_invocation(&s(&["tkr", "rg", "-n", "TargetTool", "src/"])).unwrap();
    assert_eq!(tool, TargetTool::Rg);
    assert!(!should_bypass(tool, &args));
    assert_eq!(
        select_pipeline(tool, &args, b"src/a.rs:1:x\n"),
        Pipeline::Search
    );

    let (tool, args) = parse_invocation(&s(&["tkr", "grep", "-rn", "foo", "src/"])).unwrap();
    assert_eq!(tool, TargetTool::Grep);
    assert!(!should_bypass(tool, &args));
    assert_eq!(
        select_pipeline(tool, &args, b"src/a.rs:1:x\n"),
        Pipeline::Search
    );

    // Value-taking flags whose values contain bypass letters must NOT trigger bypass.
    assert!(!should_bypass(TargetTool::Rg, &s(&["-e", "quiet", "src/"])));
    assert!(!should_bypass(
        TargetTool::Grep,
        &s(&["-g", "*.log", "err"])
    ));
    assert!(!should_bypass(TargetTool::Rg, &s(&["-el", "src/"])));

    // Bypass flags: machine output, count/list/quiet, explicit caps, help/version, heading.
    for bypass_args in [
        &["--help"][..],
        &["--version"],
        &["--json", "foo"],
        &["-q", "foo"],
        &["-c", "foo"],
        &["-rnq", "foo", "src/"],
        &["-o", "foo", "src/"],
        &["-m", "5", "foo"],
        &["-m5", "foo"],
        &["--max-count=5", "foo"],
        &["--heading", "foo"],
    ] {
        assert!(
            should_bypass(TargetTool::Rg, &s(bypass_args)),
            "expected rg bypass for {:?}",
            bypass_args
        );
    }

    // Never compact searches inside tkr's own spill dir.
    let spill_file = tokrim::spill::resolve_spill_dir()
        .join("abc.raw")
        .to_string_lossy()
        .into_owned();
    assert!(should_bypass(TargetTool::Grep, &s(&["error", &spill_file])));
    assert!(should_bypass(
        TargetTool::Rg,
        &s(&["--", "error", &spill_file])
    ));

    // Hook rewriting (single + chained).
    assert_eq!(
        rewrite_command("rg -n TargetTool src/").as_deref(),
        Some("tkr rg -n TargetTool src/")
    );
    assert_eq!(
        rewrite_command("cd src && grep -rn foo .").as_deref(),
        Some("cd src && tkr grep -rn foo .")
    );
    assert_eq!(rewrite_command("rg --json foo src/"), None);
    assert_eq!(rewrite_command("grep -rnq foo src/"), None);
}

#[test]
fn find_ls_and_tree_routing_and_bypass() {
    use tokrim::hook::rewrite_command;
    use tokrim::router::{Pipeline, TargetTool, parse_invocation, select_pipeline, should_bypass};

    let (tool, args) = parse_invocation(&s(&["tkr", "find", ".", "-name", "*.rs"])).unwrap();
    assert_eq!(tool, TargetTool::Find);
    assert!(!should_bypass(tool, &args));
    assert_eq!(
        select_pipeline(tool, &args, b"./src/main.rs\n"),
        Pipeline::Fs
    );

    let (tool, args) = parse_invocation(&s(&["tkr", "ls", "-la"])).unwrap();
    assert_eq!(tool, TargetTool::Ls);
    assert!(!should_bypass(tool, &args));
    assert_eq!(select_pipeline(tool, &args, b"total 0\n"), Pipeline::Fs);

    let (tool, args) = parse_invocation(&s(&["tkr", "tree", "-L", "2"])).unwrap();
    assert_eq!(tool, TargetTool::Tree);
    assert!(!should_bypass(tool, &args));
    assert_eq!(select_pipeline(tool, &args, b".\n"), Pipeline::Fs);

    // Mutating / exec / scripted find forms must ALWAYS bypass.
    for bypass_args in [
        &[".", "-delete"][..],
        &[".", "-exec", "rm", "{}", ";"],
        &[".", "-execdir", "echo", "{}", "+"],
        &[".", "-ok", "rm", "{}", ";"],
        &[".", "-print0"],
        &[".", "-ls"],
        &["--help"],
    ] {
        assert!(
            should_bypass(TargetTool::Find, &s(bypass_args)),
            "expected find bypass for {:?}",
            bypass_args
        );
    }

    // ls scripted / quoting bypasses (recursive `-R` / `-lR` is now compacted).
    assert!(!should_bypass(TargetTool::Ls, &s(&["-lR"])));
    for bypass_args in [
        &["-1"][..],
        &["-d", "src"],
        &["--full-time"],
        &["--quoting-style=escape"],
        &["--help"],
    ] {
        assert!(
            should_bypass(TargetTool::Ls, &s(bypass_args)),
            "expected ls bypass for {:?}",
            bypass_args
        );
    }

    // tree machine output bypasses.
    for bypass_args in [&["-J"][..], &["-X"], &["-H", "."], &["-f"], &["--help"]] {
        assert!(
            should_bypass(TargetTool::Tree, &s(bypass_args)),
            "expected tree bypass for {:?}",
            bypass_args
        );
    }

    assert_eq!(
        rewrite_command("find . -name '*.rs' && ls -la").as_deref(),
        Some("tkr find . -name '*.rs' && tkr ls -la")
    );
    assert_eq!(rewrite_command("find . -name '*.tmp' -delete"), None);
    assert_eq!(
        rewrite_command("tree -L 2").as_deref(),
        Some("tkr tree -L 2")
    );
    assert_eq!(rewrite_command("tree -J"), None);
}

#[test]
fn hook_never_breaks_compound_find_git_or_shell_syntax() {
    use tokrim::hook::rewrite_command;

    // Unlike rtk (which reconstructs find arguments and breaks compound `-o` predicates),
    // tkr forwards all arguments verbatim to the real `find` binary, so read-only `-o` is safe.
    assert_eq!(
        rewrite_command("find . -name '*.rs' -o -name '*.toml'").as_deref(),
        Some("tkr find . -name '*.rs' -o -name '*.toml'")
    );
    assert_eq!(
        rewrite_command("find . \\( -name '*.rs' -o -name '*.md' \\)").as_deref(),
        Some("tkr find . \\( -name '*.rs' -o -name '*.md' \\)")
    );

    // Mutating, exec, formatted, and unsupported shell constructs must never be rewritten.
    for unsafe_cmd in [
        "find . -type f -exec grep foo {} +",
        "find . -name '*.tmp' -delete",
        "find . -type f -printf '%s %p\\n'",
        "git log --format=%H",
        "git status --porcelain",
        "git diff --name-only",
        "docker logs -f app",
        "docker compose logs -f web",
        "curl -sL https://example.com > page.html",
        "python3 -c 'print(1)'",
        "cat <<'EOF'\ngit status\nEOF",
        "diff <(git show HEAD~1:a) <(git show HEAD:a)",
    ] {
        assert_eq!(
            rewrite_command(unsafe_cmd),
            None,
            "must NOT rewrite risky/unsupported command: {unsafe_cmd}"
        );
    }
}

#[test]
fn deep_audit_router_and_redaction_regressions() {
    use tokrim::router::{JsonProfile, Pipeline, TargetTool, select_pipeline, should_bypass};
    use tokrim::transformer::redact::{is_sensitive_filename, redact_secrets_always};

    // kubectl `-o=json` routes to JSON (not List), `-o=yaml` / `-o=name` bypass cleanly.
    assert_eq!(
        select_pipeline(TargetTool::Kubectl, &s(&["get", "pods", "-o=json"]), b"{}"),
        Pipeline::Json(JsonProfile::Kubernetes)
    );
    assert!(should_bypass(
        TargetTool::Kubectl,
        &s(&["get", "pods", "-o=yaml"])
    ));
    assert!(should_bypass(
        TargetTool::Kubectl,
        &s(&["get", "pods", "-o=name"])
    ));

    // Mutating `gh api graphql` with `-X DELETE`, `--input`, or `@file` must stay bypassed.
    assert!(should_bypass(
        TargetTool::Gh,
        &s(&[
            "api",
            "graphql",
            "-X",
            "DELETE",
            "-f",
            "query=query { viewer { login } }"
        ])
    ));
    assert!(should_bypass(
        TargetTool::Gh,
        &s(&[
            "api",
            "graphql",
            "--input",
            "body.json",
            "-f",
            "query=query { viewer { login } }"
        ])
    ));
    assert!(should_bypass(
        TargetTool::Gh,
        &s(&["api", "graphql", "-f", "query=@op.graphql"])
    ));

    // Bracketed log timestamps must not sniff as JSON arrays.
    assert_ne!(
        select_pipeline(
            TargetTool::Curl,
            &s(&[]),
            b"[12:34:56] INFO server started\n"
        ),
        Pipeline::Json(JsonProfile::Generic)
    );

    // Real tokens containing `example` / `dummy` mid-string must still be redacted.
    let sneaky = "ghp_realExampleSecret1234567890abcdef123456";
    assert_eq!(redact_secrets_always(sneaky), "[REDACTED:GITHUB_TOKEN]");
    assert!(is_sensitive_filename(".netrc"));
    assert!(is_sensitive_filename("service-account-prod.json"));
    assert!(
        redact_secrets_always(
            "-----BEGIN PGP PRIVATE KEY BLOCK-----\nabc\n-----END PGP PRIVATE KEY BLOCK-----"
        )
        .contains("[REDACTED:PRIVATE_KEY]")
    );
}
