//! Compacts GitHub PR, issue, and comment Markdown while keeping code blocks intact.
//!
//! Tracks fenced code blocks (` ``` ` and `~~~`), multi-line HTML comments (`<!-- ... -->`),
//! and `<svg>` blocks across lines. Outside those blocks, it removes inline bot icons,
//! base64 images, and badge tables, and unfolds `<details><summary>` sections into `###` headings.

use std::borrow::Cow;

use crate::transformer::{
    TransformContext, TransformResult, Transformer, collapse_blank_lines_preserving_fences,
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
        let is_gh_view = ctx.tool == "gh"
            && matches!(
                crate::router::gh_positional_subcommands(ctx.args),
                ("issue", "view") | ("release", "view") | ("pr", "view") | ("repo", "view")
            );
        let preprocessed = if is_gh_view {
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
                if matches!(k, "draft" | "prerelease" | "immutable") && v == "false" {
                    continue;
                }
                if k == "asset" {
                    assets.push(v.to_string());
                    continue;
                }
                if matches!(k, "created" | "published")
                    && v.len() >= 10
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
            let close_len = trimmed.chars().take_while(|&c| c == fence_ch).count();
            if close_len >= fence_len && trimmed[close_len..].trim().is_empty() {
                in_fence = None;
            }
            continue;
        }
        if !in_comment && !in_svg && (trimmed.starts_with("```") || trimmed.starts_with("~~~")) {
            let ch = trimmed.chars().next().unwrap();
            let len = trimmed.chars().take_while(|&c| c == ch).count();
            in_fence = Some((ch, len));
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
        if starts_with_ascii_icase(trimmed, b"<svg") {
            if !contains_ascii_icase(line, b"</svg>") {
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

    collapse_blank_lines_preserving_fences(&out)
}

/// Removes inline HTML comments, `<svg>`, `<picture>`, layout tags, and bot noise images from one line.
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
    Cow::Owned(strip_markdown_noise_images(&s))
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
