//! Agent permission-rule evaluator for `tkr hook`.
//!
//! Ensures rewriting a command never bypasses a user's `deny` or `ask` rules in
//! Claude Code `settings.json` / `settings.local.json`.
//!
//! Precedence: `Deny > Defer > Ask > Allow > Default`.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::lexer;

/// Outcome of checking a shell command against Claude Code Bash permission rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionVerdict {
    /// Explicit `allow` rules matched every command in the chain.
    Allow,
    /// An explicit `deny` rule matched — do not rewrite; let the host deny natively.
    Deny,
    /// An explicit `ask` rule matched — may rewrite, but keep `"ask"` so the user confirms.
    Ask,
    /// Ambiguous wrapper or line-continuation match — do not rewrite; defer to host.
    Defer,
    /// No `deny`/`ask` rule matched, and `allow` rules do not cover every command.
    Default,
}

#[derive(Debug, Default)]
struct PermissionRules {
    deny: Vec<String>,
    ask: Vec<String>,
    allow: Vec<String>,
}

/// Checks `cmd` against Claude Code permission rules in `home` and `cwd`.
pub fn check_claude_permissions(
    cmd: &str,
    home: Option<&Path>,
    cwd: Option<&Path>,
) -> PermissionVerdict {
    let mut paths: Vec<PathBuf> = Vec::new();
    if let Some(h) = home {
        paths.push(h.join(".claude").join("settings.json"));
        paths.push(h.join(".claude").join("settings.local.json"));
    }
    if let Some(c) = cwd {
        paths.push(c.join(".claude").join("settings.json"));
        paths.push(c.join(".claude").join("settings.local.json"));
    }
    let rules = load_rules(&paths);
    evaluate_command(cmd, &rules)
}

fn load_rules(paths: &[PathBuf]) -> PermissionRules {
    let mut rules = PermissionRules::default();
    for path in paths {
        let Ok(raw) = fs::read_to_string(path) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        let Some(perms) = val.get("permissions").and_then(Value::as_object) else {
            continue;
        };
        for (key, dst) in [
            ("deny", &mut rules.deny),
            ("ask", &mut rules.ask),
            ("allow", &mut rules.allow),
        ] {
            if let Some(arr) = perms.get(key).and_then(Value::as_array) {
                for entry in arr.iter().filter_map(Value::as_str) {
                    if let Some(pattern) = extract_bash_pattern(entry) {
                        dst.push(pattern);
                    }
                }
            }
        }
    }
    rules
}

/// Extracts the inner pattern from Claude Code rules like `Bash(git push:*)` or `Bash(rm -rf *)`.
fn extract_bash_pattern(rule: &str) -> Option<String> {
    let trimmed = rule.trim();
    if trimmed == "Bash" {
        return Some("*".to_string());
    }
    let inner = trimmed.strip_prefix("Bash(")?.strip_suffix(')')?.trim();
    if inner.is_empty() {
        return None;
    }
    Some(inner.to_string())
}

fn evaluate_command(cmd: &str, rules: &PermissionRules) -> PermissionVerdict {
    if rules.deny.is_empty() && rules.ask.is_empty() && rules.allow.is_empty() {
        return PermissionVerdict::Default;
    }

    let joined_continuation = lexer::has_line_continuation(cmd);
    let normalized_cmd = if joined_continuation {
        cmd.replace("\\\r\n", "").replace("\\\n", "")
    } else {
        cmd.to_string()
    };

    let top_segments = lexer::split_permission_segments(&normalized_cmd);
    let mut saw_ask = false;
    let mut all_allowed = !top_segments.is_empty();

    for seg in &top_segments {
        let stripped = strip_leading_env(seg);
        if matches_any(stripped, &rules.deny) {
            return if joined_continuation {
                PermissionVerdict::Defer
            } else {
                PermissionVerdict::Deny
            };
        }

        // Peel `sh -c` / `bash -c` wrappers up to 2 levels deep.
        let mut queue: Vec<(String, u8)> = Vec::new();
        if let Some(inner) = lexer::extract_shell_wrapper_script(stripped) {
            queue.push((inner, 1));
        }
        while let Some((script, depth)) = queue.pop() {
            for inner_seg in lexer::split_permission_segments(&script) {
                let inner_stripped = strip_leading_env(&inner_seg);
                if matches_any(inner_stripped, &rules.deny)
                    || matches_any(inner_stripped, &rules.ask)
                {
                    return PermissionVerdict::Defer;
                }
                if depth < 2
                    && let Some(nested) = lexer::extract_shell_wrapper_script(inner_stripped)
                {
                    queue.push((nested, depth + 1));
                }
            }
        }

        if matches_any(stripped, &rules.ask) {
            if joined_continuation {
                return PermissionVerdict::Defer;
            }
            saw_ask = true;
        } else if !matches_any(stripped, &rules.allow) {
            all_allowed = false;
        }
    }

    if saw_ask {
        PermissionVerdict::Ask
    } else if all_allowed {
        PermissionVerdict::Allow
    } else {
        PermissionVerdict::Default
    }
}

fn strip_leading_env(segment: &str) -> &str {
    let mut rem = segment.trim_start();
    while let Some(len) = lexer::first_shell_word_len(rem) {
        let tok = &rem[..len];
        if lexer::is_env_assignment(tok) {
            rem = rem[len..].trim_start();
        } else {
            break;
        }
    }
    rem
}

fn matches_any(cmd: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|pat| bash_pattern_matches(pat, cmd))
}

/// Matches Claude Code's `Bash(...)` rule syntax:
/// - `prefix:*` matches `prefix` alone or `prefix <anything>`
/// - `*` wildcards match any substring (glob-style)
/// - exact string matches exact command
fn bash_pattern_matches(pattern: &str, cmd: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix(":*") {
        let p = prefix.trim();
        return cmd == p
            || cmd
                .strip_prefix(p)
                .is_some_and(|rest| rest.starts_with(char::is_whitespace));
    }
    if pattern.contains('*') {
        return glob_match(pattern, cmd);
    }
    cmd == pattern
}

/// Simple iterative `*`-wildcard glob matcher (linear/bounded, zero regex overhead).
fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_p, mut star_t) = (None, 0usize);

    while ti < t.len() {
        if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_p = Some(pi);
            star_t = ti;
            pi += 1;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}
