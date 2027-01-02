//! Single-pass HTML-to-Markdown compactor for `curl`, `wget`, and `tkr pipe --html`.
//!
//! First isolates `<main>`, `<article>`, or `<body>` when present, then walks the HTML
//! using `memchr` to jump between `<` and `>` boundaries safely on UTF-8 text. Drops
//! `<script>`, `<style>`, `<nav>`, `<footer>`, `<aside>`, `<svg>`, and `<iframe>` subtrees
//! while turning headings, lists, links, and `<pre><code>` blocks into Markdown.

use memchr::memchr;

use crate::transformer::{
    TransformContext, TransformResult, Transformer, collapse_blank_lines_preserving_fences,
    is_closing_fence, opening_fence,
};

mod entities;
use entities::{decode_entities, extract_attr, extract_code_language, extract_spa_metadata};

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
        let mut md = html_to_markdown(region);
        if md.trim().len() < 40 {
            let meta = extract_spa_metadata(body);
            if !meta.is_empty() {
                md = meta;
            }
        }
        if let std::borrow::Cow::Owned(elided) =
            super::base64::elide_markdown_outside_code_fences(&md)
        {
            md = elided;
        }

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

/// Separates one or more `curl -i` / `curl -iL` HTTP response header blocks from the HTML body,
/// returning the **final** HTTP status line so the agent sees the terminal 200/404/500 status.
fn split_http_headers(mut text: &str) -> (Option<&str>, &str) {
    let mut final_status: Option<&str> = None;
    while text.starts_with("HTTP/") {
        let crlf = text.find("\r\n\r\n");
        let lf = text.find("\n\n");
        let (end_pos, skip) = match (crlf, lf) {
            (Some(c), Some(l)) if c <= l => (c, 4),
            (_, Some(l)) => (l, 2),
            (Some(c), None) => (c, 4),
            (None, None) => break,
        };
        final_status = text.lines().next();
        text = &text[end_pos + skip..];
    }
    (final_status, text)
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
    let end_idx = find_balanced_close_tag(lower, after_open, tag)?;
    Some(&html[after_open..end_idx])
}

/// Finds the matching closing tag for `tag` starting after its open tag,
/// tracking nested opens and skipping `<script>`/`<style>`/`<template>` bodies.
fn find_balanced_close_tag(lower: &str, start: usize, tag: &str) -> Option<usize> {
    let open_pat = format!("<{tag}");
    let close_pat = format!("</{tag}");
    let bytes = lower.as_bytes();
    let mut depth = 1usize;
    let mut pos = start;
    while pos < bytes.len() {
        let rel_lt = lower[pos..].find('<')?;
        let lt = pos + rel_lt;
        let rest = &lower[lt..];
        if rest.starts_with("<script")
            && matches!(bytes.get(lt + 7), Some(b'>' | b' ' | b'\t' | b'\n' | b'\r'))
        {
            pos = rest.find("</script>").map_or(bytes.len(), |r| lt + r + 9);
            continue;
        }
        if rest.starts_with("<style")
            && matches!(bytes.get(lt + 6), Some(b'>' | b' ' | b'\t' | b'\n' | b'\r'))
        {
            pos = rest.find("</style>").map_or(bytes.len(), |r| lt + r + 8);
            continue;
        }
        if rest.starts_with(&close_pat)
            && matches!(
                bytes.get(lt + close_pat.len()),
                Some(b'>' | b' ' | b'\t' | b'\n' | b'\r')
            )
        {
            depth -= 1;
            if depth == 0 {
                return Some(lt);
            }
            pos = lt + close_pat.len();
            continue;
        }
        if rest.starts_with(&open_pat)
            && matches!(
                bytes.get(lt + open_pat.len()),
                Some(b'>' | b'/' | b' ' | b'\t' | b'\n' | b'\r')
            )
            && let Some(gt_rel) = rest.find('>')
        {
            if !rest[..gt_rel].trim_end().ends_with('/') {
                depth += 1;
            }
            pos = lt + gt_rel + 1;
            continue;
        }
        pos = lt + 1;
    }
    None
}

/// Mutable state tracked while scanning HTML tags into Markdown.
struct HtmlScanState {
    out: String,
    skip_until_tag: Option<&'static str>,
    skip_depth: usize,
    in_pre: bool,
    pre_fence_start: Option<usize>,
    in_code: bool,
    link_href: Option<String>,
    link_text: String,
    in_cell: bool,
    cell_buf: String,
    cell_is_header: bool,
    row_has_header: bool,
    table_row: Vec<String>,
}

impl HtmlScanState {
    fn new(capacity: usize) -> Self {
        Self {
            out: String::with_capacity(capacity),
            skip_until_tag: None,
            skip_depth: 0,
            in_pre: false,
            pre_fence_start: None,
            in_code: false,
            link_href: None,
            link_text: String::new(),
            in_cell: false,
            cell_buf: String::new(),
            cell_is_header: false,
            row_has_header: false,
            table_row: Vec::new(),
        }
    }

    fn handle_open_tag(&mut self, tag_name: &str, tag_raw: &str, is_self_closing: bool) {
        match tag_name {
            "script" | "style" | "noscript" | "svg" | "nav" | "footer" | "aside" | "iframe"
            | "form" | "button" | "select" | "dialog" | "template" | "canvas" | "video"
            | "audio"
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
                    "form" => "form",
                    "button" => "button",
                    "select" => "select",
                    "dialog" => "dialog",
                    "template" => "template",
                    "canvas" => "canvas",
                    "video" => "video",
                    "audio" => "audio",
                    _ => "iframe",
                });
                self.skip_depth = 1;
            }
            "pre" if !is_self_closing => {
                self.in_pre = true;
                ensure_newline(&mut self.out);
                self.pre_fence_start = Some(self.out.len());
                self.out.push_str("```\n");
            }
            "code" if !self.in_pre => {
                self.in_code = true;
                if self.link_href.is_some() {
                    self.link_text.push('`');
                } else if self.in_cell {
                    self.cell_buf.push('`');
                } else {
                    self.out.push('`');
                }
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
            "tr" => {
                if self.in_cell {
                    self.handle_close_tag("td");
                }
                if !self.table_row.is_empty() {
                    self.handle_close_tag("tr");
                }
                self.table_row.clear();
                self.row_has_header = false;
                self.in_cell = false;
            }
            "th" | "td" => {
                if self.in_cell {
                    self.handle_close_tag("td");
                }
                self.in_cell = true;
                self.cell_is_header = tag_name == "th";
                self.cell_buf.clear();
            }
            "dt" => {
                ensure_newline(&mut self.out);
            }
            "dd" => {
                if !self.out.is_empty()
                    && !self.out.ends_with('\n')
                    && !self.out.ends_with(": ")
                    && !self.out.ends_with(' ')
                {
                    self.out.push_str(": ");
                }
            }
            "p" | "br" | "div" | "section" => {
                if self.in_cell {
                    if !self.cell_buf.ends_with(' ') && !self.cell_buf.is_empty() {
                        self.cell_buf.push(' ');
                    }
                } else {
                    ensure_newline(&mut self.out);
                }
            }
            "a" => {
                if let Some(href) = extract_attr(tag_raw, "href")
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
            "pre" if self.in_pre => {
                self.in_pre = false;
                let fence_start = self.pre_fence_start.take();
                let fence_len = fence_start
                    .map(|start| {
                        let content_start = self.out[start..]
                            .find('\n')
                            .map(|rel| start + rel + 1)
                            .unwrap_or(self.out.len());
                        let mut max_run = 0usize;
                        let mut run = 0usize;
                        for ch in self.out[content_start..].chars() {
                            if ch == '`' {
                                run += 1;
                                max_run = max_run.max(run);
                            } else {
                                run = 0;
                            }
                        }
                        (max_run + 1).max(3)
                    })
                    .unwrap_or(3);
                if let Some(start) = fence_start
                    && fence_len > 3
                {
                    self.out.insert_str(start, &"`".repeat(fence_len - 3));
                }
                ensure_newline(&mut self.out);
                for _ in 0..fence_len {
                    self.out.push('`');
                }
                self.out.push('\n');
            }
            "code" if !self.in_pre && self.in_code => {
                self.in_code = false;
                if self.link_href.is_some() {
                    self.link_text.push('`');
                } else if self.in_cell {
                    self.cell_buf.push('`');
                } else {
                    self.out.push('`');
                }
            }
            "th" | "td" if self.in_cell => {
                self.in_cell = false;
                if self.cell_is_header {
                    self.row_has_header = true;
                }
                let cell = self.cell_buf.trim().replace('|', "\\|");
                self.table_row.push(cell);
                self.cell_buf.clear();
            }
            "tr" => {
                if self.in_cell {
                    self.in_cell = false;
                    let cell = self.cell_buf.trim().replace('|', "\\|");
                    self.table_row.push(cell);
                    self.cell_buf.clear();
                }
                if !self.table_row.is_empty() {
                    ensure_newline(&mut self.out);
                    self.out.push_str("| ");
                    self.out.push_str(&self.table_row.join(" | "));
                    self.out.push_str(" |\n");
                    if self.row_has_header {
                        self.out.push('|');
                        for _ in &self.table_row {
                            self.out.push_str(" --- |");
                        }
                        self.out.push('\n');
                    }
                    self.table_row.clear();
                    self.row_has_header = false;
                }
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "li" | "div" | "dt" | "dd"
                if !self.in_cell =>
            {
                ensure_newline(&mut self.out);
            }
            "a" => {
                if let Some(href) = self.link_href.take() {
                    let label = self.link_text.trim();
                    let is_anchor_glyph =
                        href.starts_with('#') && matches!(label, "§" | "#" | "¶" | "🔗");
                    let is_wiki_noise = (label == "edit" && href.contains("action=edit"))
                        || href.starts_with("#cite_note")
                        || href.starts_with("#cite_ref");
                    if !label.is_empty() && !is_anchor_glyph && !is_wiki_noise {
                        // In-page `#fragment` links add URL bloat without external navigation value;
                        // keep the visible label text directly.
                        let rendered = if href.starts_with('#') {
                            label.to_string()
                        } else {
                            format!("[{}]({})", label, href)
                        };
                        if self.in_cell {
                            self.cell_buf.push_str(&rendered);
                        } else {
                            self.out.push_str(&rendered);
                        }
                    }
                    self.link_text.clear();
                }
            }
            _ => {}
        }
    }
}

/// Strips a single outer `<code ...>...</code>` wrapper inside `<pre>` without
/// interpreting inner HTML tags or code content, returning any detected fence language.
fn strip_pre_code_wrapper(raw: &str) -> (Option<String>, &str) {
    let trimmed = raw.trim_start();
    if trimmed
        .get(..5)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("<code"))
    {
        let next_b = trimmed.as_bytes().get(5).copied().unwrap_or(0);
        if (next_b == b'>' || next_b.is_ascii_whitespace())
            && let Some(gt) = memchr(b'>', trimmed.as_bytes())
        {
            let lang = extract_code_language(&trimmed[1..gt]);
            let after_open = &trimmed[gt + 1..];
            let end_trimmed = after_open.trim_end();
            if let Some(end_start) = end_trimmed.len().checked_sub(7)
                && end_trimmed
                    .get(end_start..)
                    .is_some_and(|suffix| suffix.eq_ignore_ascii_case("</code>"))
            {
                return (lang, &end_trimmed[..end_start]);
            }
            return (lang, after_open);
        }
    }
    (None, raw)
}

/// Strips inner syntax-highlighting tags (`<span>`, `<a>`, `<b>`, `<i>`, `<em>`, `<strong>`, etc.)
/// inside `<pre><code>...</code></pre>` while preserving code generics like `Vec<String>` verbatim.
fn strip_pre_highlight_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let Some(lt_rel) = memchr(b'<', &bytes[i..]) else {
            out.push_str(&raw[i..]);
            break;
        };
        out.push_str(&raw[i..i + lt_rel]);
        i += lt_rel;
        let Some(gt_rel) = memchr(b'>', &bytes[i..]) else {
            out.push_str(&raw[i..]);
            break;
        };
        let tag_body = raw[i + 1..i + gt_rel].trim();
        let name_raw = tag_body
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("");
        if is_highlight_tag(name_raw) {
            i += gt_rel + 1;
            continue;
        }
        out.push_str(&raw[i..i + gt_rel + 1]);
        i += gt_rel + 1;
    }
    out
}

fn is_highlight_tag(name: &str) -> bool {
    name.eq_ignore_ascii_case("span")
        || name.eq_ignore_ascii_case("a")
        || name.eq_ignore_ascii_case("b")
        || name.eq_ignore_ascii_case("i")
        || name.eq_ignore_ascii_case("em")
        || name.eq_ignore_ascii_case("strong")
        || name.eq_ignore_ascii_case("u")
        || name.eq_ignore_ascii_case("mark")
        || name.eq_ignore_ascii_case("font")
        || name.eq_ignore_ascii_case("small")
        || name.eq_ignore_ascii_case("code")
        || name.eq_ignore_ascii_case("wbr")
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
            if html[i..].starts_with("<!--") {
                if let Some(end) = html[i + 4..].find("-->") {
                    i += 4 + end + 3;
                    continue;
                } else {
                    break;
                }
            }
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

        if state.in_pre {
            // Inside `<pre>`, treat text literally except outer `<code ...></code>` and `</pre>`
            // so generics like `Vec<String>` or literal `<script>` examples are never corrupted.
            if let Some(end_pos) = find_closing_tag_ci(&html[i..], "pre") {
                let with_close = &html[i..i + end_pos];
                let raw_pre = with_close
                    .rfind('<')
                    .map(|p| &with_close[..p])
                    .unwrap_or(with_close);
                let (lang, inner) = strip_pre_code_wrapper(raw_pre);
                if let Some(lang) = lang
                    && state.out.ends_with("```\n")
                {
                    state.out.pop();
                    state.out.push_str(&lang);
                    state.out.push('\n');
                }
                let cleaned_pre = strip_pre_highlight_tags(inner);
                let decoded = decode_entities(&cleaned_pre);
                state.out.push_str(&decoded);
                i += end_pos;
                state.handle_close_tag("pre");
                continue;
            }
            let decoded = decode_entities(&html[i..]);
            state.out.push_str(&decoded);
            break;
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
        } else if state.in_cell {
            push_collapsed_text(&mut state.cell_buf, &decoded);
        } else if state.in_code {
            state.out.push_str(&decoded);
        } else {
            push_collapsed_text(&mut state.out, &decoded);
        }
        i = next_lt;
    }

    // Flush any unclosed `<a>`, `<td>`, or `<tr>` at EOF so trailing content is never dropped.
    if state.link_href.is_some() {
        state.handle_close_tag("a");
    }
    if state.in_cell {
        state.handle_close_tag("td");
    }
    if !state.table_row.is_empty() {
        state.handle_close_tag("tr");
    }

    strip_doc_ui_chrome(&collapse_blank_lines_preserving_fences(&state.out))
}

/// Strips repetitive rustdoc / documentation UI-chrome lines (`Copy item path`,
/// `Expand description`, `Show declaration`, and relative `[Source](...html...)` links)
/// while never altering fenced code blocks.
fn strip_doc_ui_chrome(md: &str) -> String {
    let mut out = String::with_capacity(md.len());
    let mut fence: Option<(char, usize)> = None;
    for line in md.lines() {
        let trimmed = line.trim();
        let leading = line.trim_start();
        if let Some((fence_ch, fence_len)) = fence {
            out.push_str(line);
            out.push('\n');
            if is_closing_fence(leading, fence_ch, fence_len) {
                fence = None;
            }
            continue;
        }
        if let Some(opened) = opening_fence(leading) {
            fence = Some(opened);
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if fence.is_none() {
            if matches!(
                trimmed,
                "Copy item path"
                    | "Expand description"
                    | "Collapse description"
                    | "Show declaration"
            ) {
                continue;
            }
            if trimmed.starts_with("[Source](")
                && trimmed.ends_with(')')
                && trimmed.contains(".html")
            {
                continue;
            }
            if let Some(clean) = line.strip_suffix(" Copy item path") {
                out.push_str(clean);
                out.push('\n');
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Finds the closing `</tag>` position inside raw-text elements (`<script>`, `<style>`, `<pre>`)
/// in a single zero-allocation `memchr` scan.
fn find_closing_tag_ci(haystack: &str, tag: &str) -> Option<usize> {
    let bytes = haystack.as_bytes();
    let tag_b = tag.as_bytes();
    let mut from = 0usize;
    while let Some(rel) = memchr(b'<', &bytes[from..]) {
        let pos = from + rel;
        let name_start = pos + 2;
        let name_end = name_start + tag_b.len();
        if bytes.get(pos + 1) == Some(&b'/')
            && name_end <= bytes.len()
            && bytes[name_start..name_end].eq_ignore_ascii_case(tag_b)
            && let Some(gt_rel) = memchr(b'>', &bytes[name_end..])
        {
            let between = &bytes[name_end..name_end + gt_rel];
            if between.iter().all(u8::is_ascii_whitespace) {
                return Some(name_end + gt_rel + 1);
            }
        }
        from = pos + 1;
    }
    None
}

/// Appends `text` to `out` while collapsing consecutive whitespace into single spaces.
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

/// Appends `\n` when `out` is populated and ends with another character.
fn ensure_newline(out: &mut String) {
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
}
