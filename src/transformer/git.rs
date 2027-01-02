//! Compacts `git status` and `git log` output without dropping any file path,
//! commit SHA, author, date, or subject line.

use crate::transformer::{TransformContext, TransformResult, Transformer, collapse_blank_lines};

/// Compacts `git status` (stripping interactive hint boilerplate) and `git log`
/// (condensing verbose commit headers into `<sha> | <YYYY-MM-DD> | <author> | <subject>`).
pub struct GitTransformer;

impl Transformer for GitTransformer {
    fn transform(&self, input: &[u8], ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        let sub = git_subcommand(ctx.args);
        let cleaned = match sub {
            "status" => compact_git_status(text),
            "log" => compact_git_log(text),
            _ => text.to_string(),
        };

        let out = cleaned.into_bytes();
        let compacted = out.len() != input.len() || out.as_slice() != input;
        TransformResult {
            output: out,
            compacted,
        }
    }
}

fn git_subcommand(args: &[String]) -> &str {
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if arg.starts_with('-') {
            if matches!(
                arg.as_str(),
                "-C" | "-c"
                    | "--git-dir"
                    | "--work-tree"
                    | "--namespace"
                    | "--super-prefix"
                    | "--config-env"
            ) {
                skip_next = true;
            }
            continue;
        }
        return arg.as_str();
    }
    ""
}

/// Strips interactive `(use "git ...")` hint lines and compacts status prefixes and headers
/// while preserving branch name, ahead/behind status, and every staged/modified/untracked path.
fn compact_git_status(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for raw_line in input.lines() {
        let line = raw_line.trim_end_matches('\r');
        let trimmed = line.trim();
        if is_status_hint_line(trimmed) {
            continue;
        }
        let compact = if let Some(branch) = trimmed.strip_prefix("On branch ") {
            format!("* {branch}")
        } else if trimmed == "Changes not staged for commit:" {
            "unstaged:".to_string()
        } else if trimmed == "Changes to be committed:" {
            "staged:".to_string()
        } else if trimmed == "Untracked files:" {
            "untracked:".to_string()
        } else if trimmed == "Unmerged paths:" {
            "unmerged:".to_string()
        } else if let Some(rest) = trimmed.strip_prefix("modified:") {
            format!("M {}", rest.trim())
        } else if let Some(rest) = trimmed.strip_prefix("new file:") {
            format!("A {}", rest.trim())
        } else if let Some(rest) = trimmed.strip_prefix("deleted:") {
            format!("D {}", rest.trim())
        } else if let Some(rest) = trimmed.strip_prefix("renamed:") {
            format!("R {}", rest.trim())
        } else if let Some(rest) = trimmed.strip_prefix("copied:") {
            format!("C {}", rest.trim())
        } else if let Some(rest) = trimmed.strip_prefix("both modified:") {
            format!("UU {}", rest.trim())
        } else if line.starts_with('\t') {
            trimmed.to_string()
        } else {
            line.to_string()
        };
        out.push_str(&compact);
        out.push('\n');
    }
    collapse_blank_lines(&out)
}

fn is_status_hint_line(trimmed: &str) -> bool {
    (trimmed.starts_with("(use \"git ") && trimmed.ends_with(')'))
        || (trimmed.starts_with("(fix conflicts") && trimmed.ends_with(')'))
        || (trimmed.starts_with("(all conflicts fixed") && trimmed.ends_with(')'))
        || trimmed.starts_with("no changes added to commit")
        || trimmed.starts_with("nothing added to commit but untracked files present")
}

/// Condenses default `git log` stanzas into `<sha10> | <YYYY-MM-DD> | <author> | <subject>`.
fn compact_git_log(input: &str) -> String {
    if !input.lines().any(|l| l.starts_with("commit ")) {
        return input.to_string();
    }

    let mut out = String::with_capacity(input.len() / 2);
    let mut sha = String::new();
    let mut author = String::new();
    let mut date = String::new();
    let mut subject = String::new();
    let mut in_body = false;

    let flush = |out: &mut String,
                 sha: &mut String,
                 author: &mut String,
                 date: &mut String,
                 subject: &mut String| {
        if sha.is_empty() {
            return;
        }
        let short_sha = sha.get(..7).unwrap_or(sha.as_str());
        out.push_str(short_sha);
        if !date.is_empty() {
            out.push(' ');
            out.push_str(date);
        }
        if !author.is_empty() {
            out.push(' ');
            out.push_str(author);
        }
        if !subject.is_empty() {
            out.push_str(": ");
            out.push_str(subject);
        }
        out.push('\n');
        sha.clear();
        author.clear();
        date.clear();
        subject.clear();
    };

    for raw_line in input.lines() {
        let line = raw_line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix("commit ") {
            let token = rest.split_whitespace().next().unwrap_or("");
            // Inside a commit body, only treat `commit <hex-sha>` (>=7 hex chars) as a new commit header.
            let looks_like_sha = token.len() >= 7 && token.bytes().all(|b| b.is_ascii_hexdigit());
            if !in_body || looks_like_sha {
                flush(&mut out, &mut sha, &mut author, &mut date, &mut subject);
                sha = token.to_string();
                in_body = false;
                continue;
            }
        }
        if !in_body {
            if let Some(rest) = line.strip_prefix("Author:") {
                author = strip_email(rest.trim()).to_string();
                continue;
            }
            if let Some(rest) = line.strip_prefix("Date:") {
                date = normalize_git_date(rest.trim());
                continue;
            }
            if line.starts_with("Merge:") || line.starts_with("gpg:") {
                continue;
            }
            if line.trim().is_empty() {
                in_body = true;
                continue;
            }
        }
        let trimmed = line.trim();
        if subject.is_empty() && !trimmed.is_empty() {
            subject = trimmed.to_string();
        }
    }
    flush(&mut out, &mut sha, &mut author, &mut date, &mut subject);

    if out.is_empty() {
        input.to_string()
    } else {
        out
    }
}

fn strip_email(author: &str) -> &str {
    match author.find('<') {
        Some(idx) => author[..idx].trim(),
        None => author,
    }
}

pub(crate) fn normalize_git_date(raw: &str) -> String {
    // ISO-like (`2026-12-18 ...` or `2026-12-18T...`)
    let bytes = raw.as_bytes();
    if bytes.len() >= 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[0..4].iter().all(u8::is_ascii_digit)
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return raw[..10].to_string();
    }
    // Default git date: `Fri Dec 18 21:08:28 2026 +0530`
    let parts: Vec<&str> = raw.split_whitespace().collect();
    if parts.len() >= 5 {
        let month = match parts[1] {
            "Jan" => "01",
            "Feb" => "02",
            "Mar" => "03",
            "Apr" => "04",
            "May" => "05",
            "Jun" => "06",
            "Jul" => "07",
            "Aug" => "08",
            "Sep" => "09",
            "Oct" => "10",
            "Nov" => "11",
            "Dec" => "12",
            _ => return raw.to_string(),
        };
        if let (Ok(day), Ok(year)) = (parts[2].parse::<u8>(), parts[4].parse::<u16>()) {
            return format!("{:04}-{}-{:02}", year, month, day);
        }
    }
    raw.to_string()
}
