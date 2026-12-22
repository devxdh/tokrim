//! HTML entity decoding, tag attribute extraction, and SPA metadata helpers.

use std::borrow::Cow;

use super::extract_tag_inner;

/// Extracts an attribute value (`attr="val"`, `attr='val'`, or unquoted) from a raw tag,
/// decoding HTML entities in the returned value.
pub(super) fn extract_attr(tag_raw: &str, attr: &str) -> Option<String> {
    let lower = tag_raw.to_ascii_lowercase();
    let pat = format!("{}=", attr);
    let mut from = 0;
    let idx = loop {
        let rel = lower[from..].find(&pat)?;
        let candidate = from + rel;
        let prev_ok = candidate == 0 || lower.as_bytes()[candidate - 1].is_ascii_whitespace();
        let in_quotes = is_inside_quotes(&tag_raw[..candidate]);
        if prev_ok && !in_quotes {
            break candidate;
        }
        from = candidate + pat.len();
    };
    let rest = tag_raw[idx + pat.len()..].trim_start();
    let quote = rest.chars().next()?;
    let val = if quote == '"' || quote == '\'' {
        let inner = &rest[1..];
        let end = inner.find(quote)?;
        &inner[..end]
    } else {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        &rest[..end]
    };
    Some(super::entities::decode_entities(val).into_owned())
}

fn is_inside_quotes(prefix: &str) -> bool {
    let mut in_quote: Option<char> = None;
    for ch in prefix.chars() {
        match in_quote {
            Some(q) if ch == q => in_quote = None,
            None if ch == '"' || ch == '\'' => in_quote = Some(ch),
            _ => {}
        }
    }
    in_quote.is_some()
}

/// Extracts `language-xxx` or `lang-xxx` from `<code class="...">`.
pub(super) fn extract_code_language(tag_raw: &str) -> Option<String> {
    let class_attr = extract_attr(tag_raw, "class")?;
    for token in class_attr.split_whitespace() {
        if let Some(lang) = token
            .strip_prefix("language-")
            .or_else(|| token.strip_prefix("lang-"))
            && !lang.is_empty()
            && lang
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'+'))
        {
            return Some(lang.to_string());
        }
    }
    None
}

/// Extracts `<title>` and `<meta name="description">` / `og:description` for JS-rendered SPAs.
pub(super) fn extract_spa_metadata(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut parts = Vec::new();

    if let Some(title) = extract_tag_inner(html, &lower, "title") {
        let clean = decode_entities(title.trim());
        if !clean.trim().is_empty() {
            parts.push(format!("# {}", clean.trim()));
        }
    }

    let mut pos = 0;
    while let Some(rel) = lower[pos..].find("<meta") {
        let start = pos + rel;
        let Some(gt_rel) = lower[start..].find('>') else {
            break;
        };
        let tag_raw = &html[start + 1..start + gt_rel];
        let name = extract_attr(tag_raw, "name")
            .or_else(|| extract_attr(tag_raw, "property"))
            .unwrap_or_default()
            .to_ascii_lowercase();
        if matches!(name.as_str(), "description" | "og:description")
            && let Some(content) = extract_attr(tag_raw, "content")
        {
            let clean = decode_entities(content.trim());
            if !clean.trim().is_empty() {
                parts.push(clean.trim().to_string());
            }
        }
        pos = start + gt_rel + 1;
    }

    if parts.is_empty() {
        String::new()
    } else {
        parts.join("\n\n") + "\n"
    }
}

/// Decodes common named and numeric HTML entities without allocating when `&` is absent.
pub(super) fn decode_entities(s: &str) -> Cow<'_, str> {
    if !s.contains('&') {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';')
            && semi <= 10
        {
            let tok = &after[..semi];
            if let Some(ch) = decode_entity_token(tok) {
                out.push_str(ch);
                rest = &after[semi + 1..];
                continue;
            }
            if let Some(ch) = decode_numeric_entity(tok) {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    Cow::Owned(out)
}

fn decode_numeric_entity(tok: &str) -> Option<char> {
    let num_str = tok.strip_prefix('#')?;
    let code = if let Some(hex) = num_str
        .strip_prefix('x')
        .or_else(|| num_str.strip_prefix('X'))
    {
        u32::from_str_radix(hex, 16).ok()?
    } else {
        num_str.parse::<u32>().ok()?
    };
    if code == 0 {
        return None;
    }
    char::from_u32(code)
}

fn decode_entity_token(tok: &str) -> Option<&'static str> {
    match tok {
        "amp" => Some("&"),
        "lt" => Some("<"),
        "gt" => Some(">"),
        "quot" => Some("\""),
        "apos" | "#39" | "#x27" | "#X27" => Some("'"),
        "nbsp" | "ensp" | "emsp" => Some(" "),
        "mdash" => Some("—"),
        "ndash" => Some("–"),
        "hellip" => Some("…"),
        "rsquo" | "lsquo" => Some("'"),
        "rdquo" | "ldquo" => Some("\""),
        "rarr" => Some("→"),
        "larr" => Some("←"),
        "copy" => Some("©"),
        "reg" => Some("®"),
        "trade" => Some("™"),
        "times" => Some("×"),
        "middot" => Some("·"),
        "bull" => Some("•"),
        _ => None,
    }
}
