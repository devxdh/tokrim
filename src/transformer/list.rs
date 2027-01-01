//! Compacts tabular `gh` list outputs (`pr list`, `issue list`, `run list`, `pr checks`, `search`).
//!
//! `gh` separates columns with tabs when piped. For list tables, this module trims each
//! cell, shortens RFC3339 timestamps to `YYYY-MM-DD`, and joins columns with ` | `.
//! For `gh pr checks`, passing and skipped checks are summarized into counts while any
//! failing, pending, or cancelled checks keep their full row and job URL.

use crate::transformer::{TransformContext, TransformResult, Transformer, split_multi_space};

/// Compacts tabular `gh` list and check outputs into concise lines.
pub struct ListTransformer;

impl Transformer for ListTransformer {
    fn transform(&self, input: &[u8], ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        if text.trim().is_empty() {
            return TransformResult {
                output: Vec::new(),
                compacted: !input.is_empty(),
            };
        }

        let out = if is_pr_checks(ctx) {
            compact_pr_checks(text)
        } else if ctx.tool == "kubectl" {
            compact_whitespace_table(text)
        } else if ctx.tool == "docker" {
            compact_docker_table(text)
        } else if ctx.tool == "git"
            && crate::router::git_positional_subcommands(ctx.args).0 == "branch"
        {
            compact_git_branches(text)
        } else if ctx.tool == "glab" {
            compact_glab_table(text)
        } else {
            compact_table(text)
        };

        let compacted = out.len() != input.len() || out.as_bytes() != input;
        TransformResult {
            output: out.into_bytes(),
            compacted,
        }
    }
}

/// Returns true when the command is `gh pr checks`.
fn is_pr_checks(ctx: &TransformContext<'_>) -> bool {
    ctx.tool == "gh" && crate::router::gh_positional_subcommands(ctx.args) == ("pr", "checks")
}

/// Summarizes passing/skipped checks into counts while keeping any failing,
/// pending, or cancelled checks in full (including their Actions job URL).
fn compact_pr_checks(text: &str) -> String {
    let mut passed = 0usize;
    let mut skipped = 0usize;
    let mut attention_rows = Vec::new();

    for line in text.lines() {
        let cols: Vec<&str> = line
            .split('\t')
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .collect();
        if cols.len() < 2 {
            if !cols.is_empty() {
                attention_rows.push(cols.join(" | "));
            }
            continue;
        }
        match cols[1].to_ascii_lowercase().as_str() {
            "pass" => passed += 1,
            "skipping" | "neutral" => skipped += 1,
            _ => attention_rows.push(cols.join(" | ")),
        }
    }

    let mut out = String::new();
    for row in &attention_rows {
        out.push_str(row);
        out.push('\n');
    }

    let mut summary_parts = Vec::new();
    if passed > 0 {
        summary_parts.push(format!("{} passed", passed));
    }
    if skipped > 0 {
        summary_parts.push(format!("{} skipped", skipped));
    }
    if !attention_rows.is_empty() {
        summary_parts.push(format!("{} attention", attention_rows.len()));
    }
    if summary_parts.is_empty() {
        out.push_str("Checks: 0 passed\n");
    } else {
        out.push_str("Checks: ");
        out.push_str(&summary_parts.join(", "));
        out.push('\n');
    }
    out
}

/// Formats tab-separated list rows into ` | `-delimited lines with date-only timestamps.
/// Omits a redundant `OPEN` column when every row in a >=3-row list is `OPEN`.
fn compact_table(text: &str) -> String {
    let rows: Vec<Vec<&str>> = text
        .lines()
        .map(|line| {
            line.split('\t')
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .map(compact_list_cell)
                .collect::<Vec<_>>()
        })
        .filter(|cols| !cols.is_empty())
        .collect();

    // Omit uniform `OPEN` state column on >= 3-row `gh pr list` / `gh issue list` output.
    let drop_open_col = if rows.len() >= 3 && rows[0].len() >= 3 {
        let open_idx = rows[0].iter().position(|c| c.eq_ignore_ascii_case("OPEN"));
        open_idx.filter(|&idx| {
            rows.iter()
                .all(|r| r.get(idx).is_some_and(|c| c.eq_ignore_ascii_case("OPEN")))
        })
    } else {
        None
    };

    let mut out = String::with_capacity(text.len());
    if drop_open_col.is_some() {
        out.push_str(&format!("({} open)\n", rows.len()));
    }
    for cols in rows {
        let kept: Vec<&str> = cols
            .into_iter()
            .enumerate()
            .filter_map(|(idx, c)| {
                if drop_open_col == Some(idx) {
                    None
                } else {
                    Some(c)
                }
            })
            .collect();
        // Keep tab delimiter so rows never grow wider than upstream gh output.
        out.push_str(&kept.join("\t"));
        out.push('\n');
    }
    out
}

/// Formats `glab` tab-separated lists while dropping duplicate `Name == Tag` or
/// `!id` prefixes (`!4785 | group/proj!4785`), verbose `"about "` age prefixes, and
/// shortening relative ages (`2 days ago` -> `2d ago`). Uses `\t` delimiters so
/// rows never grow wider than upstream output.
fn compact_glab_table(text: &str) -> String {
    let raw_lines: Vec<&str> = text
        .lines()
        .map(str::trim_end)
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !(t.starts_with("Showing ") && t.contains(" on "))
        })
        .collect();
    let has_tabs = raw_lines.iter().any(|l| l.contains('\t'));

    let mut rows: Vec<Vec<String>> = Vec::new();
    for line in &raw_lines {
        let mut cols: Vec<String> = if has_tabs {
            line.split('\t')
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .map(|c| c.strip_prefix("about ").unwrap_or(c))
                .map(compact_list_cell)
                .map(shorten_relative_age)
                .collect()
        } else {
            let parts = split_multi_space(line.trim());
            if parts.len() >= 2 {
                parts
                    .into_iter()
                    .map(|c| c.strip_prefix("about ").unwrap_or(c))
                    .map(compact_list_cell)
                    .map(shorten_relative_age)
                    .collect()
            } else {
                vec![shorten_paren_age(line.trim())]
            }
        };
        if cols.len() >= 2 && (cols[0] == cols[1] || cols[1].ends_with(&cols[0])) {
            cols.remove(0);
        }
        if !cols.is_empty() {
            rows.push(cols);
        }
    }

    // Factor a shared `group/project!` or `group/project#` prefix across >= 3 rows.
    let mut out = String::with_capacity(text.len());
    if rows.len() >= 3
        && let Some(prefix) = rows[0].first().and_then(|first_col| {
            let sep_pos = first_col.rfind(['!', '#'])?;
            let p = &first_col[..=sep_pos];
            (p.len() >= 4
                && p.contains('/')
                && rows
                    .iter()
                    .all(|r| r.first().is_some_and(|c| c.starts_with(p))))
            .then(|| p.to_string())
        })
    {
        let prefix_len = prefix.len();
        out.push_str(&format!("({prefix})\n"));
        for r in &mut rows {
            if let Some(c0) = r.first_mut() {
                let rest = c0[prefix_len..].to_string();
                *c0 = rest;
            }
        }
    }

    // Drop a uniform `open` / `opened` state column across >= 3 rows (note it once in header).
    let drop_open_col = if rows.len() >= 3 {
        let width = rows[0].len();
        (width >= 3).then_some(()).and_then(|()| {
            (0..width).find(|&idx| {
                rows.iter().all(|r| {
                    r.get(idx)
                        .is_some_and(|c| matches!(c.as_str(), "open" | "opened"))
                })
            })
        })
    } else {
        None
    };

    for cols in rows {
        let kept: Vec<&str> = cols
            .iter()
            .enumerate()
            .filter_map(|(idx, c)| (drop_open_col != Some(idx)).then_some(c.as_str()))
            .collect();
        out.push_str(&kept.join("\t"));
        out.push('\n');
    }
    out
}

/// Shortens `(about 2 days ago)` / `(created 2 days ago)` inside free-form `glab ci list` lines.
fn shorten_paren_age(line: &str) -> String {
    let Some(open) = line.rfind('(') else {
        return line.to_string();
    };
    let Some(rel_close) = line[open + 1..].find(')') else {
        return line.to_string();
    };
    let close = open + 1 + rel_close;
    let inner = line[open + 1..close].trim();
    let stripped = inner
        .strip_prefix("created ")
        .or_else(|| inner.strip_prefix("updated "))
        .unwrap_or(inner);
    let stripped = stripped.strip_prefix("about ").unwrap_or(stripped);
    let short = shorten_relative_age(stripped);
    if short == inner {
        line.to_string()
    } else {
        format!("{}({short}){}", &line[..open], &line[close + 1..])
    }
}

fn shorten_relative_age(cell: &str) -> String {
    let rest = cell.strip_suffix(" ago");
    let Some(body) = rest else {
        return cell.to_string();
    };
    let mut parts = body.split_whitespace();
    let (Some(num), Some(unit), None) = (parts.next(), parts.next(), parts.next()) else {
        return cell.to_string();
    };
    if !num.bytes().all(|b| b.is_ascii_digit()) {
        return cell.to_string();
    }
    let short = match unit {
        "second" | "seconds" => "s",
        "minute" | "minutes" => "m",
        "hour" | "hours" => "h",
        "day" | "days" => "d",
        "week" | "weeks" => "w",
        "month" | "months" => "mo",
        "year" | "years" => "y",
        _ => return cell.to_string(),
    };
    format!("{num}{short} ago")
}

/// Formats space-padded tables (`kubectl get`, `kubectl events`, `kubectl top`):
/// - On `kubectl get pods` with >= 6 healthy `Running` (`n/n`, `0` restarts) pods, folds healthy
///   rows into a concise summary line while keeping every unhealthy/restarting pod verbatim.
/// - On `kubectl events`, deduplicates identical `(TYPE, REASON, OBJECT, MESSAGE)` rows with `(xN)`.
/// - Otherwise collapses multi-space padding into ` | `.
fn compact_whitespace_table(text: &str) -> String {
    let lines: Vec<Vec<&str>> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(split_multi_space)
        .filter(|cols| !cols.is_empty())
        .collect();
    if lines.is_empty() {
        return String::new();
    }

    // Detect `kubectl get pods` table (`NAME | READY | STATUS | RESTARTS | AGE`).
    let header = &lines[0];
    if let (Some(ready_i), Some(status_i), Some(restarts_i)) = (
        header.iter().position(|&c| c == "READY"),
        header.iter().position(|&c| c == "STATUS"),
        header.iter().position(|&c| c == "RESTARTS"),
    ) {
        let mut healthy = 0usize;
        let mut attention: Vec<&Vec<&str>> = Vec::new();
        for row in &lines[1..] {
            let is_healthy = row.get(status_i) == Some(&"Running")
                && row
                    .get(restarts_i)
                    .is_some_and(|r| r.split_whitespace().next() == Some("0"))
                && row.get(ready_i).is_some_and(|rd| {
                    rd.split_once('/')
                        .is_some_and(|(a, b)| !a.is_empty() && a == b && a != "0")
                });
            if is_healthy {
                healthy += 1;
            } else {
                attention.push(row);
            }
        }
        if healthy >= 4 {
            let mut out = String::new();
            if !attention.is_empty() {
                out.push_str(&header.join(" | "));
                out.push('\n');
                for row in attention {
                    out.push_str(&row.join(" | "));
                    out.push('\n');
                }
            }
            out.push_str(&format!("ok: {healthy} Running pods (0 restarts)\n"));
            return out;
        }
    }

    // Detect `kubectl events` table (`[NAMESPACE | ]LAST SEEN | TYPE | REASON | OBJECT | MESSAGE`).
    if header.contains(&"REASON") && header.contains(&"MESSAGE") {
        let last_seen_i = header.iter().position(|&c| c == "LAST SEEN");
        let type_i = header.iter().position(|&c| c == "TYPE");
        let reason_i = header.iter().position(|&c| c == "REASON");
        let msg_i = header.iter().position(|&c| c == "MESSAGE");
        let mut out = String::with_capacity(text.len() / 2);
        out.push_str(&header.join(" | "));
        out.push('\n');
        let mut groups: Vec<(String, String, usize)> = Vec::new();
        for row in &lines[1..] {
            let age_idx = last_seen_i.unwrap_or(0);
            let age = row.get(age_idx).copied().unwrap_or("");
            let is_normal = type_i.and_then(|i| row.get(i)).copied() == Some("Normal");
            // Keep Warning/Error events exact; normalize volatile pod suffixes on Normal events
            // while preserving NAMESPACE when `-A` is used.
            let key = if is_normal
                && let (Some(ri), Some(mi)) = (reason_i, msg_i)
                && let (Some(reason), Some(msg)) = (row.get(ri), row.get(mi))
            {
                let norm_msg = crate::transformer::normalize_diag_signature(msg);
                if age_idx > 0
                    && let Some(ns) = row.first()
                {
                    format!("{ns} | Normal | {reason} | {norm_msg}")
                } else {
                    format!("Normal | {reason} | {norm_msg}")
                }
            } else {
                row.iter()
                    .enumerate()
                    .filter(|&(idx, _)| idx != age_idx)
                    .map(|(_, c)| *c)
                    .collect::<Vec<_>>()
                    .join(" | ")
            };
            if let Some((_, _, count)) = groups.iter_mut().find(|(_, k, _)| k == &key) {
                *count += 1;
            } else {
                groups.push((age.to_string(), key, 1));
            }
        }
        for (age, key, count) in groups {
            if count > 1 {
                out.push_str(&format!("{age} | {key} (x{count})\n"));
            } else {
                out.push_str(&format!("{age} | {key}\n"));
            }
        }
        return out;
    }

    // Detect `kubectl api-resources` table (`NAME | SHORTNAMES | APIVERSION | NAMESPACED | KIND`).
    // Slice using header column byte offsets so empty `SHORTNAMES` cells don't shift `NAMESPACED`
    // into `APIVERSION`.
    if header.contains(&"APIVERSION") && header.contains(&"KIND") && lines.len() >= 6 {
        let raw_non_empty: Vec<&str> = text
            .lines()
            .map(str::trim_end)
            .filter(|l| !l.trim().is_empty())
            .collect();
        let col_starts = raw_non_empty
            .first()
            .map(|h| fixed_column_starts(h))
            .unwrap_or_default();
        let name_col = col_starts.iter().position(|(name, _)| *name == "NAME");
        let ver_col = col_starts
            .iter()
            .position(|(name, _)| *name == "APIVERSION");
        if let (Some(ni), Some(vi)) = (name_col, ver_col) {
            let mut by_ver: Vec<(String, Vec<String>)> = Vec::new();
            for raw_row in raw_non_empty.iter().skip(1) {
                let name = slice_fixed_col(raw_row, &col_starts, ni);
                let ver = slice_fixed_col(raw_row, &col_starts, vi);
                let ver = if ver.is_empty() { "?" } else { ver };
                if name.is_empty() {
                    continue;
                }
                if let Some((_, names)) = by_ver.iter_mut().find(|(v, _)| v == ver) {
                    names.push(name.to_string());
                } else {
                    by_ver.push((ver.to_string(), vec![name.to_string()]));
                }
            }
            if !by_ver.is_empty() && by_ver.len() * 2 <= raw_non_empty.len() {
                let mut out = String::with_capacity(text.len() / 2);
                for (ver, names) in by_ver {
                    out.push_str(&format!("{ver}: {}\n", names.join(", ")));
                }
                return out;
            }
        }
    }

    let mut out = String::with_capacity(text.len());
    for cols in lines {
        out.push_str(&cols.join(" | "));
        out.push('\n');
    }
    out
}

/// Finds `(column_name, byte_start)` offsets in a fixed-width header row separated by `>= 2` spaces.
fn fixed_column_starts(header_line: &str) -> Vec<(&str, usize)> {
    let bytes = header_line.as_bytes();
    let mut cols = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i] == b' ' {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let start = i;
        while i < bytes.len() {
            if bytes[i] == b' ' && bytes.get(i + 1) == Some(&b' ') {
                break;
            }
            i += 1;
        }
        cols.push((header_line[start..i].trim(), start));
    }
    cols
}

/// Extracts the trimmed value of column `col_idx` from a fixed-width table row.
fn slice_fixed_col<'a>(row: &'a str, col_starts: &[(&str, usize)], col_idx: usize) -> &'a str {
    let start = col_starts[col_idx].1;
    if start >= row.len() || !row.is_char_boundary(start) {
        return "";
    }
    let end = col_starts
        .get(col_idx + 1)
        .map(|&(_, next_s)| next_s.min(row.len()))
        .unwrap_or(row.len());
    let mut safe_end = end;
    while safe_end > start && !row.is_char_boundary(safe_end) {
        safe_end -= 1;
    }
    row[start..safe_end].trim()
}

/// Formats `docker images` / `docker ps` / `docker network ls` / `docker volume ls` tables:
/// - Header-only `docker ps` becomes `0 containers`.
/// - Anonymous 64-hex `docker volume ls` IDs fold into a summary while named volumes stay intact.
/// - `docker images` drops `CONTENT SIZE` and deduplicates `@sha256:<same-id>`.
fn compact_docker_table(text: &str) -> String {
    let raw_lines: Vec<Vec<&str>> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(split_multi_space)
        .filter(|cols| !cols.is_empty())
        .collect();
    if raw_lines.is_empty() {
        return String::new();
    }

    // Empty `docker ps` (header only).
    if raw_lines.len() == 1 && raw_lines[0].first() == Some(&"CONTAINER ID") {
        return "0 containers\n".to_string();
    }

    // `docker volume ls`: fold 64-hex anonymous volume hashes, keep all named volumes.
    if raw_lines[0].first() == Some(&"DRIVER") && raw_lines[0].get(1) == Some(&"VOLUME NAME") {
        let mut out = String::new();
        let mut anon_count = 0usize;
        let mut anon_sample = String::new();
        for row in &raw_lines[1..] {
            let driver = row.first().copied().unwrap_or("");
            let name = row.get(1).copied().unwrap_or("");
            if name.len() == 64 && name.bytes().all(|b| b.is_ascii_hexdigit()) {
                anon_count += 1;
                if anon_sample.is_empty() {
                    anon_sample = name[..12].to_string();
                }
            } else {
                out.push_str(&format!("{driver} | {name}\n"));
            }
        }
        if anon_count > 0 {
            out.push_str(&format!(
                "{anon_count} anonymous volume(s) (e.g. {anon_sample}...)\n"
            ));
        }
        return if out.is_empty() {
            "0 volumes\n".to_string()
        } else {
            out
        };
    }

    let mut out = String::with_capacity(text.len() / 2);
    let mut drop_content_size: Option<usize> = None;
    let mut is_images_header = false;

    for cols in raw_lines {
        if drop_content_size.is_none() && cols[0] == "IMAGE" {
            is_images_header = true;
            drop_content_size = cols.iter().position(|&c| c == "CONTENT SIZE");
        }
        let mut cleaned: Vec<String> = Vec::with_capacity(cols.len());
        let id_col = if is_images_header {
            cols.get(1).copied().unwrap_or("")
        } else {
            ""
        };
        for (idx, c) in cols.into_iter().enumerate() {
            if c == "EXTRA" || c.is_empty() || drop_content_size == Some(idx) {
                continue;
            }
            if is_images_header && idx == 0 {
                cleaned.push(shorten_or_dedupe_sha256(c, id_col));
            } else {
                cleaned.push(shorten_sha256_ref(c));
            }
        }
        let sep = if is_images_header { " " } else { " | " };
        out.push_str(&cleaned.join(sep));
        out.push('\n');
    }
    out
}

fn shorten_or_dedupe_sha256(cell: &str, id_col: &str) -> String {
    if let Some((repo, hex)) = cell.split_once("@sha256:")
        && hex.len() >= 12
        && hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        if !id_col.is_empty() && hex.starts_with(id_col) {
            return repo.to_string();
        }
        return format!("{repo}@sha256:{}", &hex[..12]);
    }
    cell.to_string()
}

fn shorten_sha256_ref(cell: &str) -> String {
    if let Some((repo, hex)) = cell.split_once("@sha256:")
        && hex.len() > 12
        && hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return format!("{repo}@sha256:{}", &hex[..12]);
    }
    cell.to_string()
}

/// Keeps all local branches (preserving `*` current marker) and omits `remotes/<r>/<name>`
/// rows whose `<name>` is already listed locally, appending a single synced count instead.
fn compact_git_branches(text: &str) -> String {
    let mut locals: Vec<String> = Vec::new();
    let mut local_names: Vec<String> = Vec::new();
    let mut remote_only: Vec<String> = Vec::new();
    let mut synced_remotes = 0usize;

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("remotes/") {
            if rest.contains(" -> ") {
                continue;
            }
            let short = rest.split_once('/').map(|(_, b)| b).unwrap_or(rest);
            if local_names.iter().any(|l| l == short) {
                synced_remotes += 1;
            } else {
                remote_only.push(trimmed.to_string());
            }
        } else {
            let stripped = trimmed
                .strip_prefix("* ")
                .or_else(|| trimmed.strip_prefix("+ "))
                .unwrap_or(trimmed);
            let name = stripped.split_whitespace().next().unwrap_or("");
            if !name.is_empty() {
                local_names.push(name.to_string());
            }
            locals.push(trimmed.to_string());
        }
    }

    let mut out = String::with_capacity(text.len());
    for b in &locals {
        out.push_str(b);
        out.push('\n');
    }
    // Group remote-only branches under `remotes/<remote>:` instead of repeating the prefix per line.
    let mut grouped_remotes: Vec<(String, Vec<String>)> = Vec::new();
    for r in &remote_only {
        if let Some(rest) = r.strip_prefix("remotes/")
            && let Some((remote, branch)) = rest.split_once('/')
        {
            if let Some((_, list)) = grouped_remotes.iter_mut().find(|(rm, _)| rm == remote) {
                list.push(branch.to_string());
            } else {
                grouped_remotes.push((remote.to_string(), vec![branch.to_string()]));
            }
        } else {
            out.push_str(r);
            out.push('\n');
        }
    }
    for (remote, branches) in &grouped_remotes {
        out.push_str(&format!("remotes/{remote}: {}\n", branches.join(", ")));
    }
    if synced_remotes > 0 {
        out.push_str(&format!("(remotes: {synced_remotes} synced)\n"));
    }
    out
}

/// Trims RFC3339 timestamps (`YYYY-MM-DDTHH:MM:SSZ`) down to the date (`YYYY-MM-DD`)
/// so list tables stay compact without dropping any column.
fn compact_list_cell(cell: &str) -> &str {
    let b = cell.as_bytes();
    let has_iso_date = b.len() >= 20
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && b[0..4].iter().all(u8::is_ascii_digit)
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[8..10].iter().all(u8::is_ascii_digit);
    if has_iso_date {
        let has_tz = b.ends_with(b"Z")
            || (b.len() >= 25
                && matches!(b[b.len() - 6], b'+' | b'-')
                && b[b.len() - 3] == b':'
                && b[b.len() - 5..b.len() - 3].iter().all(u8::is_ascii_digit)
                && b[b.len() - 2..].iter().all(u8::is_ascii_digit));
        if has_tz {
            return &cell[..10];
        }
    }
    cell
}
