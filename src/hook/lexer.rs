//! Single-pass POSIX shell lexer for `tkr hook` and permission-rule evaluation.
//!
//! Respects single quotes, double quotes, backslash escapes, command substitution
//! (`$(...)` / backticks), redirects, and shell wrappers (`sh -c`, `bash -c`) so
//! quoted strings like `git commit -m "fix && status"` are never split on operators.

/// Splits `cmd` on unquoted `&&`, `;`, and newline (`\n` / `\r\n`) operators into
/// `(segment, separator, rewritable)` triples.
///
/// - Harmless fd-merges (`2>&1`, `1>&2`) and stderr discard (`2>/dev/null`) keep a segment rewritable.
/// - Trailing/inline `|| true` and `|| :` keep earlier segments rewritable while leaving the
///   `true` / `:` segment untouched.
/// - Single pipes (`|`) or other file redirects (`>`, `<`, `>>`) mark only **that** segment
///   non-rewritable so clean sibling segments in an `&&`/`;` chain still benefit.
/// - Returns `None` if any unsafe whole-command shell construct is present:
///   - general `||` fallback operators, heredocs (`<<`), background (`&`), subshells (`(`, `)`),
///     command substitution (`$(...)` or backticks), line continuation (`\\\n`),
///     unclosed quotes, or shell control-flow blocks (`if`/`for`/`while`/`case`/`{`).
pub(crate) fn split_rewrite_chains(cmd: &str) -> Option<Vec<(&str, &str, bool)>> {
    let bytes = cmd.as_bytes();
    let mut parts: Vec<(&str, &str, bool)> = Vec::new();
    let mut seg_start = 0usize;
    let mut seg_rewritable = true;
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
                // Reject backticks across the chain; mark only this segment non-rewritable on balanced `$(...)`.
                b'`' => return None,
                b'$' if bytes.get(idx + 1) == Some(&b'(') => {
                    idx = scan_balanced_cmd_subst(bytes, idx + 2)?;
                    seg_rewritable = false;
                    continue;
                }
                _ => {}
            }
            idx += 1;
            continue;
        }

        match b {
            b'#' if idx == seg_start
                || bytes
                    .get(idx.wrapping_sub(1))
                    .is_some_and(|prev| prev.is_ascii_whitespace()) =>
            {
                // POSIX shell comment: `#` at word start ignores everything until newline.
                // Mark comment-only lines non-rewritable without letting apostrophes,
                // parens, or English words ("if", "for") inside comments abort the chain.
                let is_comment_only_line = cmd[seg_start..idx].trim().is_empty();
                while idx < bytes.len() && bytes[idx] != b'\n' && bytes[idx] != b'\r' {
                    idx += 1;
                }
                if is_comment_only_line {
                    seg_rewritable = false;
                }
                continue;
            }
            b'\\' => {
                // Reject line continuation (`\\\n` / `\\\r\n`) so wrapped commands defer safely.
                if bytes.get(idx + 1) == Some(&b'\n')
                    || (bytes.get(idx + 1) == Some(&b'\r') && bytes.get(idx + 2) == Some(&b'\n'))
                {
                    return None;
                }
                escaped = true;
            }
            b'\'' => in_single = true,
            b'"' => in_double = true,
            b'(' | b')' | b'`' | b'{' | b'}' => return None,
            b'$' if bytes.get(idx + 1) == Some(&b'(') => {
                idx = scan_balanced_cmd_subst(bytes, idx + 2)?;
                seg_rewritable = false;
                continue;
            }
            b'<' => {
                // Reject heredocs (`<<`) across the whole command; single `<` only skips this segment.
                if bytes.get(idx + 1) == Some(&b'<') {
                    return None;
                }
                seg_rewritable = false;
            }
            b'>' => {
                if is_harmless_fd_merge(bytes, idx) {
                    idx += 3;
                    continue;
                }
                if let Some(advance) = harmless_stderr_discard_advance(bytes, idx) {
                    idx += advance;
                    continue;
                }
                seg_rewritable = false;
            }
            b'|' => {
                // Allow harmless `|| true` / `|| :` while keeping real fallback chains untouched.
                if bytes.get(idx + 1) == Some(&b'|') {
                    if is_harmless_or_true_rhs(&cmd[idx + 2..]) {
                        parts.push((&cmd[seg_start..idx], "||", seg_rewritable));
                        idx += 2;
                        seg_start = idx;
                        seg_rewritable = false;
                        continue;
                    }
                    return None;
                }
                seg_rewritable = false;
            }
            b';' => {
                parts.push((&cmd[seg_start..idx], ";", seg_rewritable));
                seg_start = idx + 1;
                seg_rewritable = true;
            }
            b'\r' if bytes.get(idx + 1) == Some(&b'\n') => {
                parts.push((&cmd[seg_start..idx], "\r\n", seg_rewritable));
                idx += 2;
                seg_start = idx;
                seg_rewritable = true;
                continue;
            }
            b'\n' => {
                parts.push((&cmd[seg_start..idx], "\n", seg_rewritable));
                seg_start = idx + 1;
                seg_rewritable = true;
            }
            b'&' => {
                if bytes.get(idx + 1) == Some(&b'&') {
                    parts.push((&cmd[seg_start..idx], "&&", seg_rewritable));
                    idx += 2;
                    seg_start = idx;
                    seg_rewritable = true;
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

    parts.push((&cmd[seg_start..], "", seg_rewritable));

    // Reject multi-segment shell control-flow blocks (`if`/`for`/`while`/`case`/`function`),
    // ignoring comment-only `# ...` lines so English prose in comments never aborts rewriting.
    if parts.len() > 1
        && parts
            .iter()
            .filter(|(seg, _, _)| !seg.trim_start().starts_with('#'))
            .any(|(seg, _, _)| has_shell_control_keyword(seg))
    {
        return None;
    }

    Some(parts)
}

/// Scans past a balanced `$(...)` command substitution starting right after `$(`.
/// Returns the byte index immediately after the matching `)`, or `None` if unclosed
/// or containing unsafe constructs (backticks or heredocs).
fn scan_balanced_cmd_subst(bytes: &[u8], start: usize) -> Option<usize> {
    let mut depth = 1usize;
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut idx = start;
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
                b'`' => return None,
                _ => {}
            }
            idx += 1;
            continue;
        }
        match b {
            b'\\' => escaped = true,
            b'\'' => in_single = true,
            b'"' => in_double = true,
            b'`' => return None,
            b'<' if bytes.get(idx + 1) == Some(&b'<') => return None,
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(idx + 1);
                }
            }
            _ => {}
        }
        idx += 1;
    }
    None
}

/// Returns true when `bytes[idx]` (`>`) is part of a standalone `2>&1` or `1>&2` fd-merge.
fn is_harmless_fd_merge(bytes: &[u8], idx: usize) -> bool {
    if idx == 0 || idx + 2 >= bytes.len() {
        return false;
    }
    let src_fd = bytes[idx - 1];
    let amp = bytes[idx + 1];
    let dst_fd = bytes[idx + 2];
    if amp != b'&' || !matches!((src_fd, dst_fd), (b'2', b'1') | (b'1', b'2')) {
        return false;
    }
    let before_ok = idx == 1
        || bytes[idx - 2].is_ascii_whitespace()
        || matches!(bytes[idx - 2], b';' | b'&' | b'\n' | b'\r');
    let after_ok = idx + 3 == bytes.len()
        || bytes[idx + 3].is_ascii_whitespace()
        || matches!(bytes[idx + 3], b';' | b'&' | b'\n' | b'\r');
    before_ok && after_ok
}

/// Returns the byte offset past `/dev/null` when `bytes[idx]` (`>`) is part of a
/// standalone `2>/dev/null` stderr discard redirect.
fn harmless_stderr_discard_advance(bytes: &[u8], idx: usize) -> Option<usize> {
    const TARGET: &[u8] = b">/dev/null";
    if idx == 0 || bytes[idx - 1] != b'2' {
        return None;
    }
    let slice = bytes.get(idx..idx + TARGET.len())?;
    if slice != TARGET {
        return None;
    }
    let before_ok = idx == 1
        || bytes[idx - 2].is_ascii_whitespace()
        || matches!(bytes[idx - 2], b';' | b'&' | b'|' | b'\n' | b'\r');
    let end = idx + TARGET.len();
    let after_ok = end == bytes.len()
        || bytes[end].is_ascii_whitespace()
        || matches!(bytes[end], b';' | b'&' | b'|' | b'\n' | b'\r');
    (before_ok && after_ok).then_some(TARGET.len())
}

/// Returns `true` when the text immediately after `||` is a bare `true` or `:` no-op
/// (terminated by EOF or a chain separator `;`, `\n`, `\r\n`, `&&`, `||`), with no
/// extra arguments, quotes, redirects, or substitutions.
fn is_harmless_or_true_rhs(rest: &str) -> bool {
    let trimmed = rest.trim_start_matches([' ', '\t']);
    let tok = if let Some(after) = trimmed.strip_prefix("true") {
        after
    } else if let Some(after) = trimmed.strip_prefix(':') {
        after
    } else {
        return false;
    };
    let after_ws = tok.trim_start_matches([' ', '\t']);
    after_ws.is_empty()
        || after_ws.starts_with(';')
        || after_ws.starts_with('\n')
        || after_ws.starts_with("\r\n")
        || after_ws.starts_with("&&")
        || after_ws.starts_with("||")
}

fn has_shell_control_keyword(seg: &str) -> bool {
    let trimmed = seg.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return trimmed.starts_with('#');
    }
    let first = trimmed.split_whitespace().next().unwrap_or("");
    matches!(
        first,
        "if" | "then"
            | "else"
            | "elif"
            | "fi"
            | "for"
            | "while"
            | "until"
            | "do"
            | "done"
            | "case"
            | "esac"
            | "function"
            | "select"
    )
}

/// Returns true if `cmd` contains a backslash-newline line continuation outside single quotes.
pub(crate) fn has_line_continuation(cmd: &str) -> bool {
    let bytes = cmd.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_single {
            if b == b'\'' {
                in_single = false;
            }
            i += 1;
            continue;
        }
        if in_double {
            match b {
                b'\\' => {
                    if bytes.get(i + 1) == Some(&b'\n')
                        || (bytes.get(i + 1) == Some(&b'\r') && bytes.get(i + 2) == Some(&b'\n'))
                    {
                        return true;
                    }
                    i += 2;
                    continue;
                }
                b'"' => in_double = false,
                _ => {}
            }
            i += 1;
            continue;
        }
        match b {
            b'#' if i == 0
                || bytes[i - 1].is_ascii_whitespace()
                || matches!(bytes[i - 1], b';' | b'&' | b'|' | b'\n') =>
            {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            b'\'' => in_single = true,
            b'"' => in_double = true,
            b'\\' => {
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
            b'#' if i == seg_start
                || bytes[i - 1].is_ascii_whitespace()
                || matches!(bytes[i - 1], b';' | b'&' | b'|' | b'\n') =>
            {
                push_seg(&mut segments, &cmd[seg_start..i]);
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                if i < bytes.len() {
                    i += 1;
                }
                seg_start = i;
                continue;
            }
            b'\\' => escaped = true,
            b'\'' => in_single = true,
            b'"' => in_double = true,
            // `2>&1` / `>&2` / `2>&-` only duplicate or close a descriptor; `&` is no separator here.
            b'>' if bytes.get(i + 1) == Some(&b'&')
                && matches!(bytes.get(i + 2), Some(b'0'..=b'9' | b'-'))
                && bytes.get(i + 3).is_none_or(|n| {
                    n.is_ascii_whitespace() || matches!(n, b';' | b'&' | b'|' | b'>' | b'<' | b')')
                }) =>
            {
                i += 3;
                continue;
            }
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
            '#' if !in_single && !in_double && !in_token => break,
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
