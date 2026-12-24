//! Single-pass POSIX shell lexer for `tkr hook` and permission-rule evaluation.
//!
//! Respects single quotes, double quotes, backslash escapes, command substitution
//! (`$(...)` / backticks), redirects, and shell wrappers (`sh -c`, `bash -c`) so
//! quoted strings like `git commit -m "fix && status"` are never split on operators.

/// Splits `cmd` on unquoted `&&` and `;` operators into `(segment, separator)` pairs.
///
/// Returns `None` if any unsafe shell construct is present:
/// - unquoted pipes (`|`, `||`), redirects (`>`, `<`), background (`&`), newlines,
///   subshells (`(`, `)`), or backticks
/// - command substitution (`$(...)` or backticks) even inside double quotes
/// - unclosed quotes or trailing unescaped backslash
pub(crate) fn split_rewrite_chains(cmd: &str) -> Option<Vec<(&str, &str)>> {
    let bytes = cmd.as_bytes();
    let mut parts = Vec::new();
    let mut seg_start = 0usize;
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut idx = 0usize;

    while idx < bytes.len() {
        let b = bytes[idx];
        if escaped {
            escaped = false;
            idx += 1;
            continue;
        }

        if in_single {
            if b == b'\'' {
                in_single = false;
            }
            idx += 1;
            continue;
        }

        if in_double {
            match b {
                b'\\' => escaped = true,
                b'"' => in_double = false,
                // Reject command substitution inside double quotes (e.g. "$(rm -rf /)" or "`id`").
                b'`' => return None,
                b'$' if bytes.get(idx + 1) == Some(&b'(') => return None,
                _ => {}
            }
            idx += 1;
            continue;
        }

        match b {
            b'\\' => {
                // Reject line continuation (`\\\n`) on the rewrite path so wrapped commands defer safely.
                if bytes.get(idx + 1) == Some(&b'\n') {
                    return None;
                }
                escaped = true;
            }
            b'\'' => in_single = true,
            b'"' => in_double = true,
            b'|' | b'>' | b'<' | b'\n' | b'\r' | b'(' | b')' | b'`' => return None,
            b'$' if bytes.get(idx + 1) == Some(&b'(') => return None,
            b';' => {
                parts.push((&cmd[seg_start..idx], ";"));
                seg_start = idx + 1;
            }
            b'&' => {
                if bytes.get(idx + 1) == Some(&b'&') {
                    parts.push((&cmd[seg_start..idx], "&&"));
                    idx += 2;
                    seg_start = idx;
                    continue;
                }
                return None;
            }
            _ => {}
        }
        idx += 1;
    }

    if in_single || in_double || escaped {
        return None;
    }

    parts.push((&cmd[seg_start..], ""));
    Some(parts)
}

/// Returns true if `cmd` contains a backslash-newline line continuation outside single quotes.
pub(crate) fn has_line_continuation(cmd: &str) -> bool {
    let bytes = cmd.as_bytes();
    let mut in_single = false;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\'' => in_single = !in_single,
            b'\\' if !in_single => {
                if bytes.get(i + 1) == Some(&b'\n')
                    || (bytes.get(i + 1) == Some(&b'\r') && bytes.get(i + 2) == Some(&b'\n'))
                {
                    return true;
                }
                i += 2;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    false
}

/// Splits `cmd` into individual command segments across all unquoted shell separators
/// (`&&`, `||`, `;`, `|`, `&`, `\n`) for permission-rule inspection.
///
/// Unlike [`split_rewrite_chains`], this never fails on pipes or redirects because
/// permission rules must inspect every sub-command in a pipeline.
pub(crate) fn split_permission_segments(cmd: &str) -> Vec<String> {
    let bytes = cmd.as_bytes();
    let mut segments = Vec::new();
    let mut seg_start = 0usize;
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut i = 0usize;

    let push_seg = |segs: &mut Vec<String>, s: &str| {
        let trimmed = s.trim();
        if !trimmed.is_empty() {
            segs.push(trimmed.to_string());
        }
    };

    while i < bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if in_single {
            if b == b'\'' {
                in_single = false;
            }
            i += 1;
            continue;
        }
        if in_double {
            match b {
                b'\\' => escaped = true,
                b'"' => in_double = false,
                _ => {}
            }
            i += 1;
            continue;
        }

        match b {
            b'\\' => escaped = true,
            b'\'' => in_single = true,
            b'"' => in_double = true,
            b';' | b'\n' => {
                push_seg(&mut segments, &cmd[seg_start..i]);
                seg_start = i + 1;
            }
            b'&' | b'|' => {
                push_seg(&mut segments, &cmd[seg_start..i]);
                if bytes.get(i + 1) == Some(&b) {
                    i += 2;
                } else {
                    i += 1;
                }
                seg_start = i;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    push_seg(&mut segments, &cmd[seg_start..]);
    segments
}

/// Tokenizes a single shell command segment into unquoted words.
/// Returns `None` on unclosed quotes or a dangling backslash.
pub(crate) fn tokenize_words(input: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut in_token = false;
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;

    for ch in input.chars() {
        if escaped {
            // Inside double quotes, POSIX only escapes `$`, `` ` ``, `"`, `\`, and newline;
            // preserve the backslash otherwise (e.g. Windows paths like `"C:\Users\dev"`).
            if in_double && !matches!(ch, '$' | '`' | '"' | '\\' | '\n') {
                cur.push('\\');
            }
            cur.push(ch);
            escaped = false;
            in_token = true;
            continue;
        }
        match ch {
            '\\' if !in_single => {
                escaped = true;
                in_token = true;
            }
            '\'' if !in_double => {
                in_single = !in_single;
                in_token = true;
            }
            '"' if !in_single => {
                in_double = !in_double;
                in_token = true;
            }
            c if c.is_whitespace() && !in_single && !in_double => {
                if in_token {
                    words.push(std::mem::take(&mut cur));
                    in_token = false;
                }
            }
            _ => {
                cur.push(ch);
                in_token = true;
            }
        }
    }

    if in_single || in_double || escaped {
        return None;
    }
    if in_token {
        words.push(cur);
    }
    Some(words)
}

/// Peels a shell wrapper (`sh -c "..."`, `bash -lc "..."`, `zsh -c "..."`) and returns
/// its inner script string when present.
pub(crate) fn extract_shell_wrapper_script(segment: &str) -> Option<String> {
    let words = tokenize_words(segment)?;
    // Skip leading KEY=VAL env assignments.
    let mut idx = 0;
    while idx < words.len() && is_env_assignment(&words[idx]) {
        idx += 1;
    }
    let bin = words.get(idx)?.as_str();
    let base = bin.rsplit(['/', '\\']).next().unwrap_or(bin);
    let name = base.strip_suffix(".exe").unwrap_or(base);
    if !matches!(name, "sh" | "bash" | "zsh" | "dash" | "ksh") {
        return None;
    }
    idx += 1;
    while idx < words.len() {
        let flag = words[idx].as_str();
        if flag == "-c" || (flag.starts_with('-') && !flag.starts_with("--") && flag.contains('c'))
        {
            return words.get(idx + 1).cloned();
        }
        if !flag.starts_with('-') {
            break;
        }
        idx += 1;
    }
    None
}

/// Returns true if `tok` is a valid `KEY=VALUE` shell environment variable assignment.
pub(crate) fn is_env_assignment(tok: &str) -> bool {
    let Some((k, _)) = tok.split_once('=') else {
        return false;
    };
    !k.is_empty()
        && !k.as_bytes()[0].is_ascii_digit()
        && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Returns the byte length of the first shell word in `s` (preserving quotes/escapes).
pub(crate) fn first_shell_word_len(s: &str) -> Option<usize> {
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    for (idx, ch) in s.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if !in_single => escaped = true,
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            c if c.is_whitespace() && !in_single && !in_double => return Some(idx),
            _ => {}
        }
    }
    if in_single || in_double || escaped {
        None
    } else {
        Some(s.len())
    }
}
