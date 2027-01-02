//! Deterministic rule, manifest, and unified-diff parsing helpers for `tkr review`.

use super::{FileState, Severity};
use crate::transformer::redact;

// ============================================================================
// Rule Helpers
// ============================================================================

pub(super) fn detect_secret(line: &str) -> Option<(String, String)> {
    let redacted = redact::redact_secrets_always(line);
    if redacted == line {
        return None;
    }
    let tag = if let Some(pos) = redacted.find("[REDACTED:")
        && let Some(end_rel) = redacted[pos + 10..].find(']')
    {
        redacted[pos + 10..pos + 10 + end_rel].to_string()
    } else {
        "SECRET".to_string()
    };
    Some((tag, truncate_bytes(redacted.trim(), 100)))
}

pub(super) fn looks_like_placeholder_secret(line: &str) -> bool {
    let low = line.to_ascii_lowercase();
    low.contains("abcdefgh")
        || low.contains("12345678")
        || low.contains("00000000")
        || low.contains("xxxxxxxx")
        || low.contains("example")
        || low.contains("placeholder")
        || low.contains("dummy")
        || low.contains("fake")
}

pub(super) fn safe_snippet(s: &str, max_bytes: usize) -> String {
    let cleaned = redact::redact_secrets_always(s.trim());
    truncate_bytes(&cleaned, max_bytes)
}

pub(super) fn update_manifest_state(st: &mut FileState, content: &str) {
    let fname = file_basename(&st.path);
    let trimmed = content.trim();
    if fname == "Cargo.toml" {
        let no_comment = trimmed.split('#').next().unwrap_or(trimmed).trim();
        if no_comment.starts_with('[') && no_comment.ends_with(']') {
            let hdr = no_comment.trim_matches(['[', ']']).trim();
            st.cargo_dep_section = matches!(
                hdr,
                "dependencies" | "dev-dependencies" | "build-dependencies"
            ) || hdr.starts_with("dependencies.")
                || hdr.starts_with("dev-dependencies.")
                || hdr.starts_with("build-dependencies.")
                || (hdr.starts_with("target.")
                    && (hdr.ends_with(".dependencies")
                        || hdr.ends_with(".dev-dependencies")
                        || hdr.ends_with(".build-dependencies")
                        || hdr.contains(".dependencies.")
                        || hdr.contains(".dev-dependencies.")
                        || hdr.contains(".build-dependencies.")));
        }
    } else if fname == "package.json" {
        let opens = trimmed.bytes().filter(|&b| b == b'{').count();
        let closes = trimmed.bytes().filter(|&b| b == b'}').count();
        let is_dep_key = [
            "\"dependencies\"",
            "\"devDependencies\"",
            "\"peerDependencies\"",
            "\"optionalDependencies\"",
        ]
        .iter()
        .any(|k| trimmed.starts_with(k) && trimmed.contains('{'));
        st.pkg_json_brace_depth = st.pkg_json_brace_depth.saturating_add(opens);
        if is_dep_key && st.pkg_json_dep_depth == 0 {
            st.pkg_json_dep_depth = st.pkg_json_brace_depth;
        }
        st.pkg_json_brace_depth = st.pkg_json_brace_depth.saturating_sub(closes);
        if st.pkg_json_dep_depth > 0 && st.pkg_json_brace_depth < st.pkg_json_dep_depth {
            st.pkg_json_dep_depth = 0;
        }
    } else if fname == "go.mod" {
        if trimmed.starts_with("require (") || trimmed == "require(" {
            st.go_mod_in_require = true;
        } else if trimmed == ")" {
            st.go_mod_in_require = false;
        }
    } else if fname == "pyproject.toml" {
        if trimmed.starts_with("dependencies = [") || trimmed.starts_with("dependencies=[") {
            st.py_in_deps = !trimmed.contains(']');
        } else if st.py_in_deps && trimmed.contains(']') {
            st.py_in_deps = false;
        }
    }
}

pub(super) fn detect_added_dependency(st: &FileState, content: &str) -> Option<String> {
    let fname = file_basename(&st.path);
    let trimmed = content.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
        return None;
    }
    if fname == "Cargo.toml" && st.cargo_dep_section && !trimmed.starts_with('[') {
        let (name, _) = trimmed.split_once('=')?;
        let pkg = name.trim().trim_matches('"');
        if !pkg.is_empty()
            && pkg
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        {
            return Some(pkg.to_string());
        }
    } else if fname == "package.json"
        && st.pkg_json_dep_depth > 0
        && st.pkg_json_brace_depth == st.pkg_json_dep_depth
    {
        if let Some(rest) = trimmed.strip_prefix('"')
            && let Some((pkg, after)) = rest.split_once('"')
            && after.trim_start().starts_with(':')
            && !pkg.is_empty()
        {
            return Some(pkg.to_string());
        }
    } else if fname == "go.mod" {
        let line = trimmed.strip_prefix("require ").unwrap_or(trimmed);
        if (st.go_mod_in_require || trimmed.starts_with("require "))
            && !line.starts_with('(')
            && !line.starts_with(')')
            && let Some(mod_name) = line.split_whitespace().next()
            && mod_name.contains('.')
        {
            return Some(mod_name.to_string());
        }
    } else if fname.starts_with("requirements") && fname.ends_with(".txt") {
        if !trimmed.starts_with('-') {
            let pkg: String = trimmed
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                .collect();
            if !pkg.is_empty() {
                return Some(pkg);
            }
        }
    } else if fname == "pyproject.toml"
        && st.py_in_deps
        && let Some(rest) = trimmed
            .strip_prefix('"')
            .or_else(|| trimmed.strip_prefix('\''))
    {
        let pkg: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            .collect();
        if !pkg.is_empty() {
            return Some(pkg);
        }
    }
    None
}

pub(super) fn detect_risky_pattern(
    ext: &str,
    trimmed: &str,
) -> Option<(Severity, &'static str, &'static str)> {
    let low = trimmed.to_ascii_lowercase();
    if (low.contains("curl ") || low.contains("wget "))
        && (low.contains("| sh") || low.contains("| bash"))
    {
        return Some((
            Severity::Critical,
            "exec",
            "piping downloaded script directly to shell",
        ));
    }
    if trimmed.contains("dangerouslySetInnerHTML")
        || low.contains(".innerhtml =")
        || low.contains(".innerhtml=")
    {
        return Some((Severity::High, "sec", "raw HTML injection sink added"));
    }
    if trimmed.contains("shell=True") || trimmed.contains("os.system(") {
        return Some((
            Severity::High,
            "exec",
            "shell execution sink added (`shell=True` / `os.system`)",
        ));
    }
    if trimmed.contains("verify=False")
        || trimmed.contains("rejectUnauthorized: false")
        || trimmed.contains("InsecureSkipVerify: true")
    {
        return Some((
            Severity::High,
            "sec",
            "TLS certificate verification disabled",
        ));
    }
    if has_call_token(trimmed, "eval(")
        || trimmed.contains("child_process.exec(")
        || trimmed.contains("execSync(")
    {
        return Some((
            Severity::High,
            "exec",
            "dynamic code/command execution sink added",
        ));
    }
    if is_raw_sql_interp(trimmed) {
        return Some((
            Severity::High,
            "sec",
            "possible string-interpolated SQL query",
        ));
    }
    if ext == "rs"
        && (trimmed.contains("unsafe {")
            || trimmed.starts_with("unsafe fn ")
            || trimmed.contains(" unsafe fn "))
    {
        return Some((Severity::Warn, "unsafe", "Rust `unsafe` block/fn added"));
    }
    None
}

pub(super) fn has_call_token(line: &str, token: &str) -> bool {
    let mut start = 0;
    while let Some(rel) = line[start..].find(token) {
        let abs = start + rel;
        let ok_before = abs == 0
            || !line.as_bytes()[abs - 1].is_ascii_alphanumeric()
                && line.as_bytes()[abs - 1] != b'_'
                && line.as_bytes()[abs - 1] != b'.';
        if ok_before {
            return true;
        }
        start = abs + token.len();
    }
    false
}

pub(super) fn is_raw_sql_interp(trimmed: &str) -> bool {
    let upper = trimmed.to_ascii_uppercase();
    let has_sql = upper.contains("SELECT ") && upper.contains(" FROM ")
        || upper.contains("DELETE FROM ")
        || upper.contains("INSERT INTO ")
        || upper.contains("UPDATE ") && upper.contains(" SET ");
    if !has_sql {
        return false;
    }
    trimmed.contains("format!(")
        || has_py_fstring(trimmed)
        || trimmed.contains("${")
        || trimmed.contains("\" +")
}

fn has_py_fstring(s: &str) -> bool {
    let bytes = s.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if (b == b'f' || b == b'F')
            && matches!(bytes.get(i + 1), Some(b'"' | b'\''))
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'_')
        {
            return true;
        }
    }
    false
}

pub(super) fn detect_debug_leftover(ext: &str, trimmed: &str) -> Option<&'static str> {
    if matches!(ext, "js" | "ts" | "jsx" | "tsx" | "mjs" | "cjs") {
        if trimmed.contains("console.log(") {
            return Some("leftover `console.log(...)`");
        }
        if trimmed == "debugger;" || trimmed == "debugger" {
            return Some("leftover `debugger` statement");
        }
    }
    if ext == "rs" {
        if trimmed.contains("dbg!(") {
            return Some("leftover `dbg!(...)` macro");
        }
        if trimmed.contains("todo!(") || trimmed.contains("unimplemented!(") {
            return Some("placeholder `todo!()` / `unimplemented!()`");
        }
    }
    if ext == "py" && (trimmed.contains("breakpoint()") || trimmed.contains("pdb.set_trace()")) {
        return Some("leftover Python debugger breakpoint");
    }
    None
}

pub(super) fn is_test_decl(ext: &str, trimmed: &str) -> bool {
    match ext {
        // Match the test attribute (`#[test]` / `#[tokio::test]`) rather than both attribute and
        // `fn test_` so each Rust test isn't double-counted.
        "rs" => {
            trimmed == "#[test]"
                || trimmed == "#[tokio::test]"
                || trimmed.starts_with("#[test]")
                || trimmed.starts_with("#[tokio::test")
        }
        "py" => trimmed.starts_with("def test_") || trimmed.starts_with("async def test_"),
        "go" => trimmed.starts_with("func Test"),
        "js" | "ts" | "jsx" | "tsx" | "mjs" | "cjs" => {
            trimmed.starts_with("it(")
                || trimmed.starts_with("test(")
                || trimmed.starts_with("it.only(")
        }
        _ => false,
    }
}

pub(super) fn is_assertion_line(trimmed: &str) -> bool {
    trimmed.contains("assert!(")
        || trimmed.contains("assert_eq!(")
        || trimmed.contains("assert_ne!(")
        || trimmed.contains("expect(")
        || trimmed.contains("assert ")
        || trimmed.contains("pytest.raises(")
        || trimmed.contains("t.Fatal")
        || trimmed.contains("t.Error")
}

pub(super) fn is_test_skip_marker(trimmed: &str) -> bool {
    trimmed.starts_with("#[ignore")
        || [
            "it.skip(",
            "test.skip(",
            "describe.skip(",
            "context.skip(",
            "suite.skip(",
            "pytest.skip(",
        ]
        .iter()
        .any(|p| trimmed.contains(p))
        || trimmed.starts_with("xit(")
        || trimmed.starts_with("xtest(")
        || trimmed.contains("@pytest.mark.skip")
        || trimmed.contains("@unittest.skip")
        || trimmed.contains("t.Skip(")
        || trimmed.contains("t.SkipNow(")
}

pub(super) fn is_comment_line(trimmed: &str) -> bool {
    trimmed.starts_with("//")
        || (trimmed.starts_with('#') && !trimmed.starts_with("#[") && !trimmed.starts_with("#!["))
        || trimmed.starts_with("/*")
        || trimmed == "*"
        || trimmed.starts_with("* ")
        || trimmed.starts_with("*/")
        || trimmed.starts_with("<!--")
}

pub(super) fn has_todo_marker(trimmed: &str) -> bool {
    ["TODO", "FIXME", "HACK", "XXX"].iter().any(|m| {
        let Some(pos) = trimmed.find(m) else {
            return false;
        };
        let after = trimmed.as_bytes().get(pos + m.len()).copied();
        let before = pos
            .checked_sub(1)
            .and_then(|i| trimmed.as_bytes().get(i).copied());
        let ok_before = before.is_none_or(|b| !b.is_ascii_alphanumeric() && b != b'_');
        let ok_after = after.is_none_or(|b| matches!(b, b':' | b'(' | b' ' | b'-' | b'!'));
        ok_before && ok_after
    })
}

pub(super) fn is_comment_suppression(trimmed: &str) -> bool {
    trimmed.contains("eslint-disable")
        || trimmed.contains("@ts-ignore")
        || trimmed.contains("@ts-expect-error")
        || trimmed.contains("@ts-nocheck")
        || trimmed.contains("noqa")
        || trimmed.contains("type: ignore")
        || trimmed.contains("nolint")
        || trimmed.contains("biome-ignore")
}

pub(super) fn is_attr_suppression(trimmed: &str) -> bool {
    trimmed.starts_with("#[allow(")
        || trimmed.starts_with("#![allow(")
        || trimmed.starts_with("#[expect(")
}

pub(super) fn is_python_except_header(trimmed: &str) -> bool {
    (trimmed == "except:" || trimmed.starts_with("except ")) && trimmed.contains(':')
}

pub(super) fn is_empty_catch_single_line(trimmed: &str) -> bool {
    let compact: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.contains("catch{}") {
        return true;
    }
    let mut rest = compact.as_str();
    while let Some(pos) = rest.find("catch(") {
        let after = &rest[pos + "catch(".len()..];
        let mut depth = 1usize;
        let mut close_idx = None;
        for (i, ch) in after.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close_idx = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        if let Some(ci) = close_idx
            && after[ci + 1..].starts_with("{}")
        {
            return true;
        }
        rest = after;
    }
    false
}

pub(super) fn is_catch_open_line(trimmed: &str) -> bool {
    (trimmed.contains("catch ") || trimmed.contains("catch(")) && trimmed.ends_with('{')
}

pub(super) fn is_sensitive_filename(path: &str) -> bool {
    redact::is_sensitive_filename(path)
}

pub(super) fn is_test_path(path: &str) -> bool {
    let low = path.replace('\\', "/").to_ascii_lowercase();
    let fname = file_basename(&low);
    low.starts_with("tests/")
        || low.contains("/tests/")
        || low.starts_with("test/")
        || low.contains("/test/")
        || low.contains("/__tests__/")
        || low.starts_with("fixtures/")
        || low.contains("/fixtures/")
        || fname.contains(".test.")
        || fname.contains(".spec.")
        || fname.ends_with("_test.rs")
        || fname.ends_with("_test.go")
        || fname.ends_with("_test.py")
        || (fname.starts_with("test_") && fname.ends_with(".py"))
}

pub(super) fn is_doc_path(path: &str, ext: &str) -> bool {
    let low = path.replace('\\', "/").to_ascii_lowercase();
    matches!(
        ext,
        "md" | "txt" | "rst" | "adoc" | "svg" | "png" | "jpg" | "jpeg" | "gif"
    ) || low.starts_with("docs/")
        || low.contains("/docs/")
}

pub(super) fn is_code_ext(ext: &str) -> bool {
    matches!(
        ext,
        "rs" | "py"
            | "js"
            | "ts"
            | "jsx"
            | "tsx"
            | "mjs"
            | "cjs"
            | "go"
            | "java"
            | "kt"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "cc"
            | "cs"
            | "rb"
            | "php"
            | "swift"
            | "sh"
    )
}

pub(super) fn file_basename(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

pub(super) fn parse_diff_git_path(rest: &str) -> String {
    // Handle `a/foo b/bar` including quoted paths containing spaces.
    if let Some(idx) = rest.rfind(" \"b/") {
        let unq = unquote_git_path(&rest[idx + 1..]);
        return unq.strip_prefix("b/").unwrap_or(&unq).to_string();
    }
    if let Some(idx) = rest.rfind(" b/") {
        return rest[idx + 3..].trim().to_string();
    }
    let tail = rest.split_whitespace().last().unwrap_or("unknown");
    tail.strip_prefix("b/").unwrap_or(tail).to_string()
}

pub(super) fn unquote_git_path(raw: &str) -> String {
    let s = raw.trim();
    let Some(inner) = s.strip_prefix('"').and_then(|x| x.strip_suffix('"')) else {
        return s.to_string();
    };
    let bytes = inner.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            match bytes[i + 1] {
                b'"' => {
                    out.push(b'"');
                    i += 2;
                }
                b'\\' => {
                    out.push(b'\\');
                    i += 2;
                }
                b't' => {
                    out.push(b'\t');
                    i += 2;
                }
                b'n' => {
                    out.push(b'\n');
                    i += 2;
                }
                b'r' => {
                    out.push(b'\r');
                    i += 2;
                }
                b'0'..=b'3'
                    if i + 3 < bytes.len()
                        && matches!(bytes[i + 2], b'0'..=b'7')
                        && matches!(bytes[i + 3], b'0'..=b'7') =>
                {
                    let val = (bytes[i + 1] - b'0') * 64
                        + (bytes[i + 2] - b'0') * 8
                        + (bytes[i + 3] - b'0');
                    out.push(val);
                    i += 4;
                }
                other => {
                    out.push(other);
                    i += 2;
                }
            }
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(super) fn parse_hunk_new_start_and_context(line: &str) -> Option<(usize, Option<&str>)> {
    let rest = line.strip_prefix("@@ ")?;
    let (_, after_old) = rest.split_once(" +")?;
    let (new_part, tail) = after_old.split_once(" @@")?;
    let start_str = new_part.split(',').next()?;
    let start = start_str.trim().parse().ok()?;
    let ctx = tail.trim();
    Some((start, (!ctx.is_empty()).then_some(ctx)))
}

pub(super) fn truncate_bytes(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", &s[..end])
}
