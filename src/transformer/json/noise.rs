//! Service-specific JSON noise stripping for GitHub, GitLab, Kubernetes, and Docker payloads.

use serde_json::Value;

use crate::router::JsonProfile;
use crate::transformer::{base64, markdown, redact};

pub(super) fn compact_value(val: &mut Value, profile: JsonProfile) {
    match val {
        Value::Object(map) => {
            // Move out and rebuild in-place instead of cloning every key into a temporary Vec.
            let old = std::mem::take(map);
            let has_html_url = profile == JsonProfile::GitHub && old.contains_key("html_url");
            let is_gitlab_resolvable = profile == JsonProfile::GitLab
                && old.get("resolvable").and_then(Value::as_bool) == Some(true);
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
                if profile == JsonProfile::GitHub
                    && key == "statusCheckRollup"
                    && let Value::Array(ref mut checks) = child
                {
                    compact_status_check_rollup(checks);
                }
                if profile == JsonProfile::GitLab
                    && matches!(
                        key.as_str(),
                        "author" | "assignee" | "closed_by" | "merged_by"
                    )
                    && let Value::Object(ref mut user_map) = child
                    && user_map.contains_key("username")
                {
                    slim_gitlab_user(user_map);
                }
                if profile == JsonProfile::GitLab
                    && matches!(key.as_str(), "assignees" | "reviewers" | "approved_by")
                    && let Value::Array(ref mut items) = child
                {
                    for item in items.iter_mut() {
                        if let Value::Object(user_map) = item {
                            if user_map.contains_key("username") {
                                slim_gitlab_user(user_map);
                            } else if let Some(Value::Object(nested)) = user_map.get_mut("user")
                                && nested.contains_key("username")
                            {
                                slim_gitlab_user(nested);
                            }
                        }
                    }
                }
                if profile == JsonProfile::GitHub
                    && matches!(key.as_str(), "author" | "user" | "mergedBy" | "closedBy")
                    && let Value::Object(ref mut user_map) = child
                    && user_map.contains_key("login")
                {
                    slim_github_user(user_map);
                }
                compact_value(&mut child, profile);
                if profile == JsonProfile::GitHub && is_github_default_noise(&key, &child) {
                    continue;
                }
                if profile == JsonProfile::GitLab
                    && !(is_gitlab_resolvable && key == "resolved")
                    && is_gitlab_default_noise(&key, &child)
                {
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
        Value::String(s) => {
            if let std::borrow::Cow::Owned(redacted) = redact::redact_secrets(s) {
                *s = redacted;
            }
            if s.len() >= base64::MIN_RUN
                && let std::borrow::Cow::Owned(elided) = base64::elide(s)
            {
                *s = elided;
            }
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

/// Folds passing/skipped entries in GitHub's `statusCheckRollup` array into a single
/// summary object while keeping every failing, pending, error, or cancelled check verbatim.
fn compact_status_check_rollup(checks: &mut Vec<Value>) {
    if checks.len() < 4 {
        return;
    }
    let mut passed = 0usize;
    let mut skipped = 0usize;
    let mut kept = Vec::new();
    for item in checks.drain(..) {
        let conclusion = item
            .get("conclusion")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_uppercase();
        let status = item
            .get("status")
            .or_else(|| item.get("state"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_uppercase();
        if matches!(conclusion.as_str(), "SUCCESS")
            || (conclusion.is_empty() && status == "SUCCESS")
        {
            passed += 1;
        } else if matches!(conclusion.as_str(), "SKIPPED" | "NEUTRAL") {
            skipped += 1;
        } else {
            kept.push(item);
        }
    }
    if passed > 0 || skipped > 0 {
        let mut summary = serde_json::Map::new();
        summary.insert(
            "_summary".to_string(),
            Value::String(format!("{passed} passed, {skipped} skipped")),
        );
        kept.push(Value::Object(summary));
    }
    *checks = kept;
}

/// Retains only `username` and `name` on verbose GitLab user objects.
fn slim_gitlab_user(map: &mut serde_json::Map<String, Value>) {
    let old = std::mem::take(map);
    for (k, v) in old {
        if matches!(k.as_str(), "username" | "name") {
            map.insert(k, v);
        }
    }
}

/// Retains only `login` (and bot markers when true) on verbose GitHub user objects.
fn slim_github_user(map: &mut serde_json::Map<String, Value>) {
    let old = std::mem::take(map);
    for (k, v) in old {
        if k == "login"
            || (matches!(k.as_str(), "is_bot" | "isBot") && v.as_bool() == Some(true))
            || (k == "type" && v.as_str() == Some("Bot"))
        {
            map.insert(k, v);
        }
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
            | "readme_url"
            | "ci_config_path"
            | "service_desk_address"
            | "merge_commit_template"
            | "squash_commit_template"
            | "issue_branch_template"
            | "suggestion_commit_message"
            | "prepared_at"
            | "state_id"
            | "issues_access_level"
            | "repository_access_level"
            | "merge_requests_access_level"
            | "forking_access_level"
            | "wiki_access_level"
            | "builds_access_level"
            | "snippets_access_level"
            | "pages_access_level"
            | "analytics_access_level"
            | "container_registry_access_level"
            | "security_and_compliance_access_level"
            | "requirements_access_level"
            | "operations_access_level"
            | "monitor_access_level"
            | "environments_access_level"
            | "feature_flags_access_level"
            | "infrastructure_access_level"
            | "model_experiments_access_level"
            | "model_registry_access_level"
            | "package_registry_access_level"
            | "releases_access_level"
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
        "upvotes"
        | "downvotes"
        | "user_notes_count"
        | "merge_requests_count"
        | "blocking_issues_count" => val.as_u64() == Some(0),
        "locked"
        | "imported"
        | "has_conflicts"
        | "draft"
        | "work_in_progress"
        | "bot"
        | "has_tasks"
        | "merge_when_pipeline_succeeds"
        | "squash"
        | "archived"
        | "empty_repo"
        | "lfs_enabled"
        | "request_access_enabled"
        | "service_desk_enabled"
        | "can_create_merge_request_in"
        | "should_remove_source_branch"
        | "force_remove_source_branch"
        | "allow_collaboration"
        | "allow_maintainer_to_push"
        | "squash_on_merge"
        | "subscribed"
        | "confidential"
        | "discussion_locked"
        | "system"
        | "resolvable"
        | "resolved"
        | "internal"
        | "web_commit_signoff_required"
        | "emails_disabled"
        | "allow_merge_on_skipped_pipeline"
        | "only_allow_merge_if_pipeline_succeeds"
        | "only_allow_merge_if_all_discussions_are_resolved"
        | "remove_source_branch_after_merge"
        | "printing_merge_request_link_enabled"
        | "autoclose_referenced_issues"
        | "allow_failure"
        | "warn_about_potentially_unwanted_characters"
        | "enforce_auth_checks_on_uploads" => val.as_bool() == Some(false),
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
