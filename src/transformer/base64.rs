//! Fast, zero-regex elision of large embedded base64 payloads (`>= 1024` chars).
//!
//! Embedded images, fonts, PDFs, and data URLs inside JSON, HTML, or CI logs often
//! account for 90%+ of payload bytes with zero useful signal for coding agents.
//! Replacement markers contain no quotes or backslashes so JSON validity stays intact.

use std::borrow::Cow;

/// Minimum contiguous base64 payload length to elide (~768 decoded bytes).
pub const MIN_RUN: usize = 1024;

/// Replaces long base64 payloads (and `data:<mime>;base64,...` URIs) with a compact
/// size marker like `[base64: image/png, 12.4KB]` or `[base64: 12.4KB]`.
///
/// Fast path: returns `Cow::Borrowed(input)` with zero allocation when `input.len() < MIN_RUN`.
pub fn elide(input: &str) -> Cow<'_, str> {
    if input.len() < MIN_RUN {
        return Cow::Borrowed(input);
    }

    let bytes = input.as_bytes();
    let mut out: Option<String> = None;
    let mut copied_up_to = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        // Check for explicit `data:<mime>;base64,` prefix first.
        if bytes[i] == b'd'
            && input[i..].starts_with("data:")
            && let Some((mime, payload_start)) = parse_data_uri_base64_prefix(input, i)
        {
            let payload_end = scan_base64_end(bytes, payload_start, true);
            let payload_len = payload_end - payload_start;
            if payload_len >= MIN_RUN {
                let buf = out.get_or_insert_with(|| String::with_capacity(input.len() / 2));
                buf.push_str(&input[copied_up_to..i]);
                let decoded_bytes = (payload_len * 3) / 4;
                buf.push_str(&format!("[base64: {mime}, {}]", fmt_size(decoded_bytes)));
                copied_up_to = payload_end;
                i = payload_end;
                continue;
            }
        }

        if is_std_base64_byte(bytes[i]) {
            let start = i;
            let end = scan_base64_end(bytes, start, false);
            let len = end - start;
            if len >= MIN_RUN && looks_like_real_base64(&bytes[start..end]) {
                let buf = out.get_or_insert_with(|| String::with_capacity(input.len() / 2));
                buf.push_str(&input[copied_up_to..start]);
                let decoded_bytes = (len * 3) / 4;
                buf.push_str(&format!("[base64: {}]", fmt_size(decoded_bytes)));
                copied_up_to = end;
                i = end;
                continue;
            }
            i = end;
            continue;
        }

        // Advance safely past any non-ASCII byte without slicing mid-UTF-8 char.
        i += 1;
    }

    match out {
        Some(mut buf) => {
            buf.push_str(&input[copied_up_to..]);
            Cow::Owned(buf)
        }
        None => Cow::Borrowed(input),
    }
}

/// Applies [`elide`] line-by-line to Markdown text while never modifying fenced code blocks
/// (` ``` ` or `~~~`).
pub fn elide_markdown_outside_code_fences(input: &str) -> Cow<'_, str> {
    if input.len() < MIN_RUN {
        return Cow::Borrowed(input);
    }

    let mut fence: Option<(u8, usize)> = None;
    let mut changed = false;
    let mut out = String::with_capacity(input.len());

    for segment in input.split_inclusive('\n') {
        let trimmed = segment.trim_start();
        let bytes = trimmed.as_bytes();
        if let Some((fence_ch, fence_len)) = fence {
            out.push_str(segment);
            let close_len = bytes.iter().take_while(|&&b| b == fence_ch).count();
            if close_len >= fence_len && trimmed[close_len..].trim().is_empty() {
                fence = None;
            }
            continue;
        }

        if let Some(&ch) = bytes.first()
            && (ch == b'`' || ch == b'~')
        {
            let fence_len = bytes.iter().take_while(|&&b| b == ch).count();
            if fence_len >= 3 {
                fence = Some((ch, fence_len));
                out.push_str(segment);
                continue;
            }
        }

        match elide(segment) {
            Cow::Borrowed(s) => out.push_str(s),
            Cow::Owned(s) => {
                changed = true;
                out.push_str(&s);
            }
        }
    }

    if changed {
        Cow::Owned(out)
    } else {
        Cow::Borrowed(input)
    }
}

fn parse_data_uri_base64_prefix(input: &str, start: usize) -> Option<(&str, usize)> {
    let tail = &input[start + 5..];
    let mut limit = tail.len().min(96);
    while limit > 0 && !tail.is_char_boundary(limit) {
        limit -= 1;
    }
    let prefix = &tail[..limit];
    let semi = prefix.find(";base64,")?;
    let mime = &prefix[..semi];
    if mime.is_empty()
        || !mime.contains('/')
        || !mime
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'+' | b'-' | b'.'))
    {
        return None;
    }
    Some((mime, start + 5 + semi + ";base64,".len()))
}

fn is_std_base64_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'+' || b == b'/'
}

fn is_url_base64_byte(b: u8) -> bool {
    is_std_base64_byte(b) || b == b'-' || b == b'_'
}

fn scan_base64_end(bytes: &[u8], start: usize, allow_url_safe: bool) -> usize {
    let mut i = start;
    while i < bytes.len() {
        let b = bytes[i];
        let ok = if allow_url_safe {
            is_url_base64_byte(b)
        } else {
            is_std_base64_byte(b)
        };
        if !ok {
            break;
        }
        i += 1;
    }
    // Consume up to 2 trailing `=` padding bytes.
    let mut eq = 0;
    while i < bytes.len() && bytes[i] == b'=' && eq < 2 {
        i += 1;
        eq += 1;
    }
    i
}

/// Guards against eliding long monotonous strings (like `aaaa...` or pure hex/words).
/// Real base64 of arbitrary binary data mixes uppercase, lowercase, and digits.
fn looks_like_real_base64(run: &[u8]) -> bool {
    let (mut upper, mut lower, mut digit) = (false, false, false);
    // Sample up to the first 512 bytes for O(1) verification.
    for &b in run.iter().take(512) {
        if b.is_ascii_uppercase() {
            upper = true;
        } else if b.is_ascii_lowercase() {
            lower = true;
        } else if b.is_ascii_digit() {
            digit = true;
        }
        if upper && lower && digit {
            return true;
        }
    }
    false
}

fn fmt_size(bytes: usize) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1}MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1}KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes}B")
    }
}
