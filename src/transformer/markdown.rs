//! Compacts GitHub PR, issue, and comment Markdown while keeping code blocks intact.
//!
//! Tracks fenced code blocks (` ``` ` and `~~~`), multi-line HTML comments (`<!-- ... -->`),
//! and `<svg>` blocks across lines. Outside those blocks, it removes inline bot icons,
//! base64 images, and badge tables, and unfolds `<details><summary>` sections into `###` headings.

use std::borrow::Cow;

use crate::transformer::{
    TransformContext, TransformResult, Transformer, collapse_blank_lines_preserving_fences,
    is_closing_fence, opening_fence,
};

/// Compacts GitHub PR, issue, and comment Markdown without ever altering code blocks.
pub struct MarkdownTransformer;

impl Transformer for MarkdownTransformer {
    fn transform(&self, input: &[u8], ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };
        let is_gh_pr_or_issue = ctx.tool == "gh"
            && matches!(
                crate::router::gh_positional_subcommands(ctx.args),
                ("pr", "view") | ("issue", "view")
            );
        let is_gh_view = is_gh_pr_or_issue
            || (ctx.tool == "gh"
                && matches!(
                    crate::router::gh_positional_subcommands(ctx.args),
                    ("release", "view") | ("repo", "view")
                ))
            || (ctx.tool == "glab"
                && matches!(
                    crate::router::glab_positional_subcommands(ctx.args),
                    ("mr", "view") | ("issue", "view") | ("release", "view") | ("repo", "view")
                ));
        let preprocessed = if is_gh_pr_or_issue {
            compact_gh_pr_issue_header(text)
        } else if is_gh_view {
            compact_gh_view_header(text)
        } else {
            text.to_string()
        };
        let out = compact(&preprocessed);
        let compacted = out.len() != input.len() || out.as_bytes() != input;
        TransformResult {
            output: out.into_bytes(),
            compacted,
        }
    }
}

/// Compacts `gh pr/issue view` and `glab mr/issue view` tab-separated header blocks
/// (before `--`) into a dense 2-line summary while preserving all decision-critical fields.
fn compact_gh_pr_issue_header(input: &str) -> String {
    let mut title = "";
    let mut state = "";
    let mut author = "";
    let mut number = "";
    let mut url = "";
    let mut additions = "";
    let mut deletions = "";
    let mut labels = "";
    let mut assignees = "";
    let mut milestone = "";
    let mut reviewers_raw = "";
    let mut split_at: Option<usize> = None;
    let mut offset = 0usize;
    let mut saw_kv = false;

    for line in input.split_inclusive('\n') {
        let no_eol = line.trim_end_matches(['\r', '\n']);
        if no_eol == "--" {
            split_at = Some(offset + line.len());
            break;
        }
        if let Some((key, val)) = no_eol.split_once(":\t") {
            saw_kv = true;
            let k = key.trim();
            let v = val.trim();
            match k {
                "title" => title = v,
                "state" => state = v,
                "author" => author = v.split_whitespace().next().unwrap_or(v),
                "number" | "iid" => number = v,
                "url" => url = v,
                "additions" => additions = v,
                "deletions" => deletions = v,
                "labels" => labels = v,
                "assignees" => assignees = v,
                "milestone" => milestone = v,
                "reviewers" => reviewers_raw = v,
                "created" | "published" if !v.is_char_boundary(v.len().min(10)) => {
                    return compact_gh_view_header(input);
                }
                _ => {}
            }
        } else if no_eol.ends_with(':') {
            saw_kv = true;
        } else if !no_eol.is_empty() && !saw_kv {
            return compact_gh_view_header(input);
        }
        offset += line.len();
    }

    if !saw_kv || title.is_empty() {
        return compact_gh_view_header(input);
    }

    let mut out = String::with_capacity(input.len());
    if !state.is_empty() {
        out.push('[');
        out.push_str(state);
        out.push_str("] ");
    }
    if !number.is_empty() {
        out.push('#');
        out.push_str(number);
        out.push(' ');
    }
    out.push_str(title);
    out.push('\n');

    let mut meta: Vec<String> = Vec::new();
    if !author.is_empty() {
        meta.push(author.to_string());
    }
    if !additions.is_empty() || !deletions.is_empty() {
        let a = if additions.is_empty() { "0" } else { additions };
        let d = if deletions.is_empty() { "0" } else { deletions };
        meta.push(format!("+{a}/-{d}"));
    }
    if !reviewers_raw.is_empty() {
        let mut approved = 0usize;
        let mut changes_req: Vec<String> = Vec::new();
        for entry in reviewers_raw.split(',') {
            let e = entry.trim();
            if e.is_empty() {
                continue;
            }
            if e.contains("(Approved)") {
                approved += 1;
            } else if e.contains("(Changes requested)") {
                changes_req.push(e.split_whitespace().next().unwrap_or(e).to_string());
            }
        }
        let mut r_parts: Vec<String> = Vec::new();
        if approved > 0 {
            r_parts.push(format!("{approved} approved"));
        }
        if !changes_req.is_empty() {
            r_parts.push(format!("changes requested: {}", changes_req.join(",")));
        }
        if !r_parts.is_empty() {
            meta.push(format!("rev: {}", r_parts.join(", ")));
        }
    }
    if !labels.is_empty() {
        meta.push(format!("labels: {labels}"));
    }
    if !assignees.is_empty() {
        meta.push(format!("assignees: {assignees}"));
    }
    if !milestone.is_empty() {
        meta.push(format!("milestone: {milestone}"));
    }
    if !url.is_empty() {
        meta.push(url.to_string());
    }
    if !meta.is_empty() {
        out.push_str(&meta.join(" | "));
        out.push('\n');
    }
    if let Some(body_start) = split_at {
        out.push_str("--\n");
        out.push_str(&input[body_start..]);
    }
    out
}

/// Cleans the tab-separated key-value header preamble emitted by `gh issue/pr/release view`
/// (before the first `--` body separator):
/// - Drops empty fields (`assignees:`, `projects:`, `milestone:`, `issue-type:`, `parent:`, etc.)
/// - Drops default-false release flags (`draft: false`, `prerelease: false`, `immutable: false`)
/// - Shortens `created:` / `published:` RFC3339 timestamps to `YYYY-MM-DD`
/// - Folds `asset:` lists when > 4 assets into a single summary line.
fn compact_gh_view_header(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_header = true;
    let mut assets: Vec<String> = Vec::new();

    let flush_assets = |out: &mut String, assets: &mut Vec<String>| {
        if assets.is_empty() {
            return;
        }
        if assets.len() <= 4 {
            for a in assets.iter() {
                out.push_str("asset:\t");
                out.push_str(a);
                out.push('\n');
            }
        } else {
            out.push_str(&format!(
                "assets:\t{} files (e.g. {}, ...; inspect .raw)\n",
                assets.len(),
                assets[0]
            ));
        }
        assets.clear();
    };

    for line in input.split_inclusive('\n') {
        let no_eol = line.trim_end_matches(['\r', '\n']);
        if in_header {
            if no_eol == "--" {
                flush_assets(&mut out, &mut assets);
                in_header = false;
                out.push_str(line);
                continue;
            }
            if let Some((key, val)) = no_eol.split_once(":\t") {
                let k = key.trim();
                let v = val.trim();
                if v.is_empty() {
                    continue;
                }
                if matches!(
                    k,
                    "draft" | "prerelease" | "immutable" | "locked" | "confidential"
                ) && v == "false"
                {
                    continue;
                }
                if k == "auto-merge" && matches!(v, "disabled" | "false") {
                    continue;
                }
                if k == "asset" {
                    assets.push(v.to_string());
                    continue;
                }
                if matches!(
                    k,
                    "created"
                        | "published"
                        | "updated"
                        | "merged"
                        | "closed"
                        | "created_at"
                        | "updated_at"
                ) && v.len() >= 10
                    && v.is_char_boundary(10)
                    && v.as_bytes()[4] == b'-'
                    && v.as_bytes()[7] == b'-'
                {
                    out.push_str(&format!("{k}:\t{}\n", &v[..10]));
                    continue;
                }
            } else if no_eol.ends_with(':') {
                // Bare empty header key like `assignees:` with no tab/value.
                continue;
            }
        }
        out.push_str(line);
    }
    flush_assets(&mut out, &mut assets);
    out
}

/// Strips bot telemetry, base64 assets, inline `<svg>`, and badge
/// scaffolding while unfolding `<details>` blocks and keeping fenced code untouched.
pub fn compact(input: &str) -> String {
    let strip_footers = std::env::var_os("TOKRIM_STRIP_BOT_FOOTERS").is_some_and(|v| v == "1");
    compact_with_options(input, strip_footers)
}

/// Same as [`compact`], with explicit control over optional bot promo footer stripping.
pub fn compact_with_options(input: &str, strip_bot_footers: bool) -> String {
    if input.trim().is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(input.len());
    let mut in_fence: Option<(char, usize)> = None;
    let mut in_comment = false;
    let mut in_svg = false;

    for line in input.split_inclusive('\n') {
        let trimmed = line.trim_start();

        // 1. Protect fenced code blocks (` ``` ` or `~~~`) per CommonMark length rules
        // so inner shorter fences cannot prematurely close outer fences.
        if let Some((fence_ch, fence_len)) = in_fence {
            out.push_str(line);
            if is_closing_fence(trimmed, fence_ch, fence_len) {
                in_fence = None;
            }
            continue;
        }
        if !in_comment
            && !in_svg
            && let Some(opened) = opening_fence(trimmed)
        {
            in_fence = Some(opened);
            out.push_str(line);
            continue;
        }

        // 2. Track multi-line HTML comments `<!-- ... -->` (often bot telemetry)
        if in_comment {
            if let Some(pos) = line.find("-->") {
                in_comment = false;
                let trailing = line[pos + 3..].trim();
                if !trailing.is_empty() {
                    out.push_str(trailing);
                    out.push('\n');
                }
            }
            continue;
        }
        if trimmed.starts_with("<!--") {
            if let Some(pos) = line.find("-->") {
                let trailing = line[pos + 3..].trim();
                if !trailing.is_empty() {
                    out.push_str(trailing);
                    out.push('\n');
                }
            } else {
                in_comment = true;
            }
            continue;
        }

        // 3. Track multi-line `<svg>...</svg>` blocks (zero-alloc ASCII case-insensitive check)
        if in_svg {
            if let Some(pos) = line.to_ascii_lowercase().find("</svg>") {
                in_svg = false;
                let trailing = line[pos + 6..].trim();
                if !trailing.is_empty() {
                    out.push_str(trailing);
                    out.push('\n');
                }
            }
            continue;
        }
        if starts_with_svg_tag(trimmed) {
            if let Some(pos) = find_ascii_icase(line, b"</svg>") {
                let trailing = line[pos + 6..].trim();
                if !trailing.is_empty() {
                    out.push_str(trailing);
                    out.push('\n');
                }
            } else {
                in_svg = true;
            }
            continue;
        }

        // 4. Strip inline comments, SVGs, `<picture>` icons, base64 data URIs, and empty-alt icons
        let cleaned = strip_inline_bloat(line);
        let cleaned_trimmed = cleaned.trim();

        if is_noise_html_line(cleaned_trimmed)
            || is_gh_comment_empty_meta(cleaned_trimmed)
            || (strip_bot_footers && is_bot_promo_footer(cleaned_trimmed))
        {
            continue;
        }

        // 5. Unfold `<details>` / `<summary>` (even inside `> ` blockquotes)
        if let Some(unfolded) = unfold_details_line(cleaned_trimmed) {
            if !unfolded.is_empty() {
                out.push_str(&unfolded);
                if !unfolded.ends_with('\n') {
                    out.push('\n');
                }
            }
            continue;
        }

        out.push_str(&cleaned);
    }

    collapse_blank_lines_preserving_fences(&strip_empty_template_sections(&out))
}

/// Drops empty GitHub/GitLab issue and PR form sections outside fenced code blocks
/// (a heading followed only by blank lines and `_No response_` / `N/A` / `None`).
fn strip_empty_template_sections(input: &str) -> String {
    if !input.contains('#') {
        return input.to_string();
    }
    let lines: Vec<&str> = input.split_inclusive('\n').collect();
    let mut out = String::with_capacity(input.len());
    let mut in_fence: Option<(char, usize)> = None;
    let mut i = 0usize;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start();

        if let Some((fence_ch, fence_len)) = in_fence {
            out.push_str(line);
            if is_closing_fence(trimmed, fence_ch, fence_len) {
                in_fence = None;
            }
            i += 1;
            continue;
        }
        if let Some(opened) = opening_fence(trimmed) {
            in_fence = Some(opened);
            out.push_str(line);
            i += 1;
            continue;
        }

        if is_md_heading(trimmed) {
            let mut j = i + 1;
            while j < lines.len() && lines[j].trim().is_empty() {
                j += 1;
            }
            if j < lines.len() && is_empty_template_placeholder(lines[j].trim()) {
                let mut k = j + 1;
                while k < lines.len() && lines[k].trim().is_empty() {
                    k += 1;
                }
                if k == lines.len() || is_md_heading(lines[k].trim_start()) {
                    i = k;
                    continue;
                }
            }
        }

        out.push_str(line);
        i += 1;
    }
    out
}

fn is_md_heading(trimmed: &str) -> bool {
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    (1..=6).contains(&hashes)
        && trimmed
            .as_bytes()
            .get(hashes)
            .is_some_and(u8::is_ascii_whitespace)
}

fn is_empty_template_placeholder(trimmed: &str) -> bool {
    let lower = trimmed.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "_no response_" | "*no response*" | "no response" | "n/a" | "none" | "none."
    )
}

/// Removes inline HTML comments, `<svg>`, `<picture>`, layout tags, embedded HTML
/// formatting wrappers (e.g. `<p>`, `<li>`, `<em>`, `<a href="...">`), and bot noise
/// images from one line outside fenced code blocks.
fn strip_inline_bloat(line: &str) -> Cow<'_, str> {
    if !line.contains('<') && !line.contains("![") {
        return Cow::Borrowed(line);
    }
    let mut s = strip_delimited(line, "<!--", "-->");
    s = strip_delimited_ci(&s, "<svg", "</svg>");
    s = strip_delimited_ci(&s, "<picture", "</picture>");
    for tag in ["<dl>", "</dl>", "<dd>", "</dd>", "<br>", "<br/>", "<br />"] {
        if s.contains(tag) {
            s = s.replace(tag, "");
        }
    }
    if s.contains('<') {
        s = normalize_embedded_html_inline(&s);
    }
    Cow::Owned(strip_markdown_noise_images(&s))
}

fn starts_with_svg_tag(trimmed: &str) -> bool {
    starts_with_ascii_icase(trimmed, b"<svg")
        && trimmed
            .as_bytes()
            .get(4)
            .is_some_and(|&b| b == b'>' || b == b'/' || b.is_ascii_whitespace())
}

/// Normalizes common embedded HTML formatting tags (`<p>`, `<ul>`, `<li>`, `<blockquote>`,
/// `<h1>`..`<h4>`, `<em>`, `<strong>`, `<code>`, `<a href="...">label</a>`) inside Markdown
/// lines without touching inline backtick spans or non-HTML angle brackets (`Option<P>`, `a < b`).
fn normalize_embedded_html_inline(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut pos = 0usize;

    while pos < bytes.len() {
        // Skip inline Markdown backtick spans (`...`) verbatim so `` `Option<P>` `` and
        // `` `<code>foo</code>` `` are never mutated.
        if bytes[pos] == b'`' {
            let mut ticks = 0usize;
            while pos + ticks < bytes.len() && bytes[pos + ticks] == b'`' {
                ticks += 1;
            }
            let delim = &input[pos..pos + ticks];
            if let Some(close_rel) = input[pos + ticks..].find(delim) {
                let end = pos + ticks + close_rel + ticks;
                out.push_str(&input[pos..end]);
                pos = end;
                continue;
            }
            out.push_str(delim);
            pos += ticks;
            continue;
        }

        if bytes[pos] != b'<' {
            let next_special = bytes[pos..]
                .iter()
                .position(|&b| b == b'<' || b == b'`')
                .map_or(bytes.len(), |r| pos + r);
            out.push_str(&input[pos..next_special]);
            pos = next_special;
            continue;
        }

        let lt = pos;
        let Some(rel_gt) = memchr::memchr(b'>', &bytes[lt + 1..]) else {
            out.push_str(&input[lt..]);
            break;
        };
        let gt = lt + 1 + rel_gt;
        let raw_inner = &input[lt + 1..gt];
        // Real HTML tags have no leading space after `<` (rejects comparisons like `i < b && b > 0`).
        if raw_inner.is_empty() || raw_inner.as_bytes()[0].is_ascii_whitespace() {
            out.push('<');
            pos = lt + 1;
            continue;
        }
        let (is_close, name_and_attrs) = match raw_inner.strip_prefix('/') {
            Some(rest) => (true, rest),
            None => (false, raw_inner),
        };
        let name_end = name_and_attrs
            .bytes()
            .position(|b| b.is_ascii_whitespace() || b == b'/')
            .unwrap_or(name_and_attrs.len());
        let tag_name = &name_and_attrs[..name_end];
        let attrs = name_and_attrs[name_end..].trim();
        // Reject single-letter uppercase generics like `Option<P>`, `Box<B>`, `Into<I>`.
        if tag_name.len() == 1 && tag_name.as_bytes()[0].is_ascii_uppercase() {
            out.push('<');
            pos = lt + 1;
            continue;
        }
        // Reject non-HTML expressions inside `<...>` (e.g. `b && b` or closing tags with attributes).
        if (is_close && !attrs.is_empty())
            || (!attrs.is_empty() && attrs != "/" && !attrs.contains('='))
        {
            out.push('<');
            pos = lt + 1;
            continue;
        }
        let tag_lower = tag_name.to_ascii_lowercase();

        // Handle `<a href="...">text</a>` cleanly so anchor URLs don't clutter prose while
        // preserving genuinely informative external links.
        if !is_close
            && tag_lower == "a"
            && let Some(close_rel) = find_ascii_icase(&input[gt + 1..], b"</a>")
        {
            let inner_raw = &input[gt + 1..gt + 1 + close_rel];
            if !contains_ascii_icase(inner_raw, b"<a") {
                let label = normalize_embedded_html_inline(inner_raw);
                let label_trim = label.trim();
                let href = extract_html_href(name_and_attrs);
                if label_trim.is_empty() {
                    if let Some(h) = href {
                        out.push_str(&h);
                    }
                } else if let Some(h) = href {
                    if is_redundant_inline_href(&h, label_trim) {
                        out.push_str(label_trim);
                    } else {
                        out.push('[');
                        out.push_str(label_trim);
                        out.push_str("](");
                        out.push_str(&h);
                        out.push(')');
                    }
                } else {
                    out.push_str(label_trim);
                }
                pos = gt + 1 + close_rel + "</a>".len();
                continue;
            }
        }

        let replacement: Option<&str> = match (is_close, tag_lower.as_str()) {
            (false, "li") => Some("- "),
            (false, "h1") => Some("# "),
            (false, "h2") => Some("## "),
            (false, "h3") => Some("### "),
            (false, "h4") => Some("#### "),
            (_, "code") => Some("`"),
            (
                _,
                "p" | "ul" | "ol" | "li" | "blockquote" | "em" | "i" | "strong" | "b" | "h1" | "h2"
                | "h3" | "h4" | "div" | "span" | "hr" | "del" | "sup" | "sub",
            ) => Some(""),
            _ => None,
        };

        if let Some(rep) = replacement {
            out.push_str(rep);
            pos = gt + 1;
        } else {
            out.push('<');
            pos = lt + 1;
        }
    }
    out
}

/// Extracts an ASCII `href="..."` or `href='...'` attribute value from an `<a ...>` tag.
fn extract_html_href(tag_content: &str) -> Option<String> {
    let lower = tag_content.to_ascii_lowercase();
    let idx = lower.find("href=")?;
    let rest = tag_content[idx + 5..].trim_start();
    let mut chars = rest.chars();
    let quote = chars.next()?;
    if quote == '"' || quote == '\'' {
        let after_q = &rest[quote.len_utf8()..];
        let end = after_q.find(quote)?;
        Some(after_q[..end].to_string())
    } else {
        let end = rest
            .bytes()
            .position(|b| b.is_ascii_whitespace() || b == b'>')
            .unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }
}

/// Returns true when an inline HTML link URL adds no decision value beyond its anchor text
/// (e.g. identical URL text, GitHub commit/compare/redirect boilerplate where the issue `#N`
/// or short SHA is already shown in the label).
fn is_redundant_inline_href(href: &str, label: &str) -> bool {
    let bare = label.trim_matches('`');
    href == label
        || href.starts_with('#')
        || href.contains("redirect.github.com/")
        || (href.contains("/commit/")
            && bare.len() >= 7
            && bare.bytes().all(|b| b.is_ascii_hexdigit()))
        || (href.contains("/compare/") && bare.contains("..."))
}

/// Case-insensitive ASCII substring search returning byte offset in `haystack`.
fn find_ascii_icase(haystack: &str, needle_lower: &[u8]) -> Option<usize> {
    haystack
        .as_bytes()
        .windows(needle_lower.len())
        .position(|w| w.eq_ignore_ascii_case(needle_lower))
}

/// Case-insensitively removes every span from `start_pat` through `end_pat` (both lowercase).
/// Unclosed opening markers are preserved verbatim instead of truncating the rest of the line.
fn strip_delimited_ci(input: &str, start_pat: &str, end_pat: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let mut res = String::with_capacity(input.len());
    let mut pos = 0;
    while let Some(rel_start) = lower[pos..].find(start_pat) {
        let start = pos + rel_start;
        res.push_str(&input[pos..start]);
        let after_start = start + start_pat.len();
        if let Some(rel_end) = lower[after_start..].find(end_pat) {
            pos = after_start + rel_end + end_pat.len();
        } else {
            res.push_str(&input[start..]);
            return res;
        }
    }
    res.push_str(&input[pos..]);
    res
}

/// Case-sensitively removes every span from `start_pat` through `end_pat`.
/// Unclosed opening markers are preserved verbatim instead of truncating the rest of the line.
fn strip_delimited(input: &str, start_pat: &str, end_pat: &str) -> String {
    let mut res = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find(start_pat) {
        res.push_str(&rest[..start]);
        let after_start = &rest[start + start_pat.len()..];
        if let Some(end) = after_start.find(end_pat) {
            rest = &after_start[end + end_pat.len()..];
        } else {
            res.push_str(&rest[start..]);
            return res;
        }
    }
    res.push_str(rest);
    res
}

/// Strips `![...](data:image/...;base64,...)` and empty-alt icon images `![](...)`
/// commonly emitted by SonarQube, CodeRabbit, and coverage bots.
fn strip_markdown_noise_images(input: &str) -> String {
    let mut res = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(idx) = rest.find("![") {
        let after_bang = &rest[idx..];
        if let Some(close_bracket) = after_bang.find("](") {
            let alt = &after_bang[2..close_bracket];
            let after_paren = &after_bang[close_bracket + 2..];
            if let Some(close_paren) = after_paren.find(')') {
                let url = &after_paren[..close_paren];
                let is_base64 = url.starts_with("data:image/") && url.contains(";base64,");
                let is_empty_alt_icon = alt.trim().is_empty();
                if is_base64 || is_empty_alt_icon {
                    res.push_str(&rest[..idx]);
                    rest = &after_paren[close_paren + 1..];
                    continue;
                }
            }
        }
        res.push_str(&rest[..idx + 2]);
        rest = &rest[idx + 2..];
    }
    res.push_str(rest);
    res
}

/// Returns true when a line only contains HTML table/layout scaffolding or shield badges.
fn is_noise_html_line(trimmed: &str) -> bool {
    if trimmed.is_empty() {
        return false;
    }
    // Strip optional blockquote prefix `> ` before checking HTML-only scaffolding tags.
    let unquoted = trimmed.trim_start_matches('>').trim();
    let lower = unquoted.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "<table>"
            | "</table>"
            | "<tr>"
            | "</tr>"
            | "<tbody>"
            | "</tbody>"
            | "<thead>"
            | "</thead>"
            | "<dl>"
            | "</dl>"
            | "<dd>"
            | "</dd>"
            | "<br>"
            | "<br/>"
    ) {
        return true;
    }
    if (lower.starts_with("<td") || lower.starts_with("<th"))
        && (lower.contains("<img ") || lower.contains("!["))
        && (lower.contains("img.shields.io") || lower.contains("badge"))
    {
        return true;
    }
    if lower.starts_with("<img ") && (lower.contains("img.shields.io") || lower.contains("badge")) {
        return true;
    }
    false
}

/// Converts `<details>`/`</details>` lines to empty lines and `<summary>...</summary>` to `### ...`.
fn unfold_details_line(trimmed: &str) -> Option<String> {
    let unquoted = trimmed.trim_start_matches('>').trim();
    let lower = unquoted.to_ascii_lowercase();
    if lower == "<details>" || lower == "</details>" || lower.starts_with("<details ") {
        return Some(String::new());
    }
    let inner_end = unquoted.len().saturating_sub("</summary>".len());
    if (lower.starts_with("<summary>") || lower.starts_with("<summary "))
        && lower.ends_with("</summary>")
        && let Some(gt) = unquoted.find('>')
        && gt < inner_end
    {
        let inner = &unquoted[gt + 1..inner_end];
        let clean = strip_inline_html_tags(inner);
        return Some(format!("### {}\n", clean.trim()));
    }
    None
}

/// Matches empty `gh pr view -c` comment metadata lines (`association: none`, `status: none`, `edited: false`)
/// and repetitive bot boilerplate lines (`changeset-bot` links, `coderabbitai` skipped-review config,
/// and Dependabot checkbox command menus).
fn is_gh_comment_empty_meta(trimmed: &str) -> bool {
    matches!(
        trimmed,
        "association:\tnone"
            | "association: none"
            | "status:\tnone"
            | "status: none"
            | "edited:\tfalse"
            | "edited: false"
    ) || trimmed.starts_with("[Click here to learn what changesets are](https://changesets.dev")
        || trimmed.starts_with("[Click here if you're a maintainer who wants to add a changeset")
        || trimmed == "> To trigger a single review, invoke the `@coderabbitai review` command."
        || trimmed.starts_with("- [ ] `@dependabot ")
        || trimmed.starts_with("- [x] `@dependabot ")
        || trimmed.starts_with("Dependabot will resolve any conflicts with this PR")
        || trimmed.starts_with("Dependabot commands and options")
}

/// Zero-alloc ASCII case-insensitive substring check.
fn contains_ascii_icase(haystack: &str, needle_lower: &[u8]) -> bool {
    haystack
        .as_bytes()
        .windows(needle_lower.len())
        .any(|w| w.eq_ignore_ascii_case(needle_lower))
}

/// Zero-alloc ASCII case-insensitive prefix check.
fn starts_with_ascii_icase(haystack: &str, prefix_lower: &[u8]) -> bool {
    haystack
        .as_bytes()
        .get(..prefix_lower.len())
        .is_some_and(|p| p.eq_ignore_ascii_case(prefix_lower))
}

/// Matches repetitive bot promotional footer lines (enabled via `TOKRIM_STRIP_BOT_FOOTERS=1`).
fn is_bot_promo_footer(trimmed: &str) -> bool {
    let lower = trimmed.to_ascii_lowercase();
    lower.contains("thanks for using [coderabbit]")
        || lower.contains("add dosu to your team")
        || lower.contains("see analysis details on sonarqube cloud")
}

/// Removes inline `<tag>` markers from text (used to clean `<summary>` titles).
fn strip_inline_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}
