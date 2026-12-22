//! Cross-platform `rtk` coexistence helpers (`exclude_commands` in `rtk/config.toml`).
//!
//! When a user has both `rtk` and `tkr` installed, `rtk`'s `[hooks] exclude_commands`
//! setting prevents `rtk` from rewriting `tkr`-owned tools (`gh`, `glab`, `kubectl`,
//! `docker`, `git`, `curl`, `wget`) while keeping `rtk` active for other tools.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::init::InitOutcome;

/// Tools owned by `tkr` that should be excluded from `rtk` hook rewriting.
pub const TKR_OWNED_TOOLS: &[&str] = &[
    "gh",
    "glab",
    "kubectl",
    "docker",
    "git",
    "pytest",
    "ruff",
    "mypy",
    "pip",
    "pip3",
    "uv",
    "cargo",
    "go",
    "golangci-lint",
    "terraform",
    "tofu",
    "aws",
    "gcloud",
    "az",
    "mvn",
    "mvnw",
    "gradle",
    "gradlew",
    "ctest",
    "make",
    "ninja",
    "vitest",
    "jest",
    "bun",
    "node",
    "tsc",
    "eslint",
    "biome",
    "prettier",
    "npm",
    "npx",
    "pnpm",
    "yarn",
    "vite",
    "esbuild",
    "next",
    "curl",
    "wget",
    "rg",
    "grep",
    "find",
    "ls",
    "tree",
];

/// Resolves `rtk`'s `config.toml` path across Linux, macOS, and Windows.
pub fn resolve_rtk_config_path(home: &Path) -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("rtk").join("config.toml");
    }

    #[cfg(target_os = "macos")]
    {
        let app_support = home
            .join("Library")
            .join("Application Support")
            .join("rtk")
            .join("config.toml");
        if app_support.exists() {
            return app_support;
        }
        let xdg_fallback = home.join(".config").join("rtk").join("config.toml");
        if xdg_fallback.exists() {
            return xdg_fallback;
        }
        return app_support;
    }

    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
            let p = PathBuf::from(appdata).join("rtk").join("config.toml");
            if p.exists() {
                return p;
            }
            let xdg_fallback = home.join(".config").join("rtk").join("config.toml");
            if xdg_fallback.exists() {
                return xdg_fallback;
            }
            return p;
        }
    }

    #[allow(unreachable_code)]
    home.join(".config").join("rtk").join("config.toml")
}

/// Returns which [`TKR_OWNED_TOOLS`] are missing from `rtk`'s `[hooks] exclude_commands`.
pub fn missing_rtk_exclusions(path: &Path) -> Vec<&'static str> {
    let Ok(content) = fs::read_to_string(path) else {
        return TKR_OWNED_TOOLS.to_vec();
    };
    let existing = parse_hooks_exclude_commands(&content).unwrap_or_default();
    TKR_OWNED_TOOLS
        .iter()
        .copied()
        .filter(|tool| !existing.iter().any(|e| e == tool))
        .collect()
}

/// Idempotently adds [`TKR_OWNED_TOOLS`] to `[hooks] exclude_commands` in `path`.
pub fn apply_rtk_exclusions_to_path(path: &Path, dry_run: bool) -> io::Result<InitOutcome> {
    let existed = path.exists();
    let existing_content = if existed {
        fs::read_to_string(path)?
    } else {
        String::new()
    };

    let (updated, changed) = merge_rtk_exclude_commands(&existing_content);
    if !changed {
        return Ok(InitOutcome::AlreadyPresent(path.to_path_buf()));
    }
    if dry_run {
        return Ok(InitOutcome::WouldModify(path.to_path_buf()));
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, updated)?;
    Ok(if existed {
        InitOutcome::Appended(path.to_path_buf())
    } else {
        InitOutcome::Created(path.to_path_buf())
    })
}

/// Parses `[hooks] exclude_commands = [...]` (single-line or multi-line) from TOML text.
fn parse_hooks_exclude_commands(content: &str) -> Option<Vec<String>> {
    let lines: Vec<&str> = content.lines().collect();
    let (hooks_idx, _) = find_section_bounds(&lines, "hooks")?;
    let (_, end_idx) = find_section_bounds(&lines, "hooks")?;
    let (start_line, end_line) = find_exclude_commands_span(&lines, hooks_idx + 1, end_idx)?;
    let block = lines[start_line..=end_line].join("\n");
    let (_, rhs) = block.split_once('=')?;
    Some(extract_quoted_strings(rhs))
}

/// Merges [`TKR_OWNED_TOOLS`] into `[hooks] exclude_commands` while preserving all other TOML.
pub fn merge_rtk_exclude_commands(content: &str) -> (String, bool) {
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };

    if content.trim().is_empty() {
        let formatted = format_exclude_line(TKR_OWNED_TOOLS.iter().copied());
        return (format!("[hooks]{}{formatted}{newline}", newline), true);
    }

    let lines: Vec<&str> = content.lines().collect();
    if let Some((hooks_idx, section_end)) = find_section_bounds(&lines, "hooks") {
        if let Some((start_line, end_line)) =
            find_exclude_commands_span(&lines, hooks_idx + 1, section_end)
        {
            let block = lines[start_line..=end_line].join("\n");
            let current = block
                .split_once('=')
                .map(|(_, rhs)| extract_quoted_strings(rhs))
                .unwrap_or_default();

            let mut merged = current.clone();
            for &tool in TKR_OWNED_TOOLS {
                if !merged.iter().any(|x| x == tool) {
                    merged.push(tool.to_string());
                }
            }
            if merged.len() == current.len() {
                return (content.to_string(), false);
            }

            let replacement = format_exclude_line(merged.iter().map(String::as_str));
            let mut out_lines: Vec<String> = Vec::with_capacity(lines.len());
            out_lines.extend(lines[..start_line].iter().map(|s| (*s).to_string()));
            out_lines.push(replacement);
            out_lines.extend(lines[end_line + 1..].iter().map(|s| (*s).to_string()));
            let mut out = out_lines.join(newline);
            if content.ends_with('\n') {
                out.push_str(newline);
            }
            return (out, true);
        }

        // `[hooks]` exists without `exclude_commands`: insert right after `[hooks]`.
        let inserted = format_exclude_line(TKR_OWNED_TOOLS.iter().copied());
        let mut out_lines: Vec<String> = Vec::with_capacity(lines.len() + 1);
        out_lines.extend(lines[..=hooks_idx].iter().map(|s| (*s).to_string()));
        out_lines.push(inserted);
        out_lines.extend(lines[hooks_idx + 1..].iter().map(|s| (*s).to_string()));
        let mut out = out_lines.join(newline);
        if content.ends_with('\n') {
            out.push_str(newline);
        }
        return (out, true);
    }

    // No `[hooks]` section yet: append one cleanly.
    let formatted = format_exclude_line(TKR_OWNED_TOOLS.iter().copied());
    let mut out = content.to_string();
    if !out.ends_with('\n') {
        out.push_str(newline);
    }
    out.push_str(newline);
    out.push_str("[hooks]");
    out.push_str(newline);
    out.push_str(&formatted);
    out.push_str(newline);
    (out, true)
}

fn find_section_bounds(lines: &[&str], name: &str) -> Option<(usize, usize)> {
    let header = format!("[{}]", name);
    let start = lines.iter().position(|l| {
        let t = l.split('#').next().unwrap_or(l).trim();
        t == header
    })?;
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.trim_start().starts_with('['))
        .map(|rel| start + 1 + rel)
        .unwrap_or(lines.len());
    Some((start, end))
}

fn find_exclude_commands_span(lines: &[&str], start: usize, end: usize) -> Option<(usize, usize)> {
    for idx in start..end {
        let t = lines[idx].trim_start();
        if t.starts_with('#') {
            continue;
        }
        if let Some(rest) = t.strip_prefix("exclude_commands")
            && rest.trim_start().starts_with('=')
        {
            if line_has_unquoted_close_bracket(lines[idx]) {
                return Some((idx, idx));
            }
            for (end_idx, line) in lines.iter().enumerate().take(end).skip(idx + 1) {
                if line_has_unquoted_close_bracket(line) {
                    return Some((idx, end_idx));
                }
            }
            return Some((idx, idx));
        }
    }
    None
}

fn line_has_unquoted_close_bracket(line: &str) -> bool {
    let mut in_quote = None;
    let mut escaped = false;
    for ch in line.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        match in_quote {
            Some(q) => {
                if ch == '\\' && q == '"' {
                    escaped = true;
                } else if ch == q {
                    in_quote = None;
                }
            }
            None => {
                if ch == '#' {
                    return false;
                } else if ch == '"' || ch == '\'' {
                    in_quote = Some(ch);
                } else if ch == ']' {
                    return true;
                }
            }
        }
    }
    false
}

fn extract_quoted_strings(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_quote = None;
    let mut cur = String::new();
    let mut escaped = false;
    let mut in_comment = false;
    for ch in s.chars() {
        if in_comment {
            if ch == '\n' {
                in_comment = false;
            }
            continue;
        }
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        match in_quote {
            Some(q) => {
                if ch == '\\' && q == '"' {
                    escaped = true;
                } else if ch == q {
                    out.push(std::mem::take(&mut cur));
                    in_quote = None;
                } else {
                    cur.push(ch);
                }
            }
            None => {
                if ch == '"' || ch == '\'' {
                    in_quote = Some(ch);
                } else if ch == '#' {
                    in_comment = true;
                }
            }
        }
    }
    out
}

fn format_exclude_line<'a>(items: impl Iterator<Item = &'a str>) -> String {
    let quoted: Vec<String> = items
        .map(|s| {
            let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
            format!("\"{escaped}\"")
        })
        .collect();
    format!("exclude_commands = [{}]", quoted.join(", "))
}
