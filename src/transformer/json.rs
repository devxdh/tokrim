//! Structural JSON compactor for `gh api`, `gh --json`, and HTTP JSON APIs.
//!
//! Parses JSON into `serde_json::Value`, strips empty fields (`null`, `""`, `[]`, `{}`),
//! removes GitHub hypermedia URLs when using [`JsonProfile::GitHub`], and serializes back
//! to valid compact JSON.

use serde_json::Value;

use crate::router::JsonProfile;
use crate::transformer::markdown;
use crate::transformer::{TransformContext, TransformResult, Transformer};

/// Structural JSON compactor for `gh api`, `gh --json`, and HTTP search APIs.
///
/// Prunes `null`, empty strings/arrays/objects, and (for `JsonProfile::GitHub`)
/// hypermedia `*_url` boilerplate while recursively compacting `"body"` markdown.
pub struct JsonTransformer {
    pub profile: JsonProfile,
}

impl Transformer for JsonTransformer {
    fn transform(&self, input: &[u8], _ctx: &TransformContext<'_>) -> TransformResult {
        // Strip leading HTTP headers (e.g. `curl -i` / `curl -iL`) before parsing JSON.
        let body = crate::router::strip_http_headers_if_present(input);
        let mut val = match serde_json::from_slice::<Value>(body) {
            Ok(v) => v,
            Err(_) => {
                // Support `gh api --paginate` concatenated JSON arrays (`[{...}][{...}]`).
                let mut merged = Vec::new();
                let mut saw_multi = false;
                let stream = serde_json::Deserializer::from_slice(body).into_iter::<Value>();
                for item in stream {
                    match item {
                        Ok(Value::Array(arr)) => {
                            saw_multi = true;
                            merged.extend(arr);
                        }
                        Ok(other) => {
                            saw_multi = true;
                            merged.push(other);
                        }
                        Err(_) => {
                            return TransformResult {
                                output: input.to_vec(),
                                compacted: false,
                            };
                        }
                    }
                }
                if !saw_multi {
                    return TransformResult {
                        output: input.to_vec(),
                        compacted: false,
                    };
                }
                Value::Array(merged)
            }
        };

        compact_value(&mut val, self.profile);

        let max_bytes = crate::spill::default_max_output_bytes();
        match cap_json_value(&mut val, max_bytes) {
            Ok(out) => {
                let compacted = out.len() != input.len() || out != input;
                TransformResult {
                    output: out,
                    compacted,
                }
            }
            Err(_) => TransformResult {
                output: input.to_vec(),
                compacted: false,
            },
        }
    }
}

/// Serializes `val` and structurally trims the largest arrays when needed so the
/// output fits within `max_bytes` while remaining valid JSON.
pub fn cap_json_value(val: &mut Value, max_bytes: usize) -> serde_json::Result<Vec<u8>> {
    let mut out = serde_json::to_vec(val)?;
    let mut truncated = false;
    while out.len() > max_bytes {
        if !shrink_largest_array(val) {
            break;
        }
        truncated = true;
        out = serde_json::to_vec(val)?;
    }
    if truncated
        && let Value::Object(map) = val
        && max_bytes > 32
    {
        map.insert("_tkr_truncated".to_string(), Value::Bool(true));
        let marked = serde_json::to_vec(map)?;
        if marked.len() <= max_bytes {
            return Ok(marked);
        }
        map.remove("_tkr_truncated");
    }
    Ok(out)
}

/// Finds the largest multi-element array anywhere in `val` and halves its length.
fn shrink_largest_array(val: &mut Value) -> bool {
    let max_len = largest_array_len(val);
    if max_len <= 1 {
        return false;
    }
    shrink_first_array_of_len(val, max_len)
}

fn largest_array_len(val: &Value) -> usize {
    match val {
        Value::Array(arr) => {
            let child_max = arr.iter().map(largest_array_len).max().unwrap_or(0);
            arr.len().max(child_max)
        }
        Value::Object(map) => map.values().map(largest_array_len).max().unwrap_or(0),
        _ => 0,
    }
}

fn shrink_first_array_of_len(val: &mut Value, target_len: usize) -> bool {
    match val {
        Value::Array(arr) => {
            if arr.len() == target_len {
                let keep = (arr.len() / 2).max(1);
                arr.truncate(keep);
                return true;
            }
            arr.iter_mut()
                .any(|item| shrink_first_array_of_len(item, target_len))
        }
        Value::Object(map) => map
            .values_mut()
            .any(|child| shrink_first_array_of_len(child, target_len)),
        _ => false,
    }
}

/// Recursively cleans a JSON value in place according to `profile`.
fn compact_value(val: &mut Value, profile: JsonProfile) {
    match val {
        Value::Object(map) => {
            // Move out and rebuild in-place instead of cloning every key into a temporary Vec.
            let old = std::mem::take(map);
            let has_html_url = profile == JsonProfile::GitHub && old.contains_key("html_url");
            for (key, mut child) in old {
                if has_html_url && key == "url" {
                    continue;
                }
                if profile == JsonProfile::GitHub && is_github_noise_key(&key) {
                    continue;
                }
                if profile == JsonProfile::GitLab && is_gitlab_noise_key(&key) {
                    continue;
                }
                if profile == JsonProfile::Kubernetes && is_k8s_noise_key(&key) {
                    continue;
                }
                if profile == JsonProfile::Docker && is_docker_noise_key(&key) {
                    continue;
                }
                if profile == JsonProfile::Docker
                    && key == "Runtimes"
                    && let Value::Object(ref mut runtimes) = child
                {
                    for rt in runtimes.values_mut() {
                        if let Value::Object(rt_map) = rt {
                            rt_map.remove("status");
                        }
                    }
                }
                if profile == JsonProfile::Kubernetes
                    && key == "annotations"
                    && let Value::Object(ref mut ann) = child
                {
                    ann.remove("kubectl.kubernetes.io/last-applied-configuration");
                }
                if profile == JsonProfile::GitHub
                    && key == "body"
                    && let Value::String(ref mut s) = child
                {
                    *s = markdown::compact(s);
                }
                if profile == JsonProfile::GitLab
                    && (key == "description" || key == "body")
                    && let Value::String(ref mut s) = child
                {
                    *s = markdown::compact(s);
                }
                if profile == JsonProfile::GitHub
                    && (key == "base" || key == "head")
                    && let Value::Object(ref mut branch_map) = child
                {
                    compact_embedded_repo(branch_map);
                }
                compact_value(&mut child, profile);
                if profile == JsonProfile::GitHub && is_github_default_noise(&key, &child) {
                    continue;
                }
                if profile == JsonProfile::GitLab && is_gitlab_default_noise(&key, &child) {
                    continue;
                }
                if profile == JsonProfile::Docker && is_docker_default_noise(&key, &child) {
                    continue;
                }
                if !is_empty_value(&child) {
                    map.insert(key, child);
                }
            }
        }
        Value::Array(arr) => {
            for item in arr.iter_mut() {
                compact_value(item, profile);
            }
            if profile != JsonProfile::Generic {
                arr.retain(|item| !is_empty_value(item));
            }
        }
        Value::String(s)
            if profile == JsonProfile::Generic && s.contains("  ") && !s.contains('\n') =>
        {
            let collapsed: Vec<&str> = s.split_whitespace().collect();
            *s = collapsed.join(" ");
        }
        _ => {}
    }
}

/// Returns true for `null`, empty arrays, empty objects, and whitespace-only strings.
fn is_empty_value(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        Value::String(s) => s.trim().is_empty(),
        _ => false,
    }
}

/// Trims the duplicated full `repo` object inside a GitHub PR's `base` or `head`
/// down to essential repository identity fields (`id`, `full_name`, `html_url`,
/// `private`, `fork`, `default_branch`).
fn compact_embedded_repo(branch_map: &mut serde_json::Map<String, Value>) {
    if let Some(Value::Object(repo_map)) = branch_map.get_mut("repo") {
        let old = std::mem::take(repo_map);
        for (k, v) in old {
            if matches!(
                k.as_str(),
                "id" | "full_name" | "html_url" | "private" | "fork" | "default_branch"
            ) {
                repo_map.insert(k, v);
            }
        }
    }
}

/// Returns true for Kubernetes boilerplate metadata fields that bloat AI context
/// (`managedFields`, `selfLink`, `uid`, `resourceVersion`, `generation`).
fn is_k8s_noise_key(key: &str) -> bool {
    matches!(
        key,
        "managedFields" | "selfLink" | "uid" | "resourceVersion" | "generation"
    )
}

/// Returns true for Docker storage driver internals (`GraphDriver`, `ArgsEscaped`) that bloat `docker inspect`.
fn is_docker_noise_key(key: &str) -> bool {
    matches!(key, "GraphDriver" | "ArgsEscaped")
}

/// Returns true for Docker zero resource limits and default-false state/config flags.
/// Preserves `ExitCode` and `Running` so container failure diagnostics remain intact.
fn is_docker_default_noise(key: &str, val: &Value) -> bool {
    match key {
        "OOMKilled" | "Paused" | "Restarting" | "Dead" | "Privileged" | "PublishAllPorts"
        | "ReadonlyRootfs" | "Tty" | "OpenStdin" | "StdinOnce" | "AttachStdin" | "AttachStdout"
        | "AttachStderr" => val.as_bool() == Some(false),
        "CpuShares" | "CpuPeriod" | "CpuQuota" | "Memory" | "MemorySwap" | "MemoryReservation"
        | "BlkioWeight" | "RestartCount" | "Pid" => val.as_u64() == Some(0),
        _ => false,
    }
}

/// Returns true for GitLab API avatar, hypermedia, and duplicate reference keys.
fn is_gitlab_noise_key(key: &str) -> bool {
    matches!(
        key,
        "avatar_url"
            | "gravatar_id"
            | "_links"
            | "references"
            | "web_url_template"
            | "http_url_to_repo"
            | "ssh_url_to_repo"
    )
}

/// Returns true for GitLab zero-count or default-false boilerplate fields.
fn is_gitlab_default_noise(key: &str, val: &Value) -> bool {
    match key {
        "time_stats" => is_zero_time_stats(val),
        "task_completion_status" => val.as_object().is_some_and(|m| {
            m.get("count").and_then(Value::as_u64) == Some(0)
                && m.get("completed_count").and_then(Value::as_u64) == Some(0)
        }),
        "upvotes" | "downvotes" | "user_notes_count" | "merge_requests_count" => {
            val.as_u64() == Some(0)
        }
        "locked" | "imported" | "has_conflicts" | "draft" | "work_in_progress" | "bot" => {
            val.as_bool() == Some(false)
        }
        "imported_from" => val.as_str() == Some("none"),
        _ => false,
    }
}

/// Returns true when a GitLab `time_stats` object has zero estimate and zero spent time.
fn is_zero_time_stats(val: &Value) -> bool {
    let Some(map) = val.as_object() else {
        return false;
    };
    let est = map
        .get("time_estimate")
        .and_then(Value::as_u64)
        .unwrap_or(1);
    let spent = map
        .get("total_time_spent")
        .and_then(Value::as_u64)
        .unwrap_or(1);
    est == 0 && spent == 0 && map.len() <= 2
}

/// Returns true for GitHub API metadata keys (`node_id`, `avatar_url`, `_links`, `user_view_type`,
/// `permissions`, `performed_via_github_app`, and secondary `*_url` fields).
fn is_github_noise_key(key: &str) -> bool {
    if matches!(
        key,
        "node_id"
            | "gravatar_id"
            | "avatar_url"
            | "_links"
            | "user_view_type"
            | "permissions"
            | "performed_via_github_app"
            | "site_admin"
    ) {
        return true;
    }
    // GitHub REST APIs attach 30+ template URLs (`followers_url`, `statuses_url`, etc.) per object;
    // keep only the primary clickable/diff links an agent actually uses.
    if key.ends_with("_url")
        && !matches!(
            key,
            "html_url"
                | "diff_url"
                | "patch_url"
                | "clone_url"
                | "ssh_url"
                | "git_url"
                | "browser_download_url"
                | "download_url"
                | "target_url"
                | "details_url"
        )
    {
        return true;
    }
    false
}

/// Drops empty/all-zero GitHub reaction summaries (`reactions.total_count == 0`,
/// `reactionGroups` with `users.totalCount == 0`, default `type: "User"`, GraphQL/REST
/// review booleans, and default-false repo/PR flags).
fn is_github_default_noise(key: &str, val: &Value) -> bool {
    if key == "type" && val.as_str() == Some("User") {
        return true;
    }
    if matches!(
        key,
        "includesCreatedEdit"
            | "isMinimized"
            | "viewerDidAuthor"
            | "isBot"
            | "isCrossRepository"
            | "draft"
            | "locked"
            | "archived"
            | "disabled"
            | "fork"
            | "maintainer_can_modify"
            | "is_template"
            | "web_commit_signoff_required"
    ) && val.as_bool() == Some(false)
    {
        return true;
    }
    if matches!(key, "authorAssociation" | "author_association") && val.as_str() == Some("NONE") {
        return true;
    }
    if matches!(
        (key, val.as_str()),
        ("mergeable_state", Some("clean"))
            | ("mergeStateStatus", Some("CLEAN"))
            | ("subject_type", Some("line"))
    ) {
        return true;
    }
    if key == "reactions"
        && let Value::Object(map) = val
    {
        return map.get("total_count").and_then(Value::as_u64) == Some(0);
    }
    if key == "reactionGroups"
        && let Value::Array(arr) = val
    {
        return arr.iter().all(|item| {
            item.get("users")
                .and_then(|u| u.get("totalCount"))
                .and_then(Value::as_u64)
                .unwrap_or(0)
                == 0
        });
    }
    false
}
