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

/// Finds the best multi-element array to trim by preferring leaf/inner arrays that
/// dominate byte size (so a small outer wrapper like `[{"meta":...}, {"versions":[300]}]`
/// isn't truncated before its inner `versions` array).
fn shrink_heaviest_array(
    val: &mut Value,
    excess_bytes: usize,
) -> Option<(String, usize, usize, Vec<String>)> {
    let mut best_score = (0usize, 0usize); // (weight, depth)
    let mut best_weight = 0usize;
    let mut best_path = Vec::new();
    let mut cur_path = Vec::new();
    find_best_array(
        val,
        0,
        &mut cur_path,
        &mut best_weight,
        &mut best_score,
        &mut best_path,
    );
    if best_weight == 0 {
        return None;
    }
    let path_label = format_json_path(&best_path);
    let owned_path: Vec<OwnedPathSeg> = best_path
        .into_iter()
        .map(|seg| match seg {
            PathSeg::Key(k) => OwnedPathSeg::Key(k.to_string()),
            PathSeg::Index(i) => OwnedPathSeg::Index(i),
        })
        .collect();
    let target = get_value_at_path_mut(val, &owned_path)?;
    let Value::Array(arr) = target else {
        return None;
    };
    let orig_len = arr.len();
    if orig_len <= 1 {
        return None;
    }
    // Sample up to 8 top-level keys from array objects for schema sketching.
    let mut sample_keys: Vec<String> = Vec::new();
    for item in arr.iter().take(5) {
        if let Value::Object(obj) = item {
            for k in obj.keys() {
                if !sample_keys.contains(k) {
                    sample_keys.push(k.clone());
                    if sample_keys.len() >= 8 {
                        break;
                    }
                }
            }
        }
        if sample_keys.len() >= 8 {
            break;
        }
    }
    // Proportional shrink converges in 1-2 serializations instead of halving repeatedly.
    let target_bytes = best_weight.saturating_sub(excess_bytes);
    let prop_keep = if best_weight > 0 {
        ((orig_len as u128) * (target_bytes as u128) / (best_weight as u128)) as usize
    } else {
        orig_len / 2
    };
    let keep = prop_keep.max(1).min(orig_len - 1);
    retain_high_signal_items(arr, keep);
    Some((path_label, orig_len, arr.len(), sample_keys))
}

/// Fallback for oversized JSON objects whose byte size is dominated by long string
/// fields (e.g. a 25 KB `gh pr view --json body,reviews` payload) after multi-element
/// arrays are exhausted. Keeps UTF-8-safe head + tail context and valid JSON.
fn shrink_longest_string(
    val: &mut Value,
    excess_bytes: usize,
) -> Option<(String, usize, usize, Vec<String>)> {
    let mut best_len = 512usize;
    let mut best_path: Vec<PathSeg<'_>> = Vec::new();
    let mut cur_path: Vec<PathSeg<'_>> = Vec::new();
    find_longest_string(val, &mut cur_path, &mut best_len, &mut best_path);
    if best_len <= 512 {
        return None;
    }
    let path_label = format_json_path(&best_path);
    let owned_path: Vec<OwnedPathSeg> = best_path
        .into_iter()
        .map(|seg| match seg {
            PathSeg::Key(k) => OwnedPathSeg::Key(k.to_string()),
            PathSeg::Index(i) => OwnedPathSeg::Index(i),
        })
        .collect();
    let target = get_value_at_path_mut(val, &owned_path)?;
    let Value::String(s) = target else {
        return None;
    };
    let orig_len = s.len();
    if orig_len <= 512 {
        return None;
    }
    // Cap oversized prose blobs (e.g. an 8.7 KB GitHub release changelog `.body`) tightly
    // inside overflow payloads so JSON metadata stays compact without losing scalar fields.
    let target_len = if orig_len > 2_048 {
        orig_len.saturating_sub(excess_bytes).clamp(256, 1_500)
    } else {
        orig_len.saturating_sub(excess_bytes).max(256)
    };
    if target_len + 64 >= orig_len {
        return None;
    }
    let marker_reserve = 48usize;
    let keep_budget = target_len.saturating_sub(marker_reserve).max(160);
    let head_budget = (keep_budget * 65) / 100;
    let tail_budget = keep_budget.saturating_sub(head_budget);

    let mut head_end = head_budget.min(orig_len);
    while head_end > 0 && !s.is_char_boundary(head_end) {
        head_end -= 1;
    }
    let mut tail_start = orig_len.saturating_sub(tail_budget);
    while tail_start < orig_len && !s.is_char_boundary(tail_start) {
        tail_start += 1;
    }
    if tail_start <= head_end {
        return None;
    }
    let omitted = tail_start.saturating_sub(head_end);
    let trimmed = format!(
        "{}\n... [tkr: {omitted} chars omitted] ...\n{}",
        &s[..head_end],
        &s[tail_start..]
    );
    if trimmed.len() >= orig_len {
        return None;
    }
    let new_len = trimmed.len();
    *s = trimmed;
    Some((path_label, orig_len, new_len, Vec::new()))
}

fn find_longest_string<'a>(
    val: &'a Value,
    cur_path: &mut Vec<PathSeg<'a>>,
    best_len: &mut usize,
    best_path: &mut Vec<PathSeg<'a>>,
) {
    match val {
        Value::String(s) => {
            if s.len() > *best_len {
                *best_len = s.len();
                best_path.clone_from(cur_path);
            }
        }
        Value::Array(arr) => {
            for (i, item) in arr.iter().enumerate() {
                cur_path.push(PathSeg::Index(i));
                find_longest_string(item, cur_path, best_len, best_path);
                cur_path.pop();
            }
        }
        Value::Object(map) => {
            for (k, child) in map {
                cur_path.push(PathSeg::Key(k.as_str()));
                find_longest_string(child, cur_path, best_len, best_path);
                cur_path.pop();
            }
        }
        _ => {}
    }
}

/// Retains `keep` items from `arr`, prioritizing statistical outlier objects (items whose
/// categorical/boolean/rare-presence fields deviate from the array's majority) while
/// preserving original array order and keeping index `0` for schema context when `keep >= 2`.
///
/// Purely domain-agnostic: uses value-frequency surprisal with zero hardcoded field names.
fn retain_high_signal_items(arr: &mut Vec<Value>, keep: usize) {
    let n = arr.len();
    if keep >= n {
        return;
    }
    if keep == 0 || n <= 1 {
        arr.truncate(keep);
        return;
    }
    let sample_check = n.min(10);
    let obj_count = arr[..sample_check].iter().filter(|v| v.is_object()).count();
    if obj_count * 2 < sample_check {
        arr.truncate(keep);
        return;
    }

    let scan_n = n.min(1_000);
    let mut item_obs: Vec<Vec<(String, String)>> = Vec::with_capacity(scan_n);
    let mut path_present: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    let mut path_val_freq: std::collections::HashMap<
        String,
        std::collections::HashMap<String, usize>,
    > = std::collections::HashMap::new();

    for item in &arr[..scan_n] {
        let mut obs_set: std::collections::HashSet<(String, String)> =
            std::collections::HashSet::new();
        collect_item_observations(item, "", 0, &mut obs_set);
        let obs: Vec<(String, String)> = obs_set.into_iter().collect();
        let mut seen_paths: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for (p, v) in &obs {
            if seen_paths.insert(p.as_str()) {
                *path_present.entry(p.clone()).or_insert(0) += 1;
            }
            *path_val_freq
                .entry(p.clone())
                .or_default()
                .entry(v.clone())
                .or_insert(0) += 1;
        }
        item_obs.push(obs);
    }

    // Compute per-path modal values (low-cardinality fields where >=70% share one value)
    // and rare-presence paths (fields present in <=15% of items, e.g. non-null error objects).
    let mut modal_val: std::collections::HashMap<&str, &str> = std::collections::HashMap::new();
    let mut rare_paths: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for (p, &present) in &path_present {
        if present >= 1 && present * 100 <= scan_n * 15 && scan_n >= 4 {
            rare_paths.insert(p.as_str());
            continue;
        }
        if present < 3 {
            continue;
        }
        if let Some(freqs) = path_val_freq.get(p)
            && freqs.len() >= 2
            && freqs.len() <= 8
            && let Some((top_val, &top_cnt)) = freqs.iter().max_by_key(|(_, c)| **c)
            && top_cnt * 10 >= present * 7
        {
            modal_val.insert(p.as_str(), top_val.as_str());
        }
    }

    if modal_val.is_empty() && rare_paths.is_empty() {
        arr.truncate(keep);
        return;
    }

    let mut scores: Vec<(usize, usize)> = Vec::new(); // (score, idx)
    for (idx, obs) in item_obs.iter().enumerate() {
        let mut score = 0usize;
        for (p, v) in obs {
            if rare_paths.contains(p.as_str()) {
                score += 3;
            } else if let Some(&mode) = modal_val.get(p.as_str())
                && v.as_str() != mode
            {
                score += 2;
            }
        }
        if score > 0 {
            scores.push((score, idx));
        }
    }

    if scores.is_empty() {
        arr.truncate(keep);
        return;
    }

    scores.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut selected: Vec<usize> = Vec::with_capacity(keep);
    if keep == 1 {
        // When trimmed to a single representative item and a clear outlier exists,
        // keep the highest-scoring outlier rather than blindly discarding it for index 0.
        selected.push(scores[0].1);
    } else {
        // Always keep index 0 for schema context; fill remaining slots with top outliers, then head.
        selected.push(0);
        for (_, idx) in scores {
            if selected.len() >= keep {
                break;
            }
            if !selected.contains(&idx) {
                selected.push(idx);
            }
        }
        for idx in 1..n {
            if selected.len() >= keep {
                break;
            }
            if !selected.contains(&idx) {
                selected.push(idx);
            }
        }
    }
    selected.sort_unstable();

    let mut sel_iter = selected.into_iter().peekable();
    let mut cur = 0usize;
    arr.retain(|_| {
        let keep_this = sel_iter.peek() == Some(&cur);
        if keep_this {
            sel_iter.next();
        }
        cur += 1;
        keep_this
    });
}

/// Collects unique `(path, value_sig)` leaf observations from an array item up to depth 3
/// (capped at 64 unique observations per item) for domain-agnostic statistical outlier scoring.
fn collect_item_observations(
    val: &Value,
    prefix: &str,
    depth: usize,
    out: &mut std::collections::HashSet<(String, String)>,
) {
    if depth > 3 || out.len() >= 64 {
        return;
    }
    if let Value::Object(map) = val {
        for (k, v) in map {
            if out.len() >= 64 {
                break;
            }
            let next_prefix = if prefix.is_empty() {
                k.clone()
            } else {
                format!("{prefix}.{k}")
            };
            match v {
                Value::Bool(b) => {
                    out.insert((next_prefix, format!("b:{b}")));
                }
                Value::String(s) if s.len() <= 32 => {
                    out.insert((next_prefix, format!("s:{}", s.to_ascii_lowercase())));
                }
                Value::Number(num) => {
                    if let Some(u) = num.as_u64()
                        && u <= 999
                    {
                        out.insert((next_prefix, format!("n:{u}")));
                    }
                }
                Value::Object(_) => {
                    collect_item_observations(v, &next_prefix, depth + 1, out);
                }
                Value::Array(inner) if depth < 2 => {
                    let star_prefix = format!("{next_prefix}.*");
                    for elem in inner.iter().take(200) {
                        if out.len() >= 64 {
                            break;
                        }
                        if elem.is_object() {
                            collect_item_observations(elem, &star_prefix, depth + 1, out);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

#[derive(Clone, Copy)]
enum PathSeg<'a> {
    Key(&'a str),
    Index(usize),
}

enum OwnedPathSeg {
    Key(String),
    Index(usize),
}

fn find_best_array<'a>(
    val: &'a Value,
    depth: usize,
    cur_path: &mut Vec<PathSeg<'a>>,
    best_weight: &mut usize,
    best_score: &mut (usize, usize),
    best_path: &mut Vec<PathSeg<'a>>,
) -> (usize, usize) {
    match val {
        Value::Array(arr) => {
            let mut subtree_bytes = 2usize.saturating_add(arr.len().saturating_sub(1));
            let mut max_trimmable_child = 0usize;
            for (idx, item) in arr.iter().enumerate() {
                cur_path.push(PathSeg::Index(idx));
                let (child_bytes, child_trimmable) = find_best_array(
                    item,
                    depth + 1,
                    cur_path,
                    best_weight,
                    best_score,
                    best_path,
                );
                subtree_bytes = subtree_bytes.saturating_add(child_bytes);
                max_trimmable_child = max_trimmable_child.max(child_trimmable);
                cur_path.pop();
            }
            let mut my_trimmable = max_trimmable_child;
            // Prefer trimming multi-element inner arrays when a small outer array (<= 4 items)
            // still has trimmable children (so `[first, outlier]` keeps both parents while
            // trimming their inner lists), or when a single child holds > 50% of this array's weight.
            if arr.len() > 1 {
                my_trimmable = my_trimmable.max(subtree_bytes);
                let prefer_inner = max_trimmable_child > subtree_bytes / 2
                    || (arr.len() <= 4 && max_trimmable_child > 0);
                if !prefer_inner {
                    let score = (subtree_bytes, depth);
                    if score > *best_score {
                        *best_score = score;
                        *best_weight = subtree_bytes;
                        best_path.clone_from(cur_path);
                    }
                }
            }
            (subtree_bytes, my_trimmable)
        }
        Value::Object(map) => {
            let mut subtree_bytes = 2usize.saturating_add(map.len().saturating_sub(1));
            let mut max_trimmable_child = 0usize;
            for (k, child) in map {
                cur_path.push(PathSeg::Key(k.as_str()));
                let (child_bytes, child_trimmable) = find_best_array(
                    child,
                    depth + 1,
                    cur_path,
                    best_weight,
                    best_score,
                    best_path,
                );
                subtree_bytes = subtree_bytes
                    .saturating_add(estimate_json_string_bytes(k))
                    .saturating_add(1)
                    .saturating_add(child_bytes);
                max_trimmable_child = max_trimmable_child.max(child_trimmable);
                cur_path.pop();
            }
            (subtree_bytes, max_trimmable_child)
        }
        Value::Null | Value::Bool(true) => (4, 0),
        Value::Bool(false) => (5, 0),
        Value::Number(n) => (estimate_json_number_bytes(n), 0),
        Value::String(s) => (estimate_json_string_bytes(s), 0),
    }
}

fn get_value_at_path_mut<'a>(
    mut cur: &'a mut Value,
    path: &[OwnedPathSeg],
) -> Option<&'a mut Value> {
    for seg in path {
        cur = match (cur, seg) {
            (Value::Object(map), OwnedPathSeg::Key(k)) => map.get_mut(k)?,
            (Value::Array(arr), OwnedPathSeg::Index(i)) => arr.get_mut(*i)?,
            _ => return None,
        };
    }
    Some(cur)
}

fn format_json_path(path: &[PathSeg<'_>]) -> String {
    let mut out = String::new();
    for seg in path {
        match seg {
            PathSeg::Key(k) => {
                out.push('.');
                out.push_str(k);
            }
            PathSeg::Index(i) => {
                out.push('[');
                out.push_str(&i.to_string());
                out.push(']');
            }
        }
    }
    out
}

/// Estimates the serialized byte length of a JSON string without allocating,
/// accounting for enclosing quotes and escaped characters.
fn estimate_json_string_bytes(s: &str) -> usize {
    let mut bytes = 2usize.saturating_add(s.len());
    for b in s.bytes() {
        match b {
            b'"' | b'\\' | b'\n' | b'\r' | b'\t' | 0x08 | 0x0c => {
                bytes = bytes.saturating_add(1);
            }
            0x00..=0x1f => {
                bytes = bytes.saturating_add(5);
            }
            _ => {}
        }
    }
    bytes
}

/// Estimates the serialized byte length of a JSON number without heap allocation.
fn estimate_json_number_bytes(n: &serde_json::Number) -> usize {
    if let Some(u) = n.as_u64() {
        if u == 0 { 1 } else { (u.ilog10() as usize) + 1 }
    } else if let Some(i) = n.as_i64() {
        let abs = i.unsigned_abs();
        let digits = if abs == 0 {
            1
        } else {
            (abs.ilog10() as usize) + 1
        };
        digits + usize::from(i < 0)
    } else {
        8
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
        Value::String(s) => {
            if let std::borrow::Cow::Owned(redacted) = super::redact::redact_secrets(s) {
                *s = redacted;
            }
            if s.len() >= super::base64::MIN_RUN
                && let std::borrow::Cow::Owned(elided) = super::base64::elide(s)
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
