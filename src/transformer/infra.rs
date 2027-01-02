//! Compactor for infrastructure & Go lint CLIs:
//! - `golangci-lint` (`run`): groups repeated `(file, linter, message)` diagnostics while keeping
//!   exact `file:line:col` for unique findings and 100% of linter names & counts.
//! - `terraform` / `tofu` (`plan`, `validate`, `show`, `output`): strips `Refreshing state...`,
//!   `Reading...`, legend banners, and unchanged resource attributes while preserving every `+`/`~`/`-`
//!   resource change, changed attribute, `Plan:` summary, warning, and error.

use crate::transformer::logs::strip_ansi;
use crate::transformer::{TransformContext, TransformResult, Transformer, collapse_blank_lines};

/// Compacts `golangci-lint`, `terraform`, and `tofu` output.
pub struct InfraTransformer;

impl Transformer for InfraTransformer {
    fn transform(&self, input: &[u8], ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(raw_text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        let text = strip_ansi(raw_text);
        let cleaned = match ctx.tool {
            "golangci-lint" => compact_golangci_lint(&text),
            "terraform" | "tofu" => compact_terraform(&text),
            _ => text.into_owned(),
        };
        let out = cleaned.into_bytes();
        let compacted = out.len() != input.len() || out.as_slice() != input;
        TransformResult {
            output: out,
            compacted,
        }
    }
}

struct GoLintGroup {
    file: String,
    msg: String,
    raw_single: String,
    lines: Vec<String>,
}

fn compact_golangci_lint(input: &str) -> String {
    let mut groups: Vec<GoLintGroup> = Vec::new();
    let mut other: Vec<String> = Vec::new();
    let mut matched_any = false;

    for raw in input.lines() {
        let trimmed = raw
            .trim_end_matches('\r')
            .rsplit('\r')
            .next()
            .unwrap_or("")
            .trim_end();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((file, line_no, msg)) = parse_go_lint_diag(trimmed) {
            matched_any = true;
            if let Some(g) = groups.iter_mut().find(|g| g.file == file && g.msg == msg) {
                g.lines.push(line_no.to_string());
            } else {
                groups.push(GoLintGroup {
                    file: file.to_string(),
                    msg: msg.to_string(),
                    raw_single: trimmed.to_string(),
                    lines: vec![line_no.to_string()],
                });
            }
            continue;
        }
        // Drop caret/gutter lines that follow classic golangci-lint findings.
        if trimmed.starts_with('^') || trimmed.starts_with("|\t") || trimmed.starts_with("| ") {
            continue;
        }
        other.push(trimmed.to_string());
    }

    if !matched_any {
        return input.to_string();
    }

    let mut out = String::with_capacity(input.len() / 2);
    for g in &groups {
        if g.lines.len() == 1 {
            out.push_str(&g.raw_single);
            out.push('\n');
        } else {
            let lines_str = if g.lines.len() <= 10 {
                g.lines.join(", ")
            } else {
                format!("{}, +{} more", g.lines[..10].join(", "), g.lines.len() - 10)
            };
            out.push_str(&format!(
                "{} (x{}, lines {lines_str}): {}\n",
                g.file,
                g.lines.len(),
                g.msg
            ));
        }
    }
    for line in &other {
        out.push_str(line);
        out.push('\n');
    }
    collapse_blank_lines(&out)
}

/// Parses `path/file.go:12:5: msg (linter)` into `(file, line, msg)`.
fn parse_go_lint_diag(trimmed: &str) -> Option<(&str, &str, &str)> {
    let (loc, msg) = trimmed.split_once(": ")?;
    let mut parts = loc.rsplitn(3, ':');
    let col = parts.next()?;
    let line = parts.next()?;
    let file = parts.next()?;
    if !file.ends_with(".go")
        || line.is_empty()
        || col.is_empty()
        || !line.chars().all(|c| c.is_ascii_digit())
        || !col.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    Some((file, line, msg))
}

fn is_tf_block_close(trimmed: &str) -> bool {
    let head = trimmed.split('#').next().unwrap_or(trimmed).trim_end();
    matches!(head, "}" | "}," | "]" | "],")
}

fn compact_terraform(input: &str) -> String {
    let mut out = String::with_capacity(input.len() / 3);
    let mut refreshed_count = 0usize;
    let mut in_legend = false;
    let mut in_resource_block = false;
    let mut diff_nest_depth: usize = 0;
    let mut in_diag_block = false;
    let mut hidden_unchanged = 0usize;
    let mut known_after_apply = 0usize;
    let mut skip_note_line = false;

    for raw in input.lines() {
        let line = raw
            .trim_end_matches('\r')
            .rsplit('\r')
            .next()
            .unwrap_or("")
            .trim_end();
        let trimmed = line.trim();

        if skip_note_line {
            skip_note_line = false;
            continue;
        }
        if trimmed.starts_with("Note: You didn't use the -out option") {
            skip_note_line = true;
            continue;
        }

        // Always keep box-drawing diagnostic blocks (`╷`, `│ Error:`, `│ Warning:`, `╵`).
        if trimmed.starts_with('╷') {
            in_diag_block = true;
            in_legend = false;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if in_diag_block {
            out.push_str(line);
            out.push('\n');
            if trimmed.starts_with('╵') {
                in_diag_block = false;
            }
            continue;
        }

        // Drop Terraform/OpenTofu legend boilerplate before the resource diffs.
        if trimmed.starts_with("Terraform used the selected providers")
            || trimmed.starts_with("OpenTofu used the selected providers")
            || trimmed.starts_with("Resource actions are indicated with the following symbols:")
        {
            in_legend = true;
            continue;
        }
        if in_legend {
            if trimmed.starts_with("# ")
                || trimmed.starts_with("Plan:")
                || trimmed.starts_with("No changes.")
                || trimmed.starts_with("Changes to Outputs:")
                || trimmed.starts_with("Error:")
                || trimmed.starts_with("Warning:")
            {
                in_legend = false;
            } else {
                continue;
            }
        }

        // Collapse noisy state-refresh and data-source read progress lines.
        if trimmed.contains(": Refreshing state...")
            || trimmed.contains(": Reading...")
            || trimmed.contains(": Read complete after ")
            || trimmed.starts_with("Acquiring state lock.")
            || trimmed.starts_with("Releasing state lock.")
        {
            refreshed_count += 1;
            continue;
        }

        // Collapse `# (N unchanged attributes hidden)` notes.
        if trimmed.starts_with("# (")
            && trimmed.contains("unchanged")
            && trimmed.ends_with("hidden)")
        {
            hidden_unchanged += 1;
            continue;
        }

        // Detect resource headers (`  # aws_instance.web will be created/updated/destroyed`).
        if trimmed.starts_with("# ")
            && (trimmed.contains("will be ")
                || trimmed.contains("must be ")
                || trimmed.contains("has changed"))
        {
            in_resource_block = true;
            diff_nest_depth = 0;
            out.push_str(trimmed);
            out.push('\n');
            continue;
        }

        if in_resource_block {
            // Keep closing brace/bracket, opening resource declaration, and actual diff lines (`+`, `-`, `~`).
            let is_diff_line = trimmed.starts_with("+ ")
                || trimmed.starts_with("- ")
                || trimmed.starts_with("~ ")
                || trimmed.starts_with("-/+ ")
                || trimmed.starts_with("+/- ")
                || trimmed.starts_with("+/− ")
                || trimmed.starts_with("−/+ ")
                || trimmed == "+"
                || trimmed == "-"
                || trimmed == "~";
            let is_block_edge = trimmed.starts_with("resource ")
                || trimmed.starts_with("data ")
                || trimmed.starts_with("module ")
                || trimmed == "}"
                || trimmed == "},"
                || trimmed == "]"
                || trimmed == "],";
            if trimmed.starts_with("Plan:")
                || trimmed.starts_with("Changes to Outputs:")
                || trimmed.starts_with("Error:")
                || trimmed.starts_with("Warning:")
                || trimmed.starts_with("Note:")
                || trimmed.starts_with("────────")
            {
                in_resource_block = false;
                diff_nest_depth = 0;
            } else if is_diff_line || is_block_edge {
                if trimmed.starts_with("+ ") && trimmed.ends_with("= (known after apply)") {
                    known_after_apply += 1;
                    continue;
                }
                let after_prefix = trimmed
                    .strip_prefix("+/− ")
                    .or_else(|| trimmed.strip_prefix("-/+ "))
                    .or_else(|| trimmed.strip_prefix("+/- "))
                    .or_else(|| trimmed.strip_prefix("+ "))
                    .or_else(|| trimmed.strip_prefix("- "))
                    .or_else(|| trimmed.strip_prefix("~ "))
                    .unwrap_or(trimmed);
                let is_top_block_edge = after_prefix.starts_with("resource ")
                    || after_prefix.starts_with("data ")
                    || after_prefix.starts_with("module ");
                if is_diff_line
                    && !is_block_edge
                    && !is_top_block_edge
                    && (trimmed.ends_with('{') || trimmed.ends_with('['))
                {
                    diff_nest_depth += 1;
                } else if is_tf_block_close(trimmed) {
                    diff_nest_depth = diff_nest_depth.saturating_sub(1);
                }
                out.push_str(line);
                out.push('\n');
                continue;
            } else if diff_nest_depth > 0 {
                // Keep nested child attributes inside added/removed/changed blocks.
                if trimmed.ends_with('{') || trimmed.ends_with('[') {
                    diff_nest_depth += 1;
                }
                out.push_str(line);
                out.push('\n');
                continue;
            } else if trimmed.is_empty() {
                continue;
            } else if trimmed.contains(" = ") {
                hidden_unchanged += 1;
                continue;
            }
        }

        // Drop horizontal separator rules.
        if trimmed.len() >= 10 && trimmed.chars().all(|c| c == '─' || c == '-') {
            continue;
        }

        // Preserve `Plan:`, `No changes.`, `Success!`, `Error:`, `Warning:`, and outputs.
        if !trimmed.is_empty() {
            out.push_str(line);
            out.push('\n');
        }
    }

    if refreshed_count > 0 || hidden_unchanged > 0 || known_after_apply > 0 {
        let mut notes = Vec::new();
        if refreshed_count > 0 {
            notes.push(format!("{refreshed_count} refresh/read lines omitted"));
        }
        if hidden_unchanged > 0 {
            notes.push(format!("{hidden_unchanged} unchanged attrs omitted"));
        }
        if known_after_apply > 0 {
            notes.push(format!(
                "{known_after_apply} known-after-apply attrs omitted"
            ));
        }
        out.push_str(&format!("({})\n", notes.join(", ")));
    }

    let collapsed = collapse_blank_lines(&out);
    if collapsed.trim().is_empty() {
        input.to_string()
    } else {
        collapsed
    }
}
