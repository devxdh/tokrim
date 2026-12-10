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
    fn transform(
        &self,
        input: &[u8],
        _ctx: &TransformContext<'_>,
    ) -> TransformResult {
        // If upstream returned malformed JSON, pass through untouched rather than corrupting data.
        let Ok(mut val) = serde_json::from_slice::<Value>(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        compact_value(&mut val, self.profile);

        match serde_json::to_vec(&val) {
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

fn compact_value(
    val: &mut Value,
    profile: JsonProfile,
) {
    match val {
        Value::Object(map) => {
            let keys: Vec<String> = map.keys().cloned().collect();
            for key in keys {
                if profile == JsonProfile::GitHub && is_github_noise_key(&key) {
                    map.remove(&key);
                    continue;
                }
                if let Some(child) = map.get_mut(&key) {
                    if profile == JsonProfile::GitHub && key == "body" {
                        if let Value::String(s) = child {
                            *s = markdown::compact(s);
                        }
                    }
                    compact_value(child, profile);
                    if is_empty_value(child) {
                        map.remove(&key);
                    }
                }
            }
        }
        Value::Array(arr) => {
            for item in arr.iter_mut() {
                compact_value(item, profile);
            }
            arr.retain(|item| !is_empty_value(item));
        }
        Value::String(s) => {
            if profile == JsonProfile::Generic && s.contains("  ") {
                let collapsed: Vec<&str> = s.split_whitespace().collect();
                *s = collapsed.join(" ");
            }
        }
        _ => {}
    }
}

fn is_empty_value(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        Value::String(s) => s.trim().is_empty(),
        _ => false,
    }
}

fn is_github_noise_key(key: &str) -> bool {
    if matches!(key, "node_id" | "gravatar_id" | "avatar_url") {
        return true;
    }
    // GitHub REST APIs attach 30+ template URLs (`followers_url`, `statuses_url`, etc.) per object;
    // keep only the primary clickable/diff links an agent actually uses.
    if key.ends_with("_url")
        && !matches!(
            key,
            "html_url" | "diff_url" | "patch_url" | "clone_url" | "ssh_url" | "git_url"
        )
    {
        return true;
    }
    false
}
