use crate::common::{fixture, s};
use tokrim::router::JsonProfile;
use tokrim::transformer::html::HtmlTransformer;
use tokrim::transformer::json::JsonTransformer;
use tokrim::transformer::{TransformContext, Transformer};

#[test]
fn json_compacts_github_api_and_embedded_markdown_body() {
    let raw = fixture("gh_api_pr.json");
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["api", "repos/org/dens/pulls/42"]),
    };
    let res = JsonTransformer {
        profile: JsonProfile::GitHub,
    }
    .transform(&raw, &ctx);
    let out = String::from_utf8(res.output).expect("valid utf8");

    assert!(res.compacted);
    let parsed: serde_json::Value = serde_json::from_str(&out).expect("must emit valid JSON");
    // Semantic fields preserved
    assert_eq!(parsed["number"], 42);
    assert_eq!(parsed["title"], "feat: add html compactor");
    assert_eq!(parsed["user"]["login"], "octocat");
    assert_eq!(parsed["html_url"], "https://github.com/org/dens/pull/42");
    // Nulls, empties, and GitHub hypermedia bloat stripped
    assert!(parsed.get("milestone").is_none());
    assert!(parsed.get("assignees").is_none());
    assert!(parsed.get("node_id").is_none());
    assert!(parsed["user"].get("followers_url").is_none());
    assert!(parsed.get("statuses_url").is_none());
    // Embedded markdown body also compacted
    let body = parsed["body"].as_str().expect("body string");
    assert!(body.contains("Adds fast HTML compaction."));
    assert!(!body.contains("bot: telemetry"));
    assert!(!body.contains("PHN2Zz4"));
    assert!(
        out.len() * 100 <= raw.len() * 50,
        "expected >=50% reduction, got {} -> {}",
        raw.len(),
        out.len()
    );
}

#[test]
fn json_compacts_http_search_api_cleanly() {
    let raw = fixture("curl_search_api.json");
    let ctx = TransformContext {
        tool: "curl",
        args: &s(&["-s", "https://api.search.example/v1"]),
    };
    let res = JsonTransformer {
        profile: JsonProfile::Generic,
    }
    .transform(&raw, &ctx);
    let out = String::from_utf8(res.output).expect("valid utf8");

    assert!(res.compacted);
    let parsed: serde_json::Value = serde_json::from_str(&out).expect("valid JSON");
    assert_eq!(parsed["results"].as_array().unwrap().len(), 2);
    assert!(parsed.get("next_page_token").is_none());
    assert!(parsed.get("warnings").is_none());
    assert!(parsed.get("meta").is_none());
    assert_eq!(parsed["results"][0]["title"], "memchr - Rust");
}

#[test]
fn html_extracts_main_content_and_preserves_code_blocks() {
    let raw = fixture("curl_search.html");
    let ctx = TransformContext {
        tool: "curl",
        args: &s(&["-s", "https://docs.rs/memchr"]),
    };
    let res = HtmlTransformer.transform(&raw, &ctx);
    let out = String::from_utf8(res.output).expect("valid utf8");

    assert!(res.compacted);
    // Chrome, scripts, styles, footer stripped
    assert!(!out.contains("__NEXT_DATA__"));
    assert!(!out.contains(".nav { display: flex"));
    assert!(!out.contains("Pricing"));
    assert!(!out.contains("Copyright 2026 Example Corp"));
    // Main content converted to clean markdown
    assert!(out.contains("# memchr — Fast Byte Search"));
    assert!(out.contains("searching bytes & substrings."));
    assert!(out.contains("- Zero-allocation slice scanning"));
    assert!(out.contains("[official documentation](https://docs.rs/memchr)"));
    // Code block preserved and entities decoded
    assert!(out.contains("let pos = memchr::memchr(b'x', haystack); // Option<usize>"));
    assert!(
        out.len() * 100 <= raw.len() * 55,
        "expected >=45% reduction, got {} -> {}",
        raw.len(),
        out.len()
    );
}

#[test]
fn html_handles_multibyte_utf8_inside_skipped_subtrees_without_panicking() {
    // Regression test for panic on `\u{a0}` inside `<nav>`/`<svg>`/`<script>` when skipping.
    let html = "<!DOCTYPE html><html><body><nav>Menu\u{a0}Item</nav><main><p>Real content here for testing.</p></main></body></html>";
    let ctx = TransformContext {
        tool: "curl",
        args: &s(&["-s", "https://github.com/asyncapi/generator"]),
    };
    let res = HtmlTransformer.transform(html.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(out.contains("Real content here for testing."));
    assert!(!out.contains("Menu"));
}

#[test]
fn json_preserves_ssh_url_and_git_url_for_github_repos() {
    let raw = br#"{
        "name": "dens",
        "html_url": "https://github.com/org/dens",
        "ssh_url": "git@github.com:org/dens.git",
        "git_url": "git://github.com/org/dens.git",
        "followers_url": "https://api.github.com/users/org/followers"
    }"#;
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["api", "repos/org/dens"]),
    };
    let res = JsonTransformer {
        profile: JsonProfile::GitHub,
    }
    .transform(raw, &ctx);
    let parsed: serde_json::Value = serde_json::from_slice(&res.output).unwrap();
    assert_eq!(parsed["ssh_url"], "git@github.com:org/dens.git");
    assert_eq!(parsed["git_url"], "git://github.com/org/dens.git");
    assert!(parsed.get("followers_url").is_none());
}

#[test]
fn html_handles_less_than_inside_script_and_ignores_data_href() {
    let html = "<!DOCTYPE html><html><head><script>if (a < b && c < d) { console.log(1); }</script></head><body><main><p>Read the <a data-href=\"https://wrong.example\" href=\"https://docs.rs/memchr\">official docs</a> carefully.</p></main></body></html>";
    let ctx = TransformContext {
        tool: "curl",
        args: &s(&["-s", "https://docs.rs/memchr"]),
    };
    let res = HtmlTransformer.transform(html.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(out.contains("[official docs](https://docs.rs/memchr)"));
    assert!(!out.contains("wrong.example"));
    assert!(!out.contains("console.log"));
}

#[test]
fn json_cap_preserves_valid_json_above_budget_and_handles_nested_arrays() {
    use serde_json::{Value, json};
    use tokrim::transformer::json::cap_json_value;

    let items: Vec<Value> = (0..300)
        .map(|i| json!({"id": i, "num": format!("0.1.{}", i), "yanked": false}))
        .collect();
    let mut val = json!([
        {"meta": "small"},
        {"crate": {"id": "serde_json"}, "versions": items}
    ]);

    let out = cap_json_value(&mut val, 2048).unwrap();
    assert!(out.len() <= 2048);
    let parsed: Value = serde_json::from_slice(&out).expect("capped JSON must remain valid");
    assert_eq!(parsed[1]["crate"]["id"], "serde_json");
    assert!(parsed[1]["versions"].as_array().unwrap().len() < 300);

    let obj_items: Vec<Value> = (0..200).map(|i| json!({"id": i, "name": "item"})).collect();
    let mut obj_val = json!({"crate": "serde_json", "versions": obj_items});
    let obj_out = cap_json_value(&mut obj_val, 1024).unwrap();
    assert!(obj_out.len() <= 1024);
    let obj_parsed: Value = serde_json::from_slice(&obj_out).unwrap();
    assert_eq!(obj_parsed["_tkr_truncated"], json!(true));
}

#[test]
fn html_preserves_tables_code_langs_entities_and_spa_metadata() {
    use tokrim::transformer::html::HtmlTransformer;

    let html = r#"
    <html><body><main>
      <h1>Docs &mdash; Guide &#x2192; v2</h1>
      <pre><code class="language-rust">fn main() {}</code></pre>
      <table>
        <tr><th>Flag</th><th>Meaning</th></tr>
        <tr><td><code>-c</code></td><td>Show comments</td></tr>
      </table>
    </main></body></html>"#;
    let ctx = TransformContext {
        tool: "curl",
        args: &s(&["-sL", "https://example.com"]),
    };
    let res = HtmlTransformer.transform(html.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(out.contains("# Docs — Guide → v2"));
    assert!(out.contains("```rust\nfn main() {}\n```"));
    assert!(out.contains("| Flag | Meaning |\n| --- | --- |\n| `-c` | Show comments |"));

    let spa_html = r#"<html><head>
      <title>My SPA App &ndash; Dashboard</title>
      <meta name="description" content="Fast analytics for teams &amp; devs">
    </head><body><div id="root"></div></body></html>"#;
    let spa_res = HtmlTransformer.transform(spa_html.as_bytes(), &ctx);
    let spa_out = String::from_utf8(spa_res.output).unwrap();
    assert!(spa_out.contains("# My SPA App – Dashboard"));
    assert!(spa_out.contains("Fast analytics for teams & devs"));
}

#[test]
fn json_github_strips_links_and_compacts_embedded_pr_repos() {
    use serde_json::json;

    let raw = serde_json::to_vec(&json!({
        "number": 2356,
        "title": "fix: handle edge case",
        "html_url": "https://github.com/org/repo/pull/2356",
        "_links": {
            "self": {"href": "https://api.github.com/repos/org/repo/pulls/2356"},
            "html": {"href": "https://github.com/org/repo/pull/2356"}
        },
        "base": {
            "ref": "main",
            "sha": "abc123",
            "repo": {
                "id": 1,
                "full_name": "org/repo",
                "html_url": "https://github.com/org/repo",
                "default_branch": "main",
                "description": "Long duplicated repo description",
                "topics": ["rust", "cli"],
                "license": {"key": "mit", "name": "MIT License"}
            }
        },
        "head": {
            "ref": "fix/edge-case",
            "sha": "def456",
            "repo": {
                "id": 2,
                "full_name": "fork/repo",
                "html_url": "https://github.com/fork/repo",
                "fork": true,
                "description": "Long duplicated fork description",
                "topics": ["rust", "cli"]
            }
        }
    }))
    .unwrap();

    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["api", "repos/org/repo/pulls/2356"]),
    };
    let res = JsonTransformer {
        profile: JsonProfile::GitHub,
    }
    .transform(&raw, &ctx);
    assert!(res.compacted);

    let parsed: serde_json::Value = serde_json::from_slice(&res.output).unwrap();
    assert!(parsed.get("_links").is_none());
    assert_eq!(parsed["base"]["ref"], "main");
    assert_eq!(parsed["base"]["repo"]["full_name"], "org/repo");
    assert!(parsed["base"]["repo"].get("topics").is_none());
    assert!(parsed["base"]["repo"].get("license").is_none());
    assert_eq!(parsed["head"]["repo"]["full_name"], "fork/repo");
    assert_eq!(parsed["head"]["repo"]["fork"], true);
    assert!(parsed["head"]["repo"].get("description").is_none());
}

#[test]
fn json_gitlab_compacts_description_and_strips_boilerplate() {
    use serde_json::json;

    let raw = serde_json::to_vec(&json!({
        "iid": 4562,
        "title": "fix: artifact auth",
        "source_branch": "fix/auth",
        "target_branch": "main",
        "web_url": "https://gitlab.com/gitlab-org/cli/-/merge_requests/4562",
        "references": { "short": "!4562", "relative": "!4562", "full": "gitlab-org/cli!4562" },
        "upvotes": 0,
        "downvotes": 0,
        "user_notes_count": 0,
        "has_conflicts": false,
        "draft": false,
        "description": "<!-- bot-meta -->\n<details>\n<summary>Details</summary>\nFixed token refresh.\n</details>\n",
        "author": {
            "id": 99,
            "username": "dev",
            "bot": false,
            "avatar_url": "https://secure.gravatar.com/avatar/abc",
            "gravatar_id": "abc"
        },
        "_links": {
            "self": "https://gitlab.com/api/v4/projects/1/merge_requests/4562"
        },
        "time_stats": {
            "time_estimate": 0,
            "total_time_spent": 0,
            "human_time_estimate": null,
            "human_total_time_spent": null
        }
    }))
    .unwrap();

    let ctx = TransformContext {
        tool: "glab",
        args: &s(&["api", "projects/1/merge_requests/4562"]),
    };
    let res = JsonTransformer {
        profile: JsonProfile::GitLab,
    }
    .transform(&raw, &ctx);
    assert!(res.compacted);

    let parsed: serde_json::Value = serde_json::from_slice(&res.output).unwrap();
    assert!(parsed.get("_links").is_none());
    assert!(parsed.get("time_stats").is_none());
    assert!(parsed.get("references").is_none());
    assert!(parsed.get("upvotes").is_none());
    assert!(parsed.get("downvotes").is_none());
    assert!(parsed.get("has_conflicts").is_none());
    assert!(parsed["author"].get("avatar_url").is_none());
    assert!(parsed["author"].get("gravatar_id").is_none());
    assert!(parsed["author"].get("bot").is_none());
    assert_eq!(parsed["iid"], 4562);
    assert_eq!(parsed["source_branch"], "fix/auth");
    assert_eq!(
        parsed["web_url"],
        "https://gitlab.com/gitlab-org/cli/-/merge_requests/4562"
    );
    let desc = parsed["description"].as_str().unwrap();
    assert!(!desc.contains("<!-- bot-meta -->"));
    assert!(desc.contains("### Details"));
    assert!(desc.contains("Fixed token refresh."));
}

#[test]
fn json_gitlab_slims_reviewer_arrays_and_keeps_true_flags() {
    use serde_json::json;

    let raw = serde_json::to_vec(&json!({
        "id": 77,
        "name": "tokrim-gl",
        "issues_access_level": "enabled",
        "wiki_access_level": "disabled",
        "container_registry_access_level": "enabled",
        "readme_url": "https://gitlab.com/org/proj/-/blob/main/README.md",
        "archived": true,
        "allow_failure": true,
        "should_remove_source_branch": false,
        "force_remove_source_branch": false,
        "system": false,
        "resolved": false,
        "confidential": false,
        "reviewers": [
            { "id": 1, "username": "alice", "name": "Alice", "avatar_url": "https://x/a.png", "state": "active", "web_url": "https://x/alice" }
        ],
        "approved_by": [
            { "user": { "id": 2, "username": "bob", "name": "Bob", "avatar_url": "https://x/b.png", "web_url": "https://x/bob" } }
        ]
    }))
    .unwrap();

    let ctx = TransformContext {
        tool: "glab",
        args: &s(&["api", "projects/77"]),
    };
    let res = JsonTransformer {
        profile: JsonProfile::GitLab,
    }
    .transform(&raw, &ctx);
    assert!(res.compacted);

    let parsed: serde_json::Value = serde_json::from_slice(&res.output).unwrap();
    // Noise keys and default-false boilerplate stripped
    assert!(parsed.get("issues_access_level").is_none());
    assert!(parsed.get("wiki_access_level").is_none());
    assert!(parsed.get("container_registry_access_level").is_none());
    assert!(parsed.get("readme_url").is_none());
    assert!(parsed.get("should_remove_source_branch").is_none());
    assert!(parsed.get("force_remove_source_branch").is_none());
    assert!(parsed.get("system").is_none());
    assert!(parsed.get("resolved").is_none());
    assert!(parsed.get("confidential").is_none());
    // Meaningful `true` flags preserved!
    assert_eq!(parsed["archived"], true);
    assert_eq!(parsed["allow_failure"], true);
    // Reviewer and nested approved_by user objects slimmed cleanly
    assert_eq!(
        parsed["reviewers"],
        json!([{ "username": "alice", "name": "Alice" }])
    );
    assert_eq!(
        parsed["approved_by"],
        json!([{ "user": { "username": "bob", "name": "Bob" } }])
    );
}

#[test]
fn json_kubernetes_strips_managed_fields_and_last_applied_annotation() {
    use serde_json::json;

    let raw = serde_json::to_vec(&json!({
        "apiVersion": "v1",
        "kind": "Pod",
        "metadata": {
            "name": "web-0",
            "namespace": "prod",
            "uid": "1234-5678",
            "resourceVersion": "99999",
            "generation": 2,
            "labels": {"app": "web"},
            "annotations": {
                "kubectl.kubernetes.io/last-applied-configuration": "{\"huge\":\"manifest\"}",
                "prometheus.io/scrape": "true"
            },
            "managedFields": [
                {"manager": "kubectl-client-side-apply", "operation": "Update", "fieldsV1": {"a": 1}}
            ]
        },
        "status": {
            "phase": "Running"
        }
    }))
    .unwrap();

    let ctx = TransformContext {
        tool: "kubectl",
        args: &s(&["get", "pod", "web-0", "-o", "json"]),
    };
    let res = JsonTransformer {
        profile: JsonProfile::Kubernetes,
    }
    .transform(&raw, &ctx);
    assert!(res.compacted);

    let parsed: serde_json::Value = serde_json::from_slice(&res.output).unwrap();
    assert_eq!(parsed["metadata"]["name"], "web-0");
    assert_eq!(parsed["metadata"]["namespace"], "prod");
    assert_eq!(parsed["metadata"]["labels"]["app"], "web");
    assert_eq!(
        parsed["metadata"]["annotations"]["prometheus.io/scrape"],
        "true"
    );
    assert!(
        parsed["metadata"]["annotations"]
            .get("kubectl.kubernetes.io/last-applied-configuration")
            .is_none()
    );
    assert!(parsed["metadata"].get("managedFields").is_none());
    assert!(parsed["metadata"].get("uid").is_none());
    assert!(parsed["metadata"].get("resourceVersion").is_none());
    assert_eq!(parsed["status"]["phase"], "Running");
}

#[test]
fn html_strips_rustdoc_section_anchor_glyphs() {
    use tokrim::transformer::html::HtmlTransformer;

    let html = r##"<html><body><main>
      <h2>Struct Foo <a href="#struct-foo">§</a></h2>
      <p>See <a href="https://docs.rs">docs.rs</a> for details.</p>
    </main></body></html>"##;
    let ctx = TransformContext {
        tool: "curl",
        args: &s(&["-sL", "https://docs.rs"]),
    };
    let res = HtmlTransformer.transform(html.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(!out.contains("[§]"));
    assert!(out.contains("[docs.rs](https://docs.rs)"));
}

#[test]
fn html_strips_fragment_urls_wiki_edit_and_citation_links() {
    use tokrim::transformer::html::HtmlTransformer;

    let html = r##"<html><body><main>
      <h2>Overview <a href="#overview">#</a> <a href="/w/index.php?title=Rust&action=edit">edit</a></h2>
      <p>Fast systems language<a href="#cite_note-1">[1]</a> with <a href="#safety">memory safety</a>.</p>
      <p>Repo: <a href="https://github.com/rust-lang/rust">rust-lang/rust</a></p>
    </main></body></html>"##;
    let ctx = TransformContext {
        tool: "curl",
        args: &s(&["-sL", "https://en.wikipedia.org/wiki/Rust"]),
    };
    let res = HtmlTransformer.transform(html.as_bytes(), &ctx);
    let out = String::from_utf8(res.output).unwrap();
    assert!(!out.contains("[#]"));
    assert!(!out.contains("[edit]"));
    assert!(!out.contains("cite_note-1"));
    assert!(!out.contains("(#safety)"));
    assert!(out.contains("memory safety"));
    assert!(out.contains("[rust-lang/rust](https://github.com/rust-lang/rust)"));
}

#[test]
fn json_docker_inspect_strips_graphdriver_and_zero_defaults_while_keeping_exit_code() {
    use serde_json::json;

    let raw = serde_json::to_vec(&json!([{
        "Id": "abc123",
        "Name": "/api",
        "GraphDriver": {
            "Data": { "LowerDir": "/var/lib/docker/overlay2/very/long/layer/chain" },
            "Name": "overlay2"
        },
        "RestartCount": 0,
        "State": {
            "Status": "exited",
            "Running": false,
            "Paused": false,
            "Restarting": false,
            "OOMKilled": false,
            "Dead": false,
            "Pid": 0,
            "ExitCode": 137,
            "Error": "out of memory"
        },
        "HostConfig": {
            "Memory": 0,
            "CpuShares": 0,
            "Privileged": false
        },
        "Config": {
            "Image": "ghcr.io/org/api:latest",
            "Tty": false,
            "AttachStdout": false
        }
    }]))
    .unwrap();

    let ctx = TransformContext {
        tool: "docker",
        args: &s(&["inspect", "api"]),
    };
    let res = JsonTransformer {
        profile: JsonProfile::Docker,
    }
    .transform(&raw, &ctx);
    assert!(res.compacted);

    let parsed: serde_json::Value = serde_json::from_slice(&res.output).unwrap();
    let obj = &parsed[0];
    assert!(obj.get("GraphDriver").is_none());
    assert!(obj.get("RestartCount").is_none());
    assert!(obj["State"].get("OOMKilled").is_none());
    assert!(obj.get("HostConfig").is_none());
    assert_eq!(obj["State"]["ExitCode"], 137);
    assert_eq!(obj["State"]["Error"], "out of memory");
    assert_eq!(obj["Config"]["Image"], "ghcr.io/org/api:latest");

    // Verify `docker info --format json` strips `Runtimes.*.status` OCI spec dump while keeping `path`.
    let info_raw = serde_json::to_vec(&json!({
        "ServerVersion": "29.10.1",
        "Runtimes": {
            "io.containerd.runc.v2": {
                "path": "runc",
                "status": {
                    "org.opencontainers.runtime-spec.features": "{\"mountOptions\":[\"async\",\"atime\"]}"
                }
            }
        }
    }))
    .unwrap();
    let info_ctx = TransformContext {
        tool: "docker",
        args: &s(&["info", "--format", "json"]),
    };
    let info_res = JsonTransformer {
        profile: JsonProfile::Docker,
    }
    .transform(&info_raw, &info_ctx);
    let info_parsed: serde_json::Value = serde_json::from_slice(&info_res.output).unwrap();
    assert_eq!(
        info_parsed["Runtimes"]["io.containerd.runc.v2"]["path"],
        "runc"
    );
    assert!(
        info_parsed["Runtimes"]["io.containerd.runc.v2"]
            .get("status")
            .is_none()
    );
}

#[test]
fn github_json_drops_zero_reactions_permissions_and_default_user_type() {
    let raw = serde_json::json!({
        "number": 42,
        "title": "Fix parser",
        "user": { "login": "octocat", "type": "User", "site_admin": false },
        "permissions": { "admin": false, "push": false, "pull": true },
        "performed_via_github_app": { "id": 12345 },
        "reactions": { "total_count": 0, "+1": 0, "-1": 0 },
        "reactionGroups": [
            { "content": "THUMBS_UP", "users": { "totalCount": 0 } },
            { "content": "HEART", "users": { "totalCount": 0 } }
        ]
    });
    let ctx = TransformContext {
        tool: "gh",
        args: &s(&["pr", "view", "42", "--json", "number,title"]),
    };
    let res = JsonTransformer {
        profile: JsonProfile::GitHub,
    }
    .transform(&serde_json::to_vec(&raw).unwrap(), &ctx);
    let parsed: serde_json::Value = serde_json::from_slice(&res.output).unwrap();
    assert_eq!(parsed["number"], 42);
    assert_eq!(parsed["user"]["login"], "octocat");
    assert!(parsed["user"].get("type").is_none());
    assert!(parsed["user"].get("site_admin").is_none());
    assert!(parsed.get("permissions").is_none());
    assert!(parsed.get("performed_via_github_app").is_none());
    assert!(parsed.get("reactions").is_none());
    assert!(parsed.get("reactionGroups").is_none());
}

#[test]
fn html_pre_strips_highlight_spans_and_handles_redirects() {
    use tokrim::transformer::html::HtmlTransformer;

    let raw = "HTTP/1.1 301 Moved Permanently\r\nLocation: https://docs.rs/x\r\n\r\n\
               HTTP/2 200 OK\r\nContent-Type: text/html\r\n\r\n\
               <html><body><main>\
               <p>Hello world documentation page with enough length for main selection.</p>\
               <pre><code class=\"language-rust\"><span class=\"kw\">fn</span> foo() -&gt; Vec&lt;String&gt; {}</code></pre>\
               </main></body></html>";
    let res = HtmlTransformer.transform(
        raw.as_bytes(),
        &TransformContext {
            tool: "curl",
            args: &s(&["-iL", "https://docs.rs/x"]),
        },
    );
    let out = String::from_utf8(res.output).unwrap();
    assert!(out.starts_with("HTTP/2 200 OK"), "got: {out}");
    assert!(!out.contains("<span"), "got: {out}");
    assert!(out.contains("fn foo() -> Vec<String> {}"), "got: {out}");
}

#[test]
fn json_strips_http_headers_from_curl_i_and_il() {
    let raw = b"HTTP/1.1 301 Moved\r\nLocation: /v2\r\n\r\n\
                HTTP/2 200 OK\nContent-Type: application/json\n\n\
                {\"id\": 1, \"empty\": null, \"name\": \"tokrim\"}";
    let res = JsonTransformer {
        profile: JsonProfile::Generic,
    }
    .transform(
        raw,
        &TransformContext {
            tool: "curl",
            args: &s(&["-iL", "https://api.example.com/v1"]),
        },
    );
    assert!(res.compacted);
    let parsed: serde_json::Value = serde_json::from_slice(&res.output).unwrap();
    assert_eq!(parsed["name"], "tokrim");
    assert!(parsed.get("empty").is_none());
}

#[test]
fn json_github_paginates_and_prunes_redundant_url_and_graphql_defaults() {
    let raw = br#"[{"id":1,"url":"https://api.github.com/repos/a/b/issues/1","html_url":"https://github.com/a/b/issues/1","includesCreatedEdit":false,"isMinimized":false,"viewerDidAuthor":false,"authorAssociation":"NONE"}][{"id":2,"html_url":"https://github.com/a/b/issues/2","isBot":false}]"#;
    let res = JsonTransformer {
        profile: JsonProfile::GitHub,
    }
    .transform(
        raw,
        &TransformContext {
            tool: "gh",
            args: &s(&["api", "--paginate", "repos/a/b/issues"]),
        },
    );
    assert!(res.compacted);
    let parsed: serde_json::Value = serde_json::from_slice(&res.output).unwrap();
    let arr = parsed.as_array().unwrap();
    assert_eq!(arr.len(), 2);
    assert!(arr[0].get("url").is_none());
    assert_eq!(arr[0]["html_url"], "https://github.com/a/b/issues/1");
    assert!(arr[0].get("includesCreatedEdit").is_none());
    assert!(arr[0].get("isMinimized").is_none());
    assert!(arr[0].get("viewerDidAuthor").is_none());
    assert!(arr[0].get("authorAssociation").is_none());
    assert!(arr[1].get("isBot").is_none());
}

#[test]
fn json_cap_trims_heaviest_array_by_bytes_and_reports_paths() {
    use serde_json::{Value, json};
    use tokrim::transformer::json::cap_json_value_with_report;

    // `small_tags` has more elements (6), while `heavy_blobs` dominates byte size (3 elements).
    let mut val = json!({
        "small_tags": ["a", "b", "c", "d", "e", "f"],
        "heavy_blobs": [
            "x".repeat(800),
            "y".repeat(800),
            "z".repeat(800)
        ]
    });

    let report = cap_json_value_with_report(&mut val, 1200).unwrap();
    assert!(report.output.len() <= 1200);
    let parsed: Value = serde_json::from_slice(&report.output).unwrap();
    assert_eq!(parsed["small_tags"].as_array().unwrap().len(), 6);
    assert_eq!(parsed["heavy_blobs"].as_array().unwrap().len(), 1);
    assert_eq!(parsed["_tkr_truncated"], json!(true));
    let summary = report.format_summary().expect("must report truncation");
    assert_eq!(summary, "truncated .heavy_blobs 3->1");

    // 1. Small wrapper array holding a large multi-element inner array trims `.versions`.
    let versions: Vec<Value> = (0..100).map(|i| json!({"v": format!("0.1.{i}")})).collect();
    let mut wrapper = json!([{"meta": "a"}, {"versions": versions}]);
    let w_report = cap_json_value_with_report(&mut wrapper, 512).unwrap();
    assert!(w_report.output.len() <= 512);
    let w_parsed: Value = serde_json::from_slice(&w_report.output).unwrap();
    assert_eq!(w_parsed.as_array().unwrap().len(), 2);
    assert!(w_parsed[1]["versions"].as_array().unwrap().len() < 100);
    assert!(
        w_report
            .format_summary()
            .unwrap()
            .starts_with("truncated [1].versions ")
    );

    // 2. Multi-element outer array whose heavy child array has only 1 element still trims outer.
    let mut single_child = json!([
        {"blobs": ["a".repeat(2000)]},
        {"blobs": ["b".repeat(100)]}
    ]);
    let s_report = cap_json_value_with_report(&mut single_child, 2100).unwrap();
    assert!(s_report.output.len() <= 2100);
    let s_parsed: Value = serde_json::from_slice(&s_report.output).unwrap();
    assert_eq!(s_parsed.as_array().unwrap().len(), 1);
    assert_eq!(
        s_report.format_summary().unwrap(),
        "truncated $ 2->1 [keys: blobs]"
    );

    // 3. Object root with truncated array of objects includes `_tkr_schema`.
    let items: Vec<Value> = (0..50)
        .map(|i| json!({"id": i, "title": format!("Issue #{i} {}", "x".repeat(40)), "state": "open"}))
        .collect();
    let mut root_obj = json!({"items": items});
    let r_report = cap_json_value_with_report(&mut root_obj, 1024).unwrap();
    let r_parsed: Value = serde_json::from_slice(&r_report.output).unwrap();
    assert_eq!(r_parsed["_tkr_truncated"], json!(true));
    assert!(r_parsed["_tkr_schema"][".items"].is_array());
}

#[test]
fn json_two_regime_cap_keeps_statistical_outliers_and_bounds_truncated_size() {
    use serde_json::{Value, json};
    use tokrim::transformer::json::cap_json_value_with_report;

    // 1. Flat 60-pod array (>25 KB) with one minority CrashLoopBackOff at index 42:
    //    truncated output switches to the tight <= 6 KB regime AND preserves the outlier.
    let pods: Vec<Value> = (0..60)
        .map(|i| {
            json!({
                "name": format!("pod-{i:02}"),
                "phase": if i == 42 { "CrashLoopBackOff" } else { "Running" },
                "ready": i != 42,
                "padding": "p".repeat(420),
            })
        })
        .collect();
    let mut flat = json!({"pods": pods});
    let report = cap_json_value_with_report(&mut flat, 20_480).unwrap();
    assert!(
        report.output.len() <= 6_144,
        "expected tight <= 6 KB truncated cap, got {}B",
        report.output.len()
    );
    let text = String::from_utf8(report.output.clone()).unwrap();
    assert!(text.contains("pod-42"), "outlier pod-42 dropped:\n{text}");
    assert!(
        text.contains("CrashLoopBackOff"),
        "outlier phase dropped:\n{text}"
    );
    let parsed: Value = serde_json::from_slice(&report.output).unwrap();
    assert_eq!(parsed["_tkr_truncated"], json!(true));

    // 2. Heavy nested 20-group x 25-node JSON (>110 KB so outer trims down to keep=1):
    //    statistical outlier scoring still preserves group 17 + node 19 inside <= 6 KB valid JSON.
    let groups: Vec<Value> = (1..=20)
        .map(|g| {
            let nodes: Vec<Value> = (1..=25)
                .map(|n| {
                    let bad = g == 17 && n == 19;
                    let mut node = json!({
                        "id": format!("node-{g:02}-{n:02}"),
                        "state": if bad { "degraded" } else { "healthy" },
                        "zone": "eu-west-1a",
                        "tags": ["prod", "compute", format!("shard-{g}")],
                    });
                    if bad {
                        node["diag"] = json!({"err": "OOM_TRIPPED", "code": "X-99"});
                    }
                    node
                })
                .collect();
            json!({"group": format!("grp-{g:02}"), "nodes": nodes})
        })
        .collect();
    let mut nested = json!({"fleet": {"groups": groups}});
    let n_report = cap_json_value_with_report(&mut nested, 20_480).unwrap();
    assert!(
        n_report.output.len() <= 6_144,
        "expected <= 6 KB nested cap, got {}B",
        n_report.output.len()
    );
    let n_text = String::from_utf8(n_report.output).unwrap();
    assert!(
        n_text.contains("node-17-19") && n_text.contains("OOM_TRIPPED"),
        "nested outlier dropped:\n{n_text}"
    );

    // 3. Complete ~15 KB JSON (<= 20 KB) stays 100% complete with zero truncation.
    let complete_items: Vec<Value> = (0..30)
        .map(|i| json!({"id": i, "pad": "a".repeat(450)}))
        .collect();
    let mut complete = json!({"items": complete_items});
    let c_report = cap_json_value_with_report(&mut complete, 20_480).unwrap();
    assert!(c_report.truncated.is_empty());
    let c_parsed: Value = serde_json::from_slice(&c_report.output).unwrap();
    assert_eq!(c_parsed["items"].as_array().unwrap().len(), 30);

    // 4. Oversized single-PR JSON with massive UTF-8 `body` and 1 giant review string
    //    must still cap cleanly inside 6 KB while staying 100% valid JSON.
    let huge_body = "Intro — résumé 🚀 ".repeat(1_200);
    let huge_review = "Detailed review comment with unicode café — ".repeat(600);
    let mut pr = json!({
        "number": 2391,
        "title": "fix: generator bug",
        "body": huge_body,
        "reviews": [{ "author": "alice", "body": huge_review }]
    });
    let pr_report = cap_json_value_with_report(&mut pr, 16_384).unwrap();
    assert!(
        pr_report.output.len() <= 6_144,
        "expected <= 6 KB string-capped JSON, got {}B",
        pr_report.output.len()
    );
    assert!(!pr_report.truncated.is_empty());
    let pr_parsed: Value =
        serde_json::from_slice(&pr_report.output).expect("string-capped JSON must stay valid");
    assert_eq!(pr_parsed["number"], 2391);
    assert!(pr_parsed["body"].as_str().unwrap().contains("[tkr:"));
}

#[test]
fn json_large_object_emits_one_line_schema_sketch_with_original_lengths() {
    use serde_json::{Value, json};
    let items: Vec<Value> = (0..120)
        .map(|i| json!({ "id": i, "label": format!("item-{i}"), "note": "x".repeat(40) }))
        .collect();
    let big = serde_json::to_vec(&json!({
        "id": 99,
        "title": "big payload",
        "meta": { "page": 1, "total": 120, "has_next": true },
        "items": items
    }))
    .unwrap();
    assert!(big.len() > 4_096);

    let ctx = TransformContext {
        tool: "curl",
        args: &[],
    };
    let (res, note) = JsonTransformer {
        profile: JsonProfile::Generic,
    }
    .transform_with_report(&big, &ctx);
    let parsed: Value = serde_json::from_slice(&res.output).expect("stdout must remain valid JSON");
    assert!(parsed.is_object());
    let note_str = note.expect("large JSON object must emit schema sketch note");
    assert!(note_str.contains("schema: {"), "{note_str}");
    assert!(note_str.contains("items[120]"), "{note_str}");
    assert!(note_str.contains("meta{3}"), "{note_str}");

    // Tiny JSON (< 4 KB) emits no schema sketch note.
    let small = serde_json::to_vec(&json!({ "a": 1, "b": [1, 2] })).unwrap();
    let (_, small_note) = JsonTransformer {
        profile: JsonProfile::Generic,
    }
    .transform_with_report(&small, &ctx);
    assert!(small_note.is_none(), "unexpected note: {small_note:?}");
}

#[test]
fn json_agy_9kb_cap_triggers_6kb_regime_and_preserves_wide_object_array_counts() {
    use serde_json::{Map, Value, json};
    use tokrim::transformer::json::cap_json_value_with_report;

    // Simulate GitHub Release JSON with 15 scalar keys before `assets` (10 items, >20 KB total).
    let mut obj = Map::new();
    for i in 0..15 {
        obj.insert(format!("field_{i:02}"), json!(format!("val-{i}")));
    }
    let assets: Vec<Value> = (0..10)
        .map(|i| {
            json!({
                "id": 1000 + i,
                "name": format!("rtk-v0.49.0-target-{i}.tar.gz"),
                "browser_download_url": format!("https://example.com/{i}/{}", "x".repeat(1800))
            })
        })
        .collect();
    obj.insert("assets".to_string(), Value::Array(assets));
    let mut val = Value::Object(obj);
    let raw = serde_json::to_vec(&val).unwrap();
    assert!(raw.len() > 18_000);

    // Antigravity passes `--max-bytes 9216`: overflow must trigger the <= 6 KB cap
    // AND keep `_tkr_counts[".assets"] == 10` inline so agents never recall `.raw` to count items.
    let report = cap_json_value_with_report(&mut val, 9_216).unwrap();
    assert!(
        report.output.len() <= 6_144,
        "expected <= 6 KB cap under --max-bytes 9216, got {} B",
        report.output.len()
    );
    let parsed: Value = serde_json::from_slice(&report.output).unwrap();
    assert_eq!(parsed["_tkr_truncated"], json!(true));
    assert_eq!(parsed["_tkr_counts"][".assets"], json!(10));

    // Wide object schema sketch must prioritize `assets[10]` even past the first 10 keys.
    let ctx = TransformContext {
        tool: "curl",
        args: &[],
    };
    let (_, note) = JsonTransformer {
        profile: JsonProfile::Generic,
    }
    .transform_with_report(&raw, &ctx);
    let note_str = note.expect("expected schema sketch note");
    assert!(
        note_str.contains("assets[10]"),
        "expected prioritized assets[10] in schema sketch, got: {note_str}"
    );
}
