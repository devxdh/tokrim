//! Structural JSON compactor for `gh api`, `gh --json`, and HTTP JSON APIs.
//!
//! Parses JSON into `serde_json::Value`, strips empty fields (`null`, `""`, `[]`, `{}`),
//! removes GitHub hypermedia URLs when using [`JsonProfile::GitHub`], and serializes back
//! to valid compact JSON.

use serde_json::Value;

use crate::router::JsonProfile;

mod cap;
mod noise;

use crate::transformer::{TransformContext, TransformResult, Transformer};
use cap::{shrink_heaviest_array, shrink_longest_string};
use noise::compact_value;

/// Structural JSON compactor for `gh api`, `gh --json`, and HTTP search APIs.
///
/// Prunes `null`, empty strings/arrays/objects, and (for `JsonProfile::GitHub`)
/// hypermedia `*_url` boilerplate while recursively compacting `"body"` markdown.
pub struct JsonTransformer {
    pub profile: JsonProfile,
}

/// Truncation details produced when [`cap_json_value_with_report`] trims arrays to fit a budget.
#[derive(Debug, Clone, Default)]
pub struct JsonCapReport {
    /// Serialized valid JSON bytes.
    pub output: Vec<u8>,
    /// Trimmed array entries as `(json_path, original_len, kept_len)`.
    pub truncated: Vec<(String, usize, usize)>,
    /// Sampled object keys for each truncated array of objects `(json_path, keys)`.
    pub truncated_schemas: Vec<(String, Vec<String>)>,
}

impl JsonCapReport {
    /// Formats a concise summary suitable for a `stderr` spill pointer
    /// (e.g. `truncated .versions 247->12 (keys: id, name; recall --json-path .versions)`).
    pub fn format_summary(&self) -> Option<String> {
        if self.truncated.is_empty() {
            return None;
        }
        let mut parts = Vec::with_capacity(self.truncated.len().min(4));
        for (path, orig, kept) in self.truncated.iter().take(3) {
            let label = if path.is_empty() { "$" } else { path.as_str() };
            let keys_hint = self
                .truncated_schemas
                .iter()
                .find(|(p, _)| p == path)
                .filter(|(_, ks)| !ks.is_empty())
                .map(|(_, ks)| format!(" [keys: {}]", ks.join(",")));
            match keys_hint {
                Some(h) => parts.push(format!("{label} {orig}->{kept}{h}")),
                None => parts.push(format!("{label} {orig}->{kept}")),
            }
        }
        let extra = self.truncated.len().saturating_sub(3);
        if extra > 0 {
            parts.push(format!("+{extra} more"));
        }
        Some(format!("truncated {}", parts.join(", ")))
    }
}

impl JsonTransformer {
    /// Same as [`Transformer::transform`], also returning a compact `stderr` summary
    /// when oversized JSON arrays had to be truncated.
    pub fn transform_with_report(
        &self,
        input: &[u8],
        _ctx: &TransformContext<'_>,
    ) -> (TransformResult, Option<String>) {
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
                            return (
                                TransformResult {
                                    output: input.to_vec(),
                                    compacted: false,
                                },
                                None,
                            );
                        }
                    }
                }
                if !saw_multi {
                    return (
                        TransformResult {
                            output: input.to_vec(),
                            compacted: false,
                        },
                        None,
                    );
                }
                Value::Array(merged)
            }
        };

        compact_value(&mut val, self.profile);
        let schema_sketch = (input.len() >= 4_096)
            .then(|| top_level_schema_sketch(&val))
            .flatten();

        let max_bytes = crate::spill::default_max_output_bytes();
        match cap_json_value_with_report(&mut val, max_bytes) {
            Ok(report) => {
                let summary = match (schema_sketch, report.format_summary()) {
                    (Some(sk), Some(tr)) => Some(format!("{sk} | {tr}")),
                    (Some(sk), None) => Some(sk),
                    (None, Some(tr)) => Some(tr),
                    (None, None) => None,
                };
                let compacted = report.output.len() != input.len() || report.output != input;
                (
                    TransformResult {
                        output: report.output,
                        compacted,
                    },
                    summary,
                )
            }
            Err(_) => (
                TransformResult {
                    output: input.to_vec(),
                    compacted: false,
                },
                None,
            ),
        }
    }
}

/// Builds a concise 1-line top-level schema sketch (keys + array lengths / object counts)
/// for spilled JSON objects so agents can target exact `jq` paths without probing turns.
/// Prioritizes array and object keys first so collections like `assets[10]` are never dropped
/// on wide objects (e.g. GitHub Release JSON with 18+ keys).
fn top_level_schema_sketch(val: &Value) -> Option<String> {
    let Value::Object(map) = val else {
        return None;
    };
    if map.is_empty() {
        return None;
    }
    let mut ordered: Vec<(&String, &Value)> = Vec::with_capacity(map.len());
    for (k, v) in map {
        if matches!(v, Value::Array(_) | Value::Object(_)) {
            ordered.push((k, v));
        }
    }
    for (k, v) in map {
        if !matches!(v, Value::Array(_) | Value::Object(_)) {
            ordered.push((k, v));
        }
    }
    let mut parts: Vec<String> = Vec::with_capacity(ordered.len().min(12));
    let mut used = 8usize; // "schema: "
    for (k, v) in ordered.into_iter().take(12) {
        let entry = match v {
            Value::Array(arr) => format!("{k}[{}]", arr.len()),
            Value::Object(sub) => format!("{k}{{{}}}", sub.len()),
            _ => k.clone(),
        };
        if !parts.is_empty() && used + entry.len() + 2 > 160 {
            break;
        }
        used += entry.len() + 2;
        parts.push(entry);
    }
    if parts.is_empty() {
        return None;
    }
    let omitted = map.len().saturating_sub(parts.len());
    if omitted > 0 {
        parts.push(format!("+{omitted} more"));
    }
    Some(format!("schema: {{{}}}", parts.join(", ")))
}

impl Transformer for JsonTransformer {
    fn transform(&self, input: &[u8], ctx: &TransformContext<'_>) -> TransformResult {
        self.transform_with_report(input, ctx).0
    }
}

/// Serializes `val` and structurally trims the heaviest arrays when needed so the
/// output fits within `max_bytes` while remaining valid JSON.
pub fn cap_json_value(val: &mut Value, max_bytes: usize) -> serde_json::Result<Vec<u8>> {
    cap_json_value_with_report(val, max_bytes).map(|r| r.output)
}

/// Same as [`cap_json_value`], also recording which JSON paths were trimmed and their
/// `(original_len, kept_len)` counts for `stderr` spill metadata.
///
/// Uses a two-regime budget: complete JSON fits up to `max_bytes` (default 20 KB) untouched;
/// once truncation becomes unavoidable on large budgets (`>= 12 KB`), switches to a tight
/// `6 KB` high-signal budget so incomplete dumps never bloat every subsequent turn.
pub fn cap_json_value_with_report(
    val: &mut Value,
    max_bytes: usize,
) -> serde_json::Result<JsonCapReport> {
    let mut out = serde_json::to_vec(val)?;
    if out.len() <= max_bytes {
        return Ok(JsonCapReport {
            output: out,
            truncated: Vec::new(),
            truncated_schemas: Vec::new(),
        });
    }
    // Switch to the compact 6 KB high-signal cap once overflow is unavoidable on budgets
    // >= 8 KB (including Antigravity's `--max-bytes 9216`), rather than shipping 9+ KB of
    // truncated JSON across every subsequent turn.
    let effective_cap = if max_bytes >= 8_192 { 6_144 } else { max_bytes };
    let mut truncated: Vec<(String, usize, usize)> = Vec::new();
    let mut truncated_schemas: Vec<(String, Vec<String>)> = Vec::new();
    while out.len() > effective_cap {
        let excess = out.len().saturating_sub(effective_cap);
        // Reserve room for `_tkr_truncated`, `_tkr_counts`, and `_tkr_schema` so adding
        // markers does not overflow `effective_cap` or evict schema/count metadata.
        let reserve = if matches!(val, Value::Object(_)) && effective_cap >= 512 {
            160
        } else if matches!(val, Value::Object(_)) && effective_cap > 96 {
            72
        } else if matches!(val, Value::Object(_)) && effective_cap > 32 {
            24
        } else {
            0
        };
        let Some((path, orig_len, new_len, keys)) = shrink_heaviest_array(val, excess + reserve)
            .or_else(|| shrink_longest_string(val, excess + reserve))
        else {
            break;
        };
        if let Some(entry) = truncated.iter_mut().find(|(p, _, _)| p == &path) {
            entry.2 = new_len;
        } else {
            if !keys.is_empty() {
                truncated_schemas.push((path.clone(), keys));
            }
            truncated.push((path, orig_len, new_len));
        }
        out = serde_json::to_vec(val)?;
    }
    if !truncated.is_empty()
        && let Value::Object(map) = val
        && effective_cap > 32
    {
        map.insert("_tkr_truncated".to_string(), Value::Bool(true));
        if effective_cap >= 128 {
            let mut counts_obj = serde_json::Map::new();
            for (path, orig_len, _) in truncated.iter().take(6) {
                let label = if path.is_empty() { "$" } else { path.as_str() };
                counts_obj.insert(label.to_string(), Value::Number((*orig_len).into()));
            }
            if !counts_obj.is_empty() {
                map.insert("_tkr_counts".to_string(), Value::Object(counts_obj));
            }
        }
        if !truncated_schemas.is_empty() && effective_cap >= 512 {
            let mut schema_obj = serde_json::Map::new();
            for (path, keys) in truncated_schemas.iter().take(3) {
                let label = if path.is_empty() { "$" } else { path.as_str() };
                schema_obj.insert(
                    label.to_string(),
                    Value::Array(keys.iter().cloned().map(Value::String).collect()),
                );
            }
            map.insert("_tkr_schema".to_string(), Value::Object(schema_obj));
        }
        let marked = serde_json::to_vec(map)?;
        if marked.len() <= effective_cap {
            return Ok(JsonCapReport {
                output: marked,
                truncated,
                truncated_schemas,
            });
        }
        map.remove("_tkr_schema");
        let marked_counts = serde_json::to_vec(map)?;
        if marked_counts.len() <= effective_cap {
            return Ok(JsonCapReport {
                output: marked_counts,
                truncated,
                truncated_schemas,
            });
        }
        map.remove("_tkr_counts");
        let marked_min = serde_json::to_vec(map)?;
        if marked_min.len() <= effective_cap {
            return Ok(JsonCapReport {
                output: marked_min,
                truncated,
                truncated_schemas,
            });
        }
        map.remove("_tkr_truncated");
    }
    Ok(JsonCapReport {
        output: out,
        truncated,
        truncated_schemas,
    })
}
