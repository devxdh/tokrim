use std::borrow::Cow;

use crate::transformer::{TransformContext, TransformResult, Transformer};

/// Compacts GitHub PR, issue, and comment Markdown without ever altering code blocks.
pub struct MarkdownTransformer;

impl Transformer for MarkdownTransformer {
    fn transform(&self, input: &[u8], _ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };
        let out = compact(text);
        let compacted = out.len() != input.len() || out.as_bytes() != input;
        TransformResult {
            output: out.into_bytes(),
            compacted,
        }
    }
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
    let mut in_fence: Option<char> = None;
    let mut in_comment = false;
    let mut in_svg = false;

    for line in input.split_inclusive('\n') {
        let trimmed = line.trim_start();

        // 1. Protect fenced code blocks (` ``` ` or `~~~`) so code examples/diffs are never mangled.
        if let Some(fence_ch) = in_fence {
            out.push_str(line);
            if trimmed.starts_with(fence_ch)
                && trimmed.chars().take_while(|&c| c == fence_ch).count() >= 3
            {
                in_fence = None;
            }
            continue;
        }
        if !in_comment && !in_svg && (trimmed.starts_with("```") || trimmed.starts_with("~~~")) {
            let ch = trimmed.chars().next().unwrap();
            in_fence = Some(ch);
            out.push_str(line);
            continue;
        }

        // 2. Track multi-line HTML comments `<!-- ... -->` (often bot telemetry)
        if in_comment {
            if line.contains("-->") {
                in_comment = false;
            }
            continue;
        }
        if trimmed.starts_with("<!--") {
            if !line.contains("-->") {
                in_comment = true;
            }
            continue;
        }

        // 3. Track multi-line `<svg>...</svg>` blocks
        if in_svg {
            if line.to_ascii_lowercase().contains("</svg>") {
                in_svg = false;
            }
            continue;
        }
        if trimmed.to_ascii_lowercase().starts_with("<svg") {
            if !line.to_ascii_lowercase().contains("</svg>") {
                in_svg = true;
            }
            continue;
        }

        // 4. Strip inline comments, SVGs, `<picture>` icons, base64 data URIs, and empty-alt icons
        let cleaned = strip_inline_bloat(line);
        let cleaned_trimmed = cleaned.trim();

        if is_noise_html_line(cleaned_trimmed)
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

    collapse_blank_lines(&out)
}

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
            return res;
        }
    }
    res.push_str(&input[pos..]);
    res
}

fn strip_delimited(input: &str, start_pat: &str, end_pat: &str) -> String {
    let mut res = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find(start_pat) {
        res.push_str(&rest[..start]);
        let after_start = &rest[start + start_pat.len()..];
        if let Some(end) = after_start.find(end_pat) {
            rest = &after_start[end + end_pat.len()..];
        } else {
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
            let is_base64 =
                after_paren.starts_with("data:image/") && after_paren.contains(";base64,");
            let is_empty_alt_icon = alt.trim().is_empty();
            if (is_base64 || is_empty_alt_icon)
                && let Some(close_paren) = after_paren.find(')')
            {
                res.push_str(&rest[..idx]);
                rest = &after_paren[close_paren + 1..];
                continue;
            }
        }
        res.push_str(&rest[..idx + 2]);
        rest = &rest[idx + 2..];
    }
    res.push_str(rest);
    res
}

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
        && (lower.contains("img.shields.io") || lower.contains("badge"))
    {
        return true;
    }
    if lower.starts_with("<img ") && (lower.contains("img.shields.io") || lower.contains("badge")) {
        return true;
    }
    false
}

fn unfold_details_line(trimmed: &str) -> Option<String> {
    let unquoted = trimmed.trim_start_matches('>').trim();
    let lower = unquoted.to_ascii_lowercase();
    if lower == "<details>" || lower == "</details>" || lower.starts_with("<details ") {
        return Some(String::new());
    }
    if (lower.starts_with("<summary>") || lower.starts_with("<summary "))
        && lower.ends_with("</summary>")
        && let Some(gt) = unquoted.find('>')
    {
        let inner = &unquoted[gt + 1..unquoted.len() - "</summary>".len()];
        let clean = strip_inline_html_tags(inner);
        return Some(format!("### {}\n", clean.trim()));
    }
    None
}

fn is_bot_promo_footer(trimmed: &str) -> bool {
    let lower = trimmed.to_ascii_lowercase();
    lower.contains("thanks for using [coderabbit]")
        || lower.contains("add dosu to your team")
        || lower.contains("see analysis details on sonarqube cloud")
}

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

fn collapse_blank_lines(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut blank_run = 0usize;
    for line in input.lines() {
        if line.trim().is_empty() {
            blank_run += 1;
            if blank_run <= 1 {
                out.push('\n');
            }
        } else {
            blank_run = 0;
            out.push_str(line.trim_end());
            out.push('\n');
        }
    }
    out.trim_end().to_string() + "\n"
}
