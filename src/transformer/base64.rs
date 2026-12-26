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
            let (end, b64_len) = scan_base64_or_wrapped(bytes, start);
            if b64_len >= MIN_RUN && looks_like_real_base64(&bytes[start..end]) {
                let buf = out.get_or_insert_with(|| String::with_capacity(input.len() / 2));
                buf.push_str(&input[copied_up_to..start]);
                let decoded_bytes = (b64_len * 3) / 4;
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
    let mut out: Option<String> = None;
    let mut copied_up_to = 0usize;
    let mut pending_start = 0usize;
    let mut offset = 0usize;

    for segment in input.split_inclusive('\n') {
        let seg_start = offset;
        let seg_end = offset + segment.len();
        offset = seg_end;
        let trimmed = segment.trim_start();
        let bytes = trimmed.as_bytes();

        if let Some((fence_ch, fence_len)) = fence {
            let close_len = bytes.iter().take_while(|&&b| b == fence_ch).count();
            if close_len >= fence_len && trimmed[close_len..].trim().is_empty() {
                fence = None;
                pending_start = seg_end;
            }
            continue;
        }

        if let Some(&ch) = bytes.first()
            && (ch == b'`' || ch == b'~')
        {
            let fence_len = bytes.iter().take_while(|&&b| b == ch).count();
            if fence_len >= 3 {
                // Elide the whole non-fence region at once so line-wrapped base64
                // blocks (60-80 chars/line) are detected, then skip the fence body.
                elide_markdown_region(input, &mut out, &mut copied_up_to, pending_start, seg_start);
                fence = Some((ch, fence_len));
                pending_start = seg_end;
                continue;
            }
        }
    }
    elide_markdown_region(input, &mut out, &mut copied_up_to, pending_start, offset);

    match out {
        Some(mut buf) => {
            buf.push_str(&input[copied_up_to..]);
            Cow::Owned(buf)
        }
        None => Cow::Borrowed(input),
    }
}

/// Elides base64 in `input[region_start..region_end]`, appending the rewritten slice and any
/// intervening fence bytes to `out` only when something was actually elided.
fn elide_markdown_region(
    input: &str,
    out: &mut Option<String>,
    copied_up_to: &mut usize,
    region_start: usize,
    region_end: usize,
) {
    if region_start >= region_end {
        return;
    }
    if let Cow::Owned(elided) = elide(&input[region_start..region_end]) {
        let buf = out.get_or_insert_with(|| String::with_capacity(input.len()));
        buf.push_str(&input[*copied_up_to..region_start]);
        buf.push_str(&elided);
        *copied_up_to = region_end;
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

/// Scans a contiguous standard base64 run OR an RFC 2045 line-wrapped base64 block
/// (60–80 base64 chars per line separated by `\n` or `\r\n`, such as GitHub `/contents`
/// and `/license` API responses). Returns `(end_byte_idx, base64_char_count)`.
fn scan_base64_or_wrapped(bytes: &[u8], start: usize) -> (usize, usize) {
    let first_end = scan_base64_end(bytes, start, false);
    let first_len = first_end - start;
    // Standard MIME / GitHub / OpenSSL line-wrapped base64 uses fixed 60–80 char lines.
    if !(60..=80).contains(&first_len) {
        return (first_end, first_len);
    }

    let mut pos = first_end;
    let mut total_b64 = first_len;
    let mut lines = 1usize;

    loop {
        let nl_len = if bytes.get(pos) == Some(&b'\n') {
            1
        } else if bytes.get(pos) == Some(&b'\r') && bytes.get(pos + 1) == Some(&b'\n') {
            2
        } else {
            break;
        };
        let next_start = pos + nl_len;
        if next_start >= bytes.len() || !is_std_base64_byte(bytes[next_start]) {
            // Allow trailing newline after final wrapped block.
            if lines >= 2 {
                pos = next_start;
            }
            break;
        }
        let next_end = scan_base64_end(bytes, next_start, false);
        let next_len = next_end - next_start;
        if next_len == 0 || next_len > 80 {
            break;
        }
        pos = next_end;
        total_b64 += next_len;
        lines += 1;
        // A shorter line (or one ending in `=`) terminates the wrapped block.
        if next_len < 60 || bytes[next_end - 1] == b'=' {
            if bytes.get(pos) == Some(&b'\n') {
                pos += 1;
            } else if bytes.get(pos) == Some(&b'\r') && bytes.get(pos + 1) == Some(&b'\n') {
                pos += 2;
            }
            break;
        }
    }

    if lines >= 2 {
        (pos, total_b64)
    } else {
        (first_end, first_len)
    }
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
