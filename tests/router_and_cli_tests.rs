use std::fs;
use std::process::Command;
use tokrim::router::{
    JsonProfile, Pipeline, TargetTool, parse_invocation, parse_shim_invocation, select_pipeline,
    should_bypass,
};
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

    let help = Command::new(tkr_bin).arg("--help").output().unwrap();
    assert!(help.status.success());
    let help_out = String::from_utf8_lossy(&help.stdout);
    assert!(
        help_out.contains("Usage:")
            && help_out.contains("tkr <gh|glab|kubectl|docker|git|pytest|cargo|curl|wget>")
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
fn pytest_allowlist_and_bypass_flags() {
    use tokrim::hook::rewrite_command;

    assert!(!should_bypass(TargetTool::Pytest, &s(&["-v"])));
    assert!(!should_bypass(
        TargetTool::Pytest,
        &s(&["tests/", "-k", "auth", "--tb=short"])
    ));
    assert!(should_bypass(TargetTool::Pytest, &s(&["--collect-only"])));
    assert!(should_bypass(TargetTool::Pytest, &s(&["--pdb"])));
    assert!(should_bypass(TargetTool::Pytest, &s(&["-s"])));
    assert!(should_bypass(TargetTool::Pytest, &s(&["--capture=no"])));
    assert!(should_bypass(TargetTool::Pytest, &s(&["--version"])));

    assert_eq!(
        select_pipeline(TargetTool::Pytest, &s(&["-v"]), b"test session starts"),
        Pipeline::Pytest
    );
    assert_eq!(
        rewrite_command("pytest -v tests/").as_deref(),
        Some("tkr pytest -v tests/")
    );
    assert_eq!(rewrite_command("pytest -s tests/"), None);
    assert_eq!(rewrite_command("pytest --collect-only"), None);
}

#[test]
fn cargo_allowlist_bypass_and_hook_rewriting() {
    use tokrim::hook::rewrite_command;

    // Allowlisted read-only/safe subcommands & aliases
    for args in [
        vec!["test"],
        vec!["t", "--locked"],
        vec!["build", "--release"],
        vec!["b"],
        vec!["check", "--all-targets"],
        vec!["c"],
        vec!["clippy", "--", "-D", "warnings"],
        vec!["doc", "--no-deps"],
        vec!["bench"],
        vec!["fmt", "--all", "--", "--check"],
        vec!["fmt", "--check"],
        vec!["+nightly", "check"],
    ] {
        assert!(
            !should_bypass(TargetTool::Cargo, &s(&args)),
            "expected allowlisted: {:?}",
            args
        );
    }

    // Mutating, interactive, machine-readable, and help/version invocations bypass
    for args in [
        vec!["run"],
        vec!["publish"],
        vec!["install", "foo"],
        vec!["add", "serde"],
        vec!["fmt"],
        vec!["clean"],
        vec!["test", "--", "--nocapture"],
        vec!["test", "--", "--list"],
        vec!["build", "--message-format=json"],
        vec!["check", "-q"],
        vec!["--version"],
        vec!["--help"],
    ] {
        assert!(
            should_bypass(TargetTool::Cargo, &s(&args)),
            "expected bypass: {:?}",
            args
        );
    }

    assert_eq!(
        select_pipeline(TargetTool::Cargo, &s(&["test"]), b"running 2 tests"),
        Pipeline::Cargo
    );
    assert_eq!(
        rewrite_command("cargo test --locked").as_deref(),
        Some("tkr cargo test --locked")
    );
    assert_eq!(
        rewrite_command("cargo clippy --all-targets -- -D warnings").as_deref(),
        Some("tkr cargo clippy --all-targets -- -D warnings")
    );
    assert_eq!(rewrite_command("cargo fmt"), None);
    assert_eq!(rewrite_command("cargo run --bin app"), None);
}

#[test]
fn gh_api_mutating_methods_bypass_and_new_read_only_routes() {
    assert!(!should_bypass(
        TargetTool::Gh,
        &s(&["api", "repos/a/b", "-X", "GET"])
    ));
    assert!(should_bypass(
        TargetTool::Gh,
        &s(&["api", "repos/a/b/issues", "-X", "POST"])
    ));
    assert!(should_bypass(
        TargetTool::Gh,
        &s(&["api", "repos/a/b/issues/1", "--method=DELETE"])
    ));
    assert!(should_bypass(
        TargetTool::Gh,
        &s(&["api", "repos/a/b/issues/1", "-XPATCH"])
    ));
    assert!(!should_bypass(TargetTool::Gh, &s(&["pr", "status"])));
    assert!(!should_bypass(
        TargetTool::Gh,
        &s(&["search", "commits", "fix"])
    ));
    assert_eq!(
        select_pipeline(TargetTool::Gh, &s(&["run", "view", "123"]), b"X job1"),
        Pipeline::List
    );
    assert_eq!(
        select_pipeline(
            TargetTool::Gh,
            &s(&["run", "view", "123", "--log"]),
            b"job\tstep\tline"
        ),
        Pipeline::Logs
    );
}

#[test]
fn jstest_allowlists_bypasses_and_hook_rewriting() {
    use tokrim::hook::rewrite_command;

    // Allowlisted invocations
    assert!(!should_bypass(TargetTool::Vitest, &s(&["run"])));
    assert!(!should_bypass(TargetTool::Jest, &s(&["src/auth.test.ts"])));
    assert!(!should_bypass(TargetTool::Bun, &s(&["test"])));
    assert!(!should_bypass(
        TargetTool::Node,
        &s(&["--test", "test/app.test.mjs"])
    ));

    // Bypassed invocations (watch/ui/json/non-test subcommands)
    assert!(should_bypass(TargetTool::Vitest, &s(&["--watch"])));
    assert!(should_bypass(TargetTool::Vitest, &s(&["--ui"])));
    assert!(should_bypass(TargetTool::Vitest, &s(&["--reporter=json"])));
    assert!(should_bypass(TargetTool::Jest, &s(&["--watchAll"])));
    assert!(should_bypass(TargetTool::Jest, &s(&["--json"])));
    assert!(!should_bypass(TargetTool::Bun, &s(&["install"])));
    assert!(should_bypass(TargetTool::Bun, &s(&["run", "dev"])));
    assert!(should_bypass(TargetTool::Bun, &s(&["test", "--watch"])));
    assert!(should_bypass(TargetTool::Node, &s(&["app.js"])));
    assert!(should_bypass(
        TargetTool::Node,
        &s(&["--test", "--watch", "a.test.mjs"])
    ));
    assert!(should_bypass(
        TargetTool::Node,
        &s(&["--test", "--test-reporter=tap", "a.test.mjs"])
    ));

    assert_eq!(
        select_pipeline(TargetTool::Bun, &s(&["test"]), b"bun test v1.3.14"),
        Pipeline::JsTest
    );
    assert_eq!(
        select_pipeline(TargetTool::Node, &s(&["--test"]), b"tests 1"),
        Pipeline::JsTest
    );
    assert_eq!(
        rewrite_command("bun test tests/").as_deref(),
        Some("tkr bun test tests/")
    );
    assert_eq!(
        rewrite_command("node --test test/a.test.mjs").as_deref(),
        Some("tkr node --test test/a.test.mjs")
    );
    assert_eq!(
        rewrite_command("bun install").as_deref(),
        Some("tkr bun install")
    );
    assert_eq!(rewrite_command("node script.js"), None);
}

#[test]
fn jsdiag_allowlists_bypasses_and_hook_rewriting() {
    use tokrim::hook::rewrite_command;

    // Allowlisted read-only diagnostic commands
    assert!(!should_bypass(TargetTool::Tsc, &s(&["--noEmit"])));
    assert!(!should_bypass(TargetTool::Eslint, &s(&["src/"])));
    assert!(!should_bypass(TargetTool::Biome, &s(&["check", "src/"])));
    assert!(!should_bypass(TargetTool::Biome, &s(&["lint", "."])));
    assert!(!should_bypass(TargetTool::Prettier, &s(&["--check", "."])));
    assert!(!should_bypass(TargetTool::Prettier, &s(&["-c", "src/"])));

    // Bypassed mutating, watch, and machine-readable flags
    assert!(should_bypass(TargetTool::Tsc, &s(&["--watch"])));
    assert!(should_bypass(TargetTool::Tsc, &s(&["--showConfig"])));
    assert!(should_bypass(TargetTool::Eslint, &s(&["--fix", "src/"])));
    assert!(should_bypass(
        TargetTool::Eslint,
        &s(&["--format", "json", "src/"])
    ));
    assert!(should_bypass(
        TargetTool::Biome,
        &s(&["check", "--write", "src/"])
    ));
    assert!(!should_bypass(TargetTool::Biome, &s(&["ci", "."])));
    assert!(should_bypass(TargetTool::Prettier, &s(&["--write", "."])));
    assert!(should_bypass(TargetTool::Prettier, &s(&["src/app.ts"])));

    assert_eq!(
        select_pipeline(TargetTool::Tsc, &s(&["--noEmit"]), b"error TS2322"),
        Pipeline::JsDiag
    );
    assert_eq!(
        rewrite_command("tsc --noEmit").as_deref(),
        Some("tkr tsc --noEmit")
    );
    assert_eq!(
        rewrite_command("biome check src/").as_deref(),
        Some("tkr biome check src/")
    );
    assert_eq!(
        rewrite_command("prettier --check .").as_deref(),
        Some("tkr prettier --check .")
    );
    assert_eq!(rewrite_command("eslint --fix src/"), None);
    assert_eq!(rewrite_command("prettier --write ."), None);
}

#[test]
fn jspkg_and_bundler_allowlists_bypasses_and_hooks() {
    use tokrim::hook::rewrite_command;

    // Allowlisted runners, package ops, and bundlers
    assert!(!should_bypass(TargetTool::Npm, &s(&["test"])));
    assert!(!should_bypass(TargetTool::Npm, &s(&["run", "build"])));
    assert!(!should_bypass(TargetTool::Npm, &s(&["audit"])));
    assert!(!should_bypass(TargetTool::Npm, &s(&["outdated"])));
    assert!(!should_bypass(
        TargetTool::Npm,
        &s(&["install", "--dry-run"])
    ));
    assert!(!should_bypass(TargetTool::Npx, &s(&["tsc", "--noEmit"])));
    assert!(!should_bypass(TargetTool::Npx, &s(&["vite", "build"])));
    assert!(!should_bypass(TargetTool::Pnpm, &s(&["lint"])));
    assert!(!should_bypass(TargetTool::Pnpm, &s(&["run", "typecheck"])));
    assert!(!should_bypass(
        TargetTool::Pnpm,
        &s(&["exec", "eslint", "src/"])
    ));
    assert!(!should_bypass(TargetTool::Yarn, &s(&["test"])));
    assert!(!should_bypass(TargetTool::Yarn, &s(&["audit"])));
    assert!(!should_bypass(TargetTool::Bun, &s(&["run", "build"])));
    assert!(!should_bypass(TargetTool::Bun, &s(&["outdated"])));
    assert!(!should_bypass(TargetTool::Vite, &s(&["build"])));
    assert!(!should_bypass(
        TargetTool::Esbuild,
        &s(&["src/main.ts", "--bundle", "--outdir=dist"])
    ));
    assert!(!should_bypass(TargetTool::Next, &s(&["build"])));

    // Bypassed dev servers, watches, JSON, mutators, unknown npx tools
    assert!(should_bypass(TargetTool::Npm, &s(&["run", "dev"])));
    assert!(should_bypass(TargetTool::Npm, &s(&["run", "start"])));
    assert!(should_bypass(TargetTool::Npm, &s(&["audit", "--json"])));
    assert!(should_bypass(TargetTool::Npm, &s(&["publish"])));
    assert!(should_bypass(TargetTool::Npx, &s(&["create-next-app"])));
    assert!(should_bypass(
        TargetTool::Npx,
        &s(&["eslint", "--fix", "."])
    ));
    assert!(should_bypass(TargetTool::Pnpm, &s(&["run", "dev"])));
    assert!(should_bypass(TargetTool::Yarn, &s(&["run", "dev"])));
    assert!(should_bypass(TargetTool::Bun, &s(&["run", "dev"])));
    assert!(should_bypass(TargetTool::Vite, &s(&["dev"])));
    assert!(should_bypass(TargetTool::Vite, &s(&["build", "--watch"])));
    assert!(should_bypass(TargetTool::Esbuild, &s(&["--watch"])));
    assert!(should_bypass(TargetTool::Next, &s(&["dev"])));
    assert!(should_bypass(TargetTool::Next, &s(&["start"])));

    // Pipeline routing
    assert_eq!(
        select_pipeline(TargetTool::Npm, &s(&["test"]), b"tests 1"),
        Pipeline::JsPkg
    );
    assert_eq!(
        select_pipeline(TargetTool::Bun, &s(&["test"]), b"bun test v1.3"),
        Pipeline::JsTest
    );
    assert_eq!(
        select_pipeline(TargetTool::Bun, &s(&["run", "build"]), b"dist/a.js 10kb"),
        Pipeline::JsPkg
    );
    assert_eq!(rewrite_command("npm test").as_deref(), Some("tkr npm test"));
    assert_eq!(
        rewrite_command("npx tsc --noEmit").as_deref(),
        Some("tkr npx tsc --noEmit")
    );
    assert_eq!(rewrite_command("npm run dev"), None);
    assert_eq!(rewrite_command("vite dev"), None);
}
