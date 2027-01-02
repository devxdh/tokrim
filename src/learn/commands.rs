//! Shell command normalization, balancing, and path-label helpers for `tkr learn`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::init;
use crate::sessions::SessionMeta;
use crate::transformer::redact;

/// Normalizes a raw shell command to a stable, readable pattern for grouping mistakes.
///
/// Strips wrapper prefixes (`TOKRIM_HOOK=1`, `tkr`, `rtk`), leading `cd <dir> &&`,
/// safe stderr redirects, and trailing `| head`/`| tail` slices while preserving the
/// command binary, subcommand, and meaningful flags.
pub fn normalize_command(raw: &str) -> String {
    let mut s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    // Strip accidental outer JSON quote when transcripts double-encode heredoc commands.
    if s.starts_with('"') {
        s = s.trim_start_matches('"').trim();
    }
    let owned_unescaped = if s.contains("\\n") {
        s.replace("\\n", " ")
    } else {
        String::new()
    };
    if !owned_unescaped.is_empty() {
        s = owned_unescaped.trim();
    }
    // Strip leading `cd <dir> &&` chains.
    while let Some(rest) = s.strip_prefix("cd ") {
        if let Some((_, after)) = rest.split_once("&&") {
            s = after.trim();
        } else {
            break;
        }
    }
    // Keep only first segment if chained with `&&` or `;` when comparing command verbs.
    if let Some((first, _)) = s.split_once("&&") {
        s = first.trim();
    }
    if let Some((first, _)) = s.split_once(';') {
        s = first.trim();
    }
    // Strip trailing unquoted shell comment (`cmd arg # note`).
    if let Some(comment_pos) = find_inline_comment(s) {
        s = s[..comment_pos].trim();
    }
    // Repeatedly strip harmless stderr redirects, `|| true`, and pipe slicers until fixed point.
    loop {
        let before = s;
        for suffix in ["2>&1", "2>/dev/null", "|| true", "|| :"] {
            if let Some(trimmed) = s.strip_suffix(suffix) {
                s = trimmed.trim();
            }
        }
        if let Some((left, right)) = s.rsplit_once('|') {
            let r = right.trim();
            if r.starts_with("head") || r.starts_with("tail") || r.starts_with("tkr pipe") {
                s = left.trim();
            }
        }
        if s == before {
            break;
        }
    }

    let tokens: Vec<&str> = s.split_whitespace().collect();
    let mut i = 0usize;
    while i < tokens.len() {
        let tok = tokens[i];
        if tok == "TOKRIM_HOOK=1"
            || tok == "TOKRIM_BYPASS=1"
            || tok == "--hook"
            || (tok.contains('=') && is_env_assignment(tok))
        {
            i += 1;
            continue;
        }
        if tok == "tkr" || tok == "rtk" {
            i += 1;
            continue;
        }
        if tok == "--max-bytes" || tok == "--session" {
            i += 2;
            continue;
        }
        if tok.starts_with("--max-bytes=") || tok.starts_with("--session=") {
            i += 1;
            continue;
        }
        break;
    }

    let mut clean: Vec<String> = Vec::new();
    for tok in &tokens[i..] {
        if clean.len() >= 6 {
            break;
        }
        let redacted = redact::redact_secrets_always(tok);
        let t = redacted.as_ref();
        if t.starts_with("/tmp/") || t.starts_with("/var/tmp/") {
            clean.push("<tmp>".to_string());
        } else if t.len() >= 32 && t.bytes().all(|b| b.is_ascii_hexdigit()) {
            clean.push("<sha>".to_string());
        } else {
            clean.push(t.to_string());
        }
    }
    while clean.last().is_some_and(|t| t == "--") {
        clean.pop();
    }
    clean.join(" ")
}

pub(super) fn select_balanced_sessions(
    all: Vec<SessionMeta>,
    max_total: usize,
) -> Vec<SessionMeta> {
    if all.len() <= max_total {
        return all;
    }
    let mut by_agent: BTreeMap<String, Vec<SessionMeta>> = BTreeMap::new();
    for m in all {
        by_agent.entry(m.agent.clone()).or_default().push(m);
    }
    let mut selected: Vec<SessionMeta> = Vec::with_capacity(max_total);
    let mut idx = 0usize;
    while selected.len() < max_total {
        let mut added_any = false;
        for list in by_agent.values() {
            if let Some(m) = list.get(idx) {
                selected.push(m.clone());
                added_any = true;
                if selected.len() >= max_total {
                    break;
                }
            }
        }
        if !added_any {
            break;
        }
        idx += 1;
    }
    selected.sort_by_key(|a| std::cmp::Reverse(a.updated_unix_s));
    selected
}

pub fn has_top_level_chain(raw: &str) -> bool {
    let mut s = raw.trim();
    if s.starts_with("set -e") || s.contains('\n') {
        return true;
    }
    while let Some(rest) = s.strip_prefix("cd ") {
        if let Some((_, after)) = rest.split_once("&&") {
            s = after.trim();
        } else {
            break;
        }
    }
    let mut in_single = false;
    let mut in_double = false;
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\'' if !in_double => in_single = !in_single,
            b'"' if !in_single => in_double = !in_double,
            b'&' if !in_single && !in_double && bytes.get(i + 1) == Some(&b'&') => return true,
            b';' if !in_single && !in_double => return true,
            _ => {}
        }
        i += 1;
    }
    false
}

/// Returns `true` only when `ok_cmd` is a genuine substitution or flag fix for `fail_cmd`.
pub(super) fn is_real_command_swap(fail_cmd: &str, ok_cmd: &str, syntax_or_missing: bool) -> bool {
    let fail_fam = command_family(fail_cmd);
    let ok_fam = command_family(ok_cmd);
    let fail_toks: Vec<&str> = fail_cmd.split_whitespace().collect();
    let ok_toks: Vec<&str> = ok_cmd.split_whitespace().collect();
    let Some(&fail_bin) = fail_toks.first() else {
        return false;
    };
    let Some(&ok_bin) = ok_toks.first() else {
        return false;
    };

    if fail_bin != ok_bin && fail_fam != "other" && fail_fam == ok_fam {
        let f_sub = fail_toks.get(1).copied().unwrap_or("");
        let o_has_sub = !f_sub.is_empty() && ok_toks.contains(&f_sub);
        let runner_pair = matches!(
            (fail_bin, ok_bin),
            ("npm", "pnpm" | "yarn" | "bun")
                | ("pnpm", "npm" | "yarn" | "bun")
                | ("yarn", "npm" | "pnpm" | "bun")
                | ("pytest", "uv" | "python3" | "python")
                | ("pip" | "pip3", "uv")
                | ("python", "python3" | "uv")
                | ("python3", "uv")
                | ("grep", "rg")
                | ("find", "fd" | "rg")
        );
        return runner_pair
            && (o_has_sub || fail_bin == "pytest" || fail_bin == "grep" || fail_bin == "find");
    }

    if fail_bin == ok_bin {
        let f_sub = fail_toks.get(1).copied().unwrap_or("");
        let o_sub = ok_toks.get(1).copied().unwrap_or("");
        if f_sub != o_sub {
            return false;
        }
        return syntax_or_missing || ok_cmd.starts_with(fail_cmd);
    }

    false
}

fn find_inline_comment(s: &str) -> Option<usize> {
    let mut in_single = false;
    let mut in_double = false;
    let mut prev_ws = true;
    for (idx, ch) in s.char_indices() {
        match ch {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '#' if !in_single && !in_double && prev_ws => return Some(idx),
            _ => {}
        }
        prev_ws = ch.is_whitespace();
    }
    None
}

fn is_env_assignment(tok: &str) -> bool {
    let Some((k, _)) = tok.split_once('=') else {
        return false;
    };
    !k.is_empty()
        && k.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

pub(super) fn is_trivial_shell(norm: &str) -> bool {
    matches!(
        norm,
        "ls" | "pwd" | "echo" | "true" | "false" | "clear" | "whoami" | "date"
    ) || norm.starts_with("echo ")
        || norm.starts_with("python3 -c ")
        || norm.starts_with("python -c ")
        || norm.starts_with("set -e")
        || norm.starts_with("set -euo")
        || norm.contains("<<'")
        || norm.contains("<<\"")
        || norm.contains("<<EOF")
        || norm.contains("<<PY")
        || norm.contains("<<'EOF'")
        || norm.contains("<<'PY'")
}

fn first_token(s: &str) -> &str {
    s.split_whitespace().next().unwrap_or("")
}

fn command_family(norm: &str) -> &'static str {
    let bin = first_token(norm);
    match bin {
        "npm" | "npx" | "pnpm" | "yarn" | "bun" | "bunx" | "vitest" | "jest" => "js",
        "python" | "python3" | "pytest" | "uv" | "pip" | "pip3" | "ruff" | "mypy" => "py",
        "cargo" | "rustc" | "rustup" => "rust",
        "go" | "golangci-lint" => "go",
        "git" => "git",
        "gh" | "glab" => "forge",
        "kubectl" | "helm" | "docker" => "infra",
        "make" | "ninja" | "ctest" | "cmake" => "build",
        "rg" | "grep" | "find" | "fd" => "search",
        "curl" | "wget" => "http",
        _ => "other",
    }
}

pub(super) fn compact_file_label(path: &str, repo_dir: &str) -> String {
    let p = path.replace('\\', "/");
    let r = repo_dir.replace('\\', "/");
    let r_base = r.trim_end_matches('/');
    if !r_base.is_empty()
        && let Some(rest) = p.strip_prefix(r_base)
        && (rest.is_empty() || rest.starts_with('/'))
    {
        return rest.trim_start_matches('/').to_string();
    }
    if let Some(home) = init::home_dir() {
        let hs = home.to_string_lossy().replace('\\', "/");
        let h_base = hs.trim_end_matches('/');
        if !h_base.is_empty()
            && let Some(rest) = p.strip_prefix(h_base)
            && (rest.is_empty() || rest.starts_with('/'))
        {
            return format!("~{rest}");
        }
    }
    short_path_tail(&p)
}

pub(super) fn short_path_tail(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if parts.len() <= 2 {
        return path.to_string();
    }
    format!("{}/{}", parts[parts.len() - 2], parts[parts.len() - 1])
}

pub(super) fn normalize_dir_for_match(raw: &str) -> String {
    let mut s = raw.replace('\\', "/").trim_end_matches('/').to_string();
    let bytes = s.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        s = format!("{}{}", (bytes[0] as char).to_ascii_lowercase(), &s[1..]);
    }
    s
}

pub(super) fn find_repo_root(start: &Path) -> PathBuf {
    let mut cur = start.to_path_buf();
    loop {
        if cur.join(".git").exists() {
            return cur;
        }
        if !cur.pop() {
            return start.to_path_buf();
        }
    }
}
