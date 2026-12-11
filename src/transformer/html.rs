use std::borrow::Cow;

use memchr::memchr;

use crate::transformer::{TransformContext, TransformResult, Transformer};

/// HTML-to-Markdown compactor for HTTP web pages and search results.
///
/// Uses a single-pass byte/tag scanner instead of a full DOM parser so it runs
/// quickly with minimal memory overhead.
pub struct HtmlTransformer;

impl Transformer for HtmlTransformer {
    fn transform(&self, input: &[u8], _ctx: &TransformContext<'_>) -> TransformResult {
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
    if text.starts_with("HTTP/")
        && let Some(pos) = text.find("\r\n\r\n")
    {
        let status = text.lines().next();
        return (status, &text[pos + 4..]);
    }
    (None, text)
}

/// Readability-lite region selector: prefers `<main>` or `<article>` when it
/// contains meaningful content, dropping outer navbars/sidebars before scanning.
fn select_main_region(html: &str) -> &str {
    // Compute lowercase once instead of per-tag to avoid multi-MB allocations on large pages.
    let lower = html.to_ascii_lowercase();
    for tag in ["main", "article", "body"] {
        if let Some(slice) = extract_tag_inner(html, &lower, tag)
            && slice.trim().len() >= 40
        {
            return slice;
        }
    }
    html
}

/// Finds the inner slice between `<tag...>` and its last `</tag>`.
/// Checks tag boundaries (`>` or whitespace) so `<main` won't match `<main-header>`.
fn extract_tag_inner<'a>(html: &'a str, lower: &str, tag: &str) -> Option<&'a str> {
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

struct HtmlScanState {
    out: String,
    skip_until_tag: Option<&'static str>,
    skip_depth: usize,
    in_pre: bool,
    in_code: bool,
    link_href: Option<String>,
    link_text: String,
}

impl HtmlScanState {
    fn new(capacity: usize) -> Self {
        Self {
            out: String::with_capacity(capacity),
            skip_until_tag: None,
            skip_depth: 0,
            in_pre: false,
            in_code: false,
            link_href: None,
            link_text: String::new(),
        }
    }

    fn handle_open_tag(&mut self, tag_name: &str, tag_raw: &str, is_self_closing: bool) {
        match tag_name {
            "script" | "style" | "noscript" | "svg" | "nav" | "footer" | "aside" | "iframe"
                if !is_self_closing =>
            {
                self.skip_until_tag = Some(match tag_name {
                    "script" => "script",
                    "style" => "style",
                    "noscript" => "noscript",
                    "svg" => "svg",
                    "nav" => "nav",
                    "footer" => "footer",
                    "aside" => "aside",
                    _ => "iframe",
                });
                self.skip_depth = 1;
            }
            "pre" => {
                self.in_pre = true;
                ensure_newline(&mut self.out);
                self.out.push_str("```\n");
            }
            "code" if !self.in_pre => {
                self.in_code = true;
                self.out.push('`');
            }
            "h1" => {
                ensure_newline(&mut self.out);
                self.out.push_str("# ");
            }
            "h2" => {
                ensure_newline(&mut self.out);
                self.out.push_str("## ");
            }
            "h3" => {
                ensure_newline(&mut self.out);
                self.out.push_str("### ");
            }
            "h4" | "h5" | "h6" => {
                ensure_newline(&mut self.out);
                self.out.push_str("#### ");
            }
            "li" => {
                ensure_newline(&mut self.out);
                self.out.push_str("- ");
            }
            "p" | "br" | "div" | "tr" | "section" => {
                ensure_newline(&mut self.out);
            }
            "a" => {
                if let Some(href) = extract_href(tag_raw)
                    && !href.starts_with("javascript:")
                    && href != "#"
                {
                    self.link_href = Some(href);
                    self.link_text.clear();
                }
            }
            _ => {}
        }
    }

    fn handle_close_tag(&mut self, tag_name: &str) {
        match tag_name {
            "pre" => {
                self.in_pre = false;
                ensure_newline(&mut self.out);
                self.out.push_str("```\n");
            }
            "code" if !self.in_pre && self.in_code => {
                self.in_code = false;
                self.out.push('`');
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "li" | "div" | "tr" => {
                ensure_newline(&mut self.out);
            }
            "a" => {
                if let Some(href) = self.link_href.take() {
                    let label = self.link_text.trim();
                    if !label.is_empty() {
                        self.out.push_str(&format!("[{}]({})", label, href));
                    }
                    self.link_text.clear();
                }
            }
            _ => {}
        }
    }
}

/// Converts an HTML fragment into clean Markdown while skipping noise subtrees.
fn html_to_markdown(html: &str) -> String {
    let mut state = HtmlScanState::new(html.len() / 2);
    let bytes = html.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        // When skipping a noise subtree, jump straight to the next ASCII `<` via SIMD `memchr`.
        // Why: incrementing `i += 1` byte-by-byte can land inside a multi-byte UTF-8 character
        // (e.g. `\u{a0}` non-breaking space) and panic when slicing `&html[i..]`.
        if let Some(end_tag) = state.skip_until_tag {
            // Raw-text elements (`<script>`, `<style>`) often contain `<` comparisons like `a < b`.
            // Searching directly for `</script>` or `</style>` avoids getting trapped by `<` inside JS/CSS.
            if end_tag == "script" || end_tag == "style" {
                if let Some(end_pos) = find_closing_tag_ci(&html[i..], end_tag) {
                    i += end_pos;
                    state.skip_until_tag = None;
                    state.skip_depth = 0;
                    continue;
                } else {
                    break;
                }
            }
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
                    state.skip_depth = state.skip_depth.saturating_sub(1);
                    if state.skip_depth == 0 {
                        state.skip_until_tag = None;
                    }
                } else if !tag_lower.trim_end().ends_with('/') {
                    state.skip_depth += 1;
                }
            }
            continue;
        }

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
                state.handle_open_tag(tag_name, tag_raw, is_self_closing);
            } else {
                state.handle_close_tag(tag_name);
            }
            continue;
        }

        // Consume text until the next `<` using SIMD `memchr`
        let next_lt = memchr(b'<', &bytes[i..])
            .map(|p| i + p)
            .unwrap_or(bytes.len());
        let decoded = decode_entities(&html[i..next_lt]);

        if state.link_href.is_some() {
            state.link_text.push_str(&decoded);
        } else if state.in_pre || state.in_code {
            state.out.push_str(&decoded);
        } else {
            push_collapsed_text(&mut state.out, &decoded);
        }
        i = next_lt;
    }

    collapse_blank_lines(&state.out)
}

fn find_closing_tag_ci(haystack: &str, tag: &str) -> Option<usize> {
    let lower = haystack.to_ascii_lowercase();
    let pat = format!("</{}", tag);
    let mut from = 0;
    while let Some(rel) = lower[from..].find(&pat) {
        let pos = from + rel;
        let after = pos + pat.len();
        if let Some(gt_rel) = lower[after..].find('>') {
            let between = lower[after..after + gt_rel].trim();
            if between.is_empty() {
                return Some(after + gt_rel + 1);
            }
        }
        from = after;
    }
    None
}

fn extract_href(tag_raw: &str) -> Option<String> {
    let lower = tag_raw.to_ascii_lowercase();
    let mut from = 0;
    let idx = loop {
        let rel = lower[from..].find("href=")?;
        let candidate = from + rel;
        let prev_ok = candidate == 0 || lower.as_bytes()[candidate - 1].is_ascii_whitespace();
        if prev_ok {
            break candidate;
        }
        from = candidate + 5;
    };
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

/// Decodes common HTML entities without allocating when no `&` is present.
fn decode_entities(s: &str) -> Cow<'_, str> {
    if !s.contains('&') {
        return Cow::Borrowed(s);
    }
    Cow::Owned(
        s.replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&nbsp;", " "),
    )
}

fn push_collapsed_text(out: &mut String, text: &str) {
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
