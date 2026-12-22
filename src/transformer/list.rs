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
fn compact_table(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let cols: Vec<&str> = line
            .split('\t')
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(compact_list_cell)
            .collect();
        if !cols.is_empty() {
            out.push_str(&cols.join(" | "));
            out.push('\n');
        }
    }
    out
}

/// Formats `glab` tab-separated lists while dropping duplicate `Name == Tag` or
/// `!id` prefixes (`!4785 | group/proj!4785`) and verbose `"about "` age prefixes.
fn compact_glab_table(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let mut cols: Vec<&str> = line
            .split('\t')
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(|c| c.strip_prefix("about ").unwrap_or(c))
            .map(compact_list_cell)
            .collect();
        if cols.len() >= 2 && (cols[0] == cols[1] || cols[1].ends_with(cols[0])) {
            cols.remove(0);
        }
        if !cols.is_empty() {
            out.push_str(&cols.join(" | "));
            out.push('\n');
        }
    }
    out
}

/// Formats space-padded tables (`kubectl get`, `kubectl events`, `kubectl top`)
/// by splitting on runs of two or more spaces and joining columns with ` | `.
fn compact_whitespace_table(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cols = split_multi_space(trimmed);
        if !cols.is_empty() {
            out.push_str(&cols.join(" | "));
            out.push('\n');
        }
    }
    out
}

/// Formats `docker images` / `docker ps` / `docker network ls` tables by collapsing
/// huge column padding, shortening 64-hex `@sha256:` digests to 12 hex chars, and
/// omitting redundant `CONTENT SIZE` and duplicate `@sha256:<id>` suffixes on `docker images`.
fn compact_docker_table(text: &str) -> String {
    let mut out = String::with_capacity(text.len() / 2);
    let mut drop_content_size: Option<usize> = None;
    let mut is_images_header = false;

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cols = split_multi_space(trimmed);
        if cols.is_empty() {
            continue;
        }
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
    if b.len() >= 20
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && b.ends_with(b"Z")
        && b[0..4].iter().all(u8::is_ascii_digit)
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[8..10].iter().all(u8::is_ascii_digit)
    {
        return &cell[..10];
    }
    cell
}
