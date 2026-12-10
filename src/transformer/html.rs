use memchr::memchr;

use crate::transformer::{TransformContext, TransformResult, Transformer};

/// Deterministic HTML-to-Markdown compactor for HTTP web pages and search results.
///
/// Uses a single-pass byte/tag scanner instead of a full DOM parser so it runs in
/// sub-millisecond time with minimal memory overhead.
pub struct HtmlTransformer;

impl Transformer for HtmlTransformer {
    fn transform(
        &self,
        input: &[u8],
        _ctx: &TransformContext<'_>,
    ) -> TransformResult {
        let Ok(raw_text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        let (status_prefix, body) = split_http_headers(raw_text);
        let region = select_main_region(body);
        let md = html_to_markdown(region);

        let mut out = String::with_capacity(md.len() + 64);
        if let Some(status) = status_prefix {
            out.push_str(status);
            out.push('\n');
        }
        out.push_str(&md);

        let compacted = out.len() != input.len() || out.as_bytes() != input;
        TransformResult {
            output: out.into_bytes(),
            compacted,
        }
    }
}

/// Separates `curl -i` HTTP response headers from the HTML body, keeping only
/// the HTTP status line so the agent still sees 200/404/500 status codes.
fn split_http_headers(text: &str) -> (Option<&str>, &str) {
    if text.starts_with("HTTP/") {
        if let Some(pos) = text.find("\r\n\r\n") {
            let status = text.lines().next();
            return (status, &text[pos + 4..]);
        }
    }
    (None, text)
}

/// Readability-lite region selector: prefers `<main>` or `<article>` when it
/// contains meaningful content, dropping outer navbars/sidebars before scanning.
fn select_main_region(html: &str) -> &str {
    for tag in ["main", "article", "body"] {
        if let Some(slice) = extract_tag_inner(html, tag) {
            if slice.trim().len() >= 40 {
                return slice;
            }
        }
    }
    html
}

/// Finds the inner slice between `<tag...>` and its last `</tag>`.
/// Checks tag boundaries (`>` or whitespace) so `<main` won't match `<main-header>`.
fn extract_tag_inner<'a>(
    html: &'a str,
    tag: &str,
) -> Option<&'a str> {
    let lower = html.to_ascii_lowercase();
    let open_pat = format!("<{}", tag);
    let close_pat = format!("</{}>", tag);

    let mut search_from = 0;
    let start_idx = loop {
        let rel = lower[search_from..].find(&open_pat)?;
        let candidate = search_from + rel;
        let next_byte = lower.as_bytes().get(candidate + open_pat.len()).copied();
        if matches!(next_byte, Some(b'>' | b' ' | b'\t' | b'\n' | b'\r' | b'/')) {
            break candidate;
        }
        search_from = candidate + open_pat.len();
    };

    let after_open = html[start_idx..].find('>')? + start_idx + 1;
    let end_idx = lower[after_open..].rfind(&close_pat)? + after_open;
    Some(&html[after_open..end_idx])
}

/// Converts an HTML fragment into clean Markdown while skipping noise subtrees.
fn html_to_markdown(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 2);
    let bytes = html.as_bytes();
    let mut i = 0;

    // Tracks nested or active noise subtrees like `<script>` or `<svg>`.
    let mut skip_until_tag: Option<&'static str> = None;
    let mut skip_depth: usize = 0;
    let mut in_pre = false;
    let mut in_code = false;
    let mut link_href: Option<String> = None;
    let mut link_text = String::new();

    while i < bytes.len() {
        // When skipping a noise subtree, jump straight to the next ASCII `<` via SIMD `memchr`.
        // Why: incrementing `i += 1` byte-by-byte can land inside a multi-byte UTF-8 character
        // (e.g. `\u{a0}` non-breaking space) and panic when slicing `&html[i..]`.
        if let Some(end_tag) = skip_until_tag {
            let Some(lt_rel) = memchr(b'<', &bytes[i..]) else {
                break;
            };
            i += lt_rel;
            let Some(gt_rel) = memchr(b'>', &bytes[i..]) else {
                break;
            };
            let tag_lower = html[i + 1..i + gt_rel].trim().to_ascii_lowercase();
            i += gt_rel + 1;

            let is_closing = tag_lower.starts_with('/');
            let name = tag_lower
                .trim_start_matches('/')
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("");
            if name == end_tag {
                if is_closing {
                    skip_depth = skip_depth.saturating_sub(1);
                    if skip_depth == 0 {
                        skip_until_tag = None;
                    }
                } else if !tag_lower.trim_end().ends_with('/') {
                    skip_depth += 1;
                }
            }
            continue;
        }

        // Skip HTML comments `<!-- ... -->`
        if html[i..].starts_with("<!--") {
            if let Some(end) = html[i + 4..].find("-->") {
                i += 4 + end + 3;
                continue;
            } else {
                break;
            }
        }

        if bytes[i] == b'<' {
            let Some(gt_rel) = memchr(b'>', &bytes[i..]) else {
                break;
            };
            let tag_raw = &html[i + 1..i + gt_rel];
            let tag_lower = tag_raw.trim().to_ascii_lowercase();
            i += gt_rel + 1;

            let is_closing = tag_lower.starts_with('/');
            let is_self_closing = tag_lower.trim_end().ends_with('/');
            let tag_name = tag_lower
                .trim_start_matches('/')
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("");

            if !is_closing {
                match tag_name {
                    "script" | "style" | "noscript" | "svg" | "nav" | "footer" | "aside"
                    | "iframe"
                        if !is_self_closing =>
                    {
                        skip_until_tag = Some(match tag_name {
                            "script" => "script",
                            "style" => "style",
                            "noscript" => "noscript",
                            "svg" => "svg",
                            "nav" => "nav",
                            "footer" => "footer",
                            "aside" => "aside",
                            _ => "iframe",
                        });
                        skip_depth = 1;
                    }
                    "pre" => {
                        in_pre = true;
                        ensure_newline(&mut out);
                        out.push_str("```\n");
                    }
                    "code" if !in_pre => {
                        in_code = true;
                        out.push('`');
                    }
                    "h1" => {
                        ensure_newline(&mut out);
                        out.push_str("# ");
                    }
                    "h2" => {
                        ensure_newline(&mut out);
                        out.push_str("## ");
                    }
                    "h3" => {
                        ensure_newline(&mut out);
                        out.push_str("### ");
                    }
                    "h4" | "h5" | "h6" => {
                        ensure_newline(&mut out);
                        out.push_str("#### ");
                    }
                    "li" => {
                        ensure_newline(&mut out);
                        out.push_str("- ");
                    }
                    "p" | "br" | "div" | "tr" | "section" => {
                        ensure_newline(&mut out);
                    }
                    "a" => {
                        if let Some(href) = extract_href(tag_raw) {
                            if !href.starts_with("javascript:") && href != "#" {
                                link_href = Some(href);
                                link_text.clear();
                            }
                        }
                    }
                    _ => {}
                }
            } else {
                match tag_name {
                    "pre" => {
                        in_pre = false;
                        ensure_newline(&mut out);
                        out.push_str("```\n");
                    }
                    "code" if !in_pre && in_code => {
                        in_code = false;
                        out.push('`');
                    }
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "li" | "div" | "tr" => {
                        ensure_newline(&mut out);
                    }
                    "a" => {
                        if let Some(href) = link_href.take() {
                            let label = link_text.trim();
                            if !label.is_empty() {
                                out.push_str(&format!("[{}]({})", label, href));
                            }
                            link_text.clear();
                        }
                    }
                    _ => {}
                }
            }
            continue;
        }

        // Consume text until the next `<` using SIMD `memchr`
        let next_lt = memchr(b'<', &bytes[i..])
            .map(|p| i + p)
            .unwrap_or(bytes.len());
        let decoded = decode_entities(&html[i..next_lt]);

        if link_href.is_some() {
            link_text.push_str(&decoded);
        } else if in_pre || in_code {
            out.push_str(&decoded);
        } else {
            push_collapsed_text(&mut out, &decoded);
        }
        i = next_lt;
    }

    collapse_blank_lines(&out)
}

fn extract_href(tag_raw: &str) -> Option<String> {
    let lower = tag_raw.to_ascii_lowercase();
    let idx = lower.find("href=")?;
    let rest = tag_raw[idx + 5..].trim_start();
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        let inner = &rest[1..];
        let end = inner.find(quote)?;
        Some(inner[..end].to_string())
    } else {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

fn push_collapsed_text(
    out: &mut String,
    text: &str,
) {
    let mut prev_space = out.ends_with(' ') || out.ends_with('\n') || out.is_empty();
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
}

fn ensure_newline(out: &mut String) {
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
}

fn collapse_blank_lines(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut blank_run = 0usize;
    for line in input.lines() {
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            blank_run += 1;
            if blank_run <= 1 && !out.is_empty() {
                out.push('\n');
            }
        } else {
            blank_run = 0;
            out.push_str(trimmed);
            out.push('\n');
        }
    }
    if out.is_empty() {
        String::new()
    } else {
        out.trim_end().to_string() + "\n"
    }
}
