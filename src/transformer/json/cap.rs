//! Byte-budget trimming for oversized JSON arrays and strings.

use serde_json::Value;

pub(super) fn shrink_heaviest_array(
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
pub(super) fn shrink_longest_string(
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
