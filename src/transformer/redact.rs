//! Zero-dependency deterministic credential and private-key redactor.
//!
//! Strips high-confidence secret formats (PEM private key blocks, prefixed cloud/API
//! tokens, and `Authorization: Bearer ...` headers) before tool outputs enter an LLM
//! context window. Opt-out via `TOKRIM_REDACT=0`.
//!
//! Designed for zero false positives on source code, git SHAs, or ordinary prose:
//! every rule requires a strict, unambiguous vendor prefix or PEM envelope and checks
//! token boundaries.

use std::borrow::Cow;

/// Returns `false` only when `TOKRIM_REDACT=0` is explicitly set.
pub fn is_enabled() -> bool {
    std::env::var_os("TOKRIM_REDACT").is_none_or(|v| v != "0")
}

/// Returns `true` when `path` names a credential, private-key, or secret config file.
/// Excludes safe templates like `.env.example`, `.env.sample`, `.env.template`, and `.env.dist`.
pub fn is_sensitive_filename(path: &str) -> bool {
    let name = path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .to_ascii_lowercase();
    if matches!(
        name.as_str(),
        ".env.example" | ".env.sample" | ".env.template" | ".env.dist"
    ) {
        return false;
    }
    name == ".env"
        || name.starts_with(".env.")
        || matches!(
            name.as_str(),
            "id_rsa" | "id_ed25519" | "id_ecdsa" | "credentials.json" | ".npmrc" | ".pypirc"
        )
        || name.ends_with(".pem")
        || name.ends_with(".key")
        || name.ends_with(".p12")
        || name.ends_with(".pfx")
        || name.ends_with(".jks")
}

/// Redacts high-confidence secrets and PEM private-key blocks from `input` when enabled.
/// Returns [`Cow::Borrowed`] with zero allocations when nothing matches.
pub fn redact_secrets(input: &str) -> Cow<'_, str> {
    if !is_enabled() || input.is_empty() {
        return Cow::Borrowed(input);
    }
    redact_secrets_always(input)
}

/// Unconditional redaction entrypoint (ignores `TOKRIM_REDACT`, useful for deterministic tests).
pub fn redact_secrets_always(input: &str) -> Cow<'_, str> {
    if !might_contain_secret(input) {
        return Cow::Borrowed(input);
    }

    match redact_pem_blocks(input) {
        Cow::Borrowed(_) => redact_inline_tokens(input),
        Cow::Owned(pem_cleaned) => match redact_inline_tokens(&pem_cleaned) {
            Cow::Borrowed(_) => Cow::Owned(pem_cleaned),
            Cow::Owned(both_cleaned) => Cow::Owned(both_cleaned),
        },
    }
}

/// Cheap substring pre-filter so clean outputs take the zero-allocation fast path.
fn might_contain_secret(s: &str) -> bool {
    const TRIGGERS: &[&str] = &[
        "PRIVATE KEY-----",
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "ghr_",
        "github_pat_",
        "glpat-",
        "sk-ant-",
        "sk-proj-",
        "sk-svcacct-",
        "AKIA",
        "ASIA",
        "ABIA",
        "ACCA",
        "AIza",
        "xoxb-",
        "xoxp-",
        "xoxa-",
        "xoxr-",
        "xoxs-",
        "npm_",
    ];
    TRIGGERS.iter().any(|t| s.contains(t))
        || s.as_bytes()
            .windows(b"bearer ".len())
            .any(|w| w.eq_ignore_ascii_case(b"bearer "))
}

/// Replaces `-----BEGIN ... PRIVATE KEY----- ... -----END ... PRIVATE KEY-----` blocks
/// with `[REDACTED:PRIVATE_KEY]`.
fn redact_pem_blocks(input: &str) -> Cow<'_, str> {
    if !input.contains("PRIVATE KEY-----") {
        return Cow::Borrowed(input);
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    let mut changed = false;

    while let Some(begin_rel) = rest.find("-----BEGIN ") {
        let label_start = begin_rel + "-----BEGIN ".len();
        let Some(close_rel) = rest[label_start..].find("-----") else {
            break;
        };
        let label = &rest[label_start..label_start + close_rel];
        if !label.ends_with("PRIVATE KEY")
            || !label
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b' ')
        {
            out.push_str(&rest[..label_start]);
            rest = &rest[label_start..];
            continue;
        }
        let end_marker = format!("-----END {label}-----");
        let body_start = label_start + close_rel + 5;
        if let Some(end_rel) = rest[body_start..].find(&end_marker) {
            out.push_str(&rest[..begin_rel]);
            out.push_str("[REDACTED:PRIVATE_KEY]");
            rest = &rest[body_start + end_rel + end_marker.len()..];
            changed = true;
        } else {
            // Truncated/standalone private key header: redact the header plus any contiguous
            // PEM base64/header body lines without wiping unrelated trailing prose or JSON syntax.
            let body = &rest[body_start..];
            let consumed = scan_truncated_pem_body(body);
            out.push_str(&rest[..begin_rel]);
            out.push_str("[REDACTED:PRIVATE_KEY]");
            rest = &body[consumed..];
            changed = true;
        }
    }

    if !changed {
        return Cow::Borrowed(input);
    }
    out.push_str(rest);
    Cow::Owned(out)
}

/// Scans contiguous PEM base64/header lines after an unterminated `-----BEGIN ... PRIVATE KEY-----`.
/// Returns `0` when no key material follows so trailing prose/JSON stays intact.
fn scan_truncated_pem_body(body: &str) -> usize {
    let bytes = body.as_bytes();
    let mut b64_bytes = 0usize;

    // Handle JSON-escaped `\n` inline payloads (`-----BEGIN ...-----\nMIIE...`) without
    // consuming past the closing quote.
    if body.starts_with("\\n") {
        let mut j = 2usize;
        while j < bytes.len() {
            if bytes[j..].starts_with(b"\\n") || bytes[j..].starts_with(b"\\r") {
                j += 2;
                continue;
            }
            if is_pem_b64_byte(bytes[j]) {
                b64_bytes += 1;
                j += 1;
                continue;
            }
            break;
        }
        return if b64_bytes >= 8 { j } else { 0 };
    }

    let mut pos = if body.starts_with("\r\n") {
        2
    } else if body.starts_with('\n') {
        1
    } else {
        return 0;
    };

    let mut consumed = pos;
    while pos < bytes.len() {
        let line_end = bytes[pos..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(bytes.len(), |rel| pos + rel + 1);
        let raw_line = &body[pos..line_end];
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            pos = line_end;
            continue;
        }
        if trimmed.starts_with("Proc-Type:") || trimmed.starts_with("DEK-Info:") {
            pos = line_end;
            consumed = pos;
            continue;
        }
        if trimmed.bytes().all(is_pem_b64_byte) {
            b64_bytes += trimmed.len();
            pos = line_end;
            consumed = pos;
            continue;
        }
        let prefix_len = raw_line.bytes().take_while(|&b| is_pem_b64_byte(b)).count();
        if prefix_len >= 8 {
            b64_bytes += prefix_len;
            consumed = pos + prefix_len;
        }
        break;
    }

    if b64_bytes >= 8 { consumed } else { 0 }
}

fn is_pem_b64_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=')
}

struct TokenRule {
    prefix: &'static str,
    min_total_len: usize,
    exact_total_len: Option<usize>,
    tag: &'static str,
    allow_dash: bool,
    allow_underscore: bool,
    uppercase_alnum_only: bool,
}

const TOKEN_RULES: &[TokenRule] = &[
    TokenRule {
        prefix: "github_pat_",
        min_total_len: 30,
        exact_total_len: None,
        tag: "[REDACTED:GITHUB_TOKEN]",
        allow_dash: false,
        allow_underscore: true,
        uppercase_alnum_only: false,
    },
    TokenRule {
        prefix: "ghp_",
        min_total_len: 24,
        exact_total_len: None,
        tag: "[REDACTED:GITHUB_TOKEN]",
        allow_dash: false,
        allow_underscore: true,
        uppercase_alnum_only: false,
    },
    TokenRule {
        prefix: "gho_",
        min_total_len: 24,
        exact_total_len: None,
        tag: "[REDACTED:GITHUB_TOKEN]",
        allow_dash: false,
        allow_underscore: true,
        uppercase_alnum_only: false,
    },
    TokenRule {
        prefix: "ghu_",
        min_total_len: 24,
        exact_total_len: None,
        tag: "[REDACTED:GITHUB_TOKEN]",
        allow_dash: false,
        allow_underscore: true,
        uppercase_alnum_only: false,
    },
    TokenRule {
        prefix: "ghs_",
        min_total_len: 24,
        exact_total_len: None,
        tag: "[REDACTED:GITHUB_TOKEN]",
        allow_dash: false,
        allow_underscore: true,
        uppercase_alnum_only: false,
    },
    TokenRule {
        prefix: "ghr_",
        min_total_len: 24,
        exact_total_len: None,
        tag: "[REDACTED:GITHUB_TOKEN]",
        allow_dash: false,
        allow_underscore: true,
        uppercase_alnum_only: false,
    },
    TokenRule {
        prefix: "glpat-",
        min_total_len: 20,
        exact_total_len: None,
        tag: "[REDACTED:GITLAB_TOKEN]",
        allow_dash: true,
        allow_underscore: true,
        uppercase_alnum_only: false,
    },
    TokenRule {
        prefix: "sk-ant-",
        min_total_len: 24,
        exact_total_len: None,
        tag: "[REDACTED:API_KEY]",
        allow_dash: true,
        allow_underscore: true,
        uppercase_alnum_only: false,
    },
    TokenRule {
        prefix: "sk-proj-",
        min_total_len: 24,
        exact_total_len: None,
        tag: "[REDACTED:API_KEY]",
        allow_dash: true,
        allow_underscore: true,
        uppercase_alnum_only: false,
    },
    TokenRule {
        prefix: "sk-svcacct-",
        min_total_len: 24,
        exact_total_len: None,
        tag: "[REDACTED:API_KEY]",
        allow_dash: true,
        allow_underscore: true,
        uppercase_alnum_only: false,
    },
    TokenRule {
        prefix: "AKIA",
        min_total_len: 20,
        exact_total_len: Some(20),
        tag: "[REDACTED:AWS_KEY]",
        allow_dash: false,
        allow_underscore: false,
        uppercase_alnum_only: true,
    },
    TokenRule {
        prefix: "ASIA",
        min_total_len: 20,
        exact_total_len: Some(20),
        tag: "[REDACTED:AWS_KEY]",
        allow_dash: false,
        allow_underscore: false,
        uppercase_alnum_only: true,
    },
    TokenRule {
        prefix: "ABIA",
        min_total_len: 20,
        exact_total_len: Some(20),
        tag: "[REDACTED:AWS_KEY]",
        allow_dash: false,
        allow_underscore: false,
        uppercase_alnum_only: true,
    },
    TokenRule {
        prefix: "ACCA",
        min_total_len: 20,
        exact_total_len: Some(20),
        tag: "[REDACTED:AWS_KEY]",
        allow_dash: false,
        allow_underscore: false,
        uppercase_alnum_only: true,
    },
    TokenRule {
        prefix: "AIza",
        min_total_len: 39,
        exact_total_len: Some(39),
        tag: "[REDACTED:GOOGLE_API_KEY]",
        allow_dash: true,
        allow_underscore: true,
        uppercase_alnum_only: false,
    },
    TokenRule {
        prefix: "xoxb-",
        min_total_len: 24,
        exact_total_len: None,
        tag: "[REDACTED:SLACK_TOKEN]",
        allow_dash: true,
        allow_underscore: false,
        uppercase_alnum_only: false,
    },
    TokenRule {
        prefix: "xoxp-",
        min_total_len: 24,
        exact_total_len: None,
        tag: "[REDACTED:SLACK_TOKEN]",
        allow_dash: true,
        allow_underscore: false,
        uppercase_alnum_only: false,
    },
    TokenRule {
        prefix: "xoxa-",
        min_total_len: 24,
        exact_total_len: None,
        tag: "[REDACTED:SLACK_TOKEN]",
        allow_dash: true,
        allow_underscore: false,
        uppercase_alnum_only: false,
    },
    TokenRule {
        prefix: "xoxr-",
        min_total_len: 24,
        exact_total_len: None,
        tag: "[REDACTED:SLACK_TOKEN]",
        allow_dash: true,
        allow_underscore: false,
        uppercase_alnum_only: false,
    },
    TokenRule {
        prefix: "xoxs-",
        min_total_len: 24,
        exact_total_len: None,
        tag: "[REDACTED:SLACK_TOKEN]",
        allow_dash: true,
        allow_underscore: false,
        uppercase_alnum_only: false,
    },
    TokenRule {
        prefix: "npm_",
        min_total_len: 32,
        exact_total_len: None,
        tag: "[REDACTED:NPM_TOKEN]",
        allow_dash: false,
        allow_underscore: false,
        uppercase_alnum_only: false,
    },
];

fn is_boundary_before(bytes: &[u8], pos: usize) -> bool {
    if pos == 0 {
        return true;
    }
    let prev = bytes[pos - 1];
    !(prev.is_ascii_alphanumeric() || prev == b'_')
}

fn is_token_char(b: u8, rule: &TokenRule) -> bool {
    if rule.uppercase_alnum_only {
        b.is_ascii_uppercase() || b.is_ascii_digit()
    } else {
        b.is_ascii_alphanumeric()
            || (rule.allow_dash && b == b'-')
            || (rule.allow_underscore && b == b'_')
    }
}

fn is_bearer_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'+' | b'/' | b'=')
}

/// Returns true when a matched secret looks like a documented placeholder or unit-test fixture
/// (e.g. AWS's `AKIAIOSFODNN7EXAMPLE`, `sk-test-dummy-...`, `your_api_key_...`, `xxxxxxxx...`).
///
/// Why: SWE-bench / SkillsBench suites and docs often assert exact literal fixture keys; skipping
/// obvious synthetic placeholders avoids corrupting test expectations while keeping real secrets masked.
fn is_synthetic_placeholder(tok: &str) -> bool {
    if tok.eq_ignore_ascii_case("AKIAIOSFODNN7EXAMPLE") {
        return true;
    }
    let lower = tok.to_ascii_lowercase();
    const MARKERS: &[&str] = &[
        "example",
        "dummy",
        "placeholder",
        "fake_key",
        "fake-key",
        "fake_token",
        "fake-token",
        "your_api_key",
        "your-api-key",
        "your_token",
        "your-token",
        "test_key",
        "test-key",
        "test_token",
        "test-token",
        "xxxxxxxx",
        "00000000",
    ];
    MARKERS.iter().any(|m| lower.contains(m))
}

/// Scans `input` in a single UTF-8-safe pass, masking matched vendor tokens and
/// `Authorization: Bearer <token>` values.
fn redact_inline_tokens(input: &str) -> Cow<'_, str> {
    let bytes = input.as_bytes();
    let mut out = String::new();
    let mut last_copied = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        // Check `Bearer <token>` (case-insensitive on "Bearer ").
        if (bytes[i] == b'B' || bytes[i] == b'b')
            && i + 7 < bytes.len()
            && input[i..]
                .get(..7)
                .is_some_and(|h| h.eq_ignore_ascii_case("bearer "))
            && is_boundary_before(bytes, i)
        {
            let tok_start = i + 7;
            let mut j = tok_start;
            while j < bytes.len() && is_bearer_token_char(bytes[j]) {
                j += 1;
            }
            let tok_len = j - tok_start;
            let tok_slice = &input[tok_start..j];
            if tok_len >= 20 && !is_synthetic_placeholder(tok_slice) {
                out.push_str(&input[last_copied..tok_start]);
                out.push_str("[REDACTED:BEARER_TOKEN]");
                last_copied = j;
                i = j;
                continue;
            }
        }

        // Check vendor-prefixed secrets only at ASCII token boundaries.
        if bytes[i].is_ascii_alphabetic() && is_boundary_before(bytes, i) {
            let mut matched = false;
            for rule in TOKEN_RULES {
                if bytes[i..].starts_with(rule.prefix.as_bytes()) {
                    let mut j = i + rule.prefix.len();
                    while j < bytes.len() && is_token_char(bytes[j], rule) {
                        j += 1;
                    }
                    let total_len = j - i;
                    let len_ok = match rule.exact_total_len {
                        Some(exact) => {
                            total_len == exact
                                && (j == bytes.len()
                                    || !(bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_'))
                        }
                        None => total_len >= rule.min_total_len,
                    };
                    if len_ok && !is_synthetic_placeholder(&input[i..j]) {
                        out.push_str(&input[last_copied..i]);
                        out.push_str(rule.tag);
                        last_copied = j;
                        i = j;
                        matched = true;
                        break;
                    }
                }
            }
            if matched {
                continue;
            }
        }

        // Advance by full UTF-8 char width so we never land mid-character.
        let ch = input[i..].chars().next().unwrap();
        i += ch.len_utf8();
    }

    if last_copied == 0 {
        Cow::Borrowed(input)
    } else {
        out.push_str(&input[last_copied..]);
        Cow::Owned(out)
    }
}
