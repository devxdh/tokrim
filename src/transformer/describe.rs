//! Compacts `kubectl describe` output while keeping resource hierarchy and events intact.
//!
//! Removes alignment padding after `Key:`, omits empty/`<none>`/`<unset>` leaf fields
//! and `kubectl.kubernetes.io/last-applied-configuration` blobs, and collapses multi-space
//! table padding in `Conditions:` and `Events:` sections into ` | `.

use crate::transformer::{
    TransformContext, TransformResult, Transformer, collapse_blank_lines, split_multi_space,
};

/// Compacts `kubectl describe` output without losing resource status or event details.
pub struct DescribeTransformer;

impl Transformer for DescribeTransformer {
    fn transform(&self, input: &[u8], ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        let final_out = if ctx.tool == "docker" {
            compact_docker_info(text)
        } else {
            compact_kubectl_describe(text)
        };
        let compacted = final_out.len() != input.len() || final_out.as_bytes() != input;
        TransformResult {
            output: final_out.into_bytes(),
            compacted,
        }
    }
}

/// Compacts `docker info` by collapsing the `Plugins:` section into one line, dropping
/// default-false/inactive/zero noise fields, and keeping server/driver/resource/warning lines.
fn compact_docker_info(text: &str) -> String {
    let mut out = String::with_capacity(text.len() / 2);
    let mut plugins_indent: Option<usize> = None;
    let mut plugins: Vec<String> = Vec::new();
    let mut cur_plugin: Option<String> = None;

    let flush_plugins =
        |out: &mut String, cur_plugin: &mut Option<String>, plugins: &mut Vec<String>| {
            if let Some(p) = cur_plugin.take() {
                plugins.push(p);
            }
            if !plugins.is_empty() {
                out.push_str(&format!("Plugins: {}\n", plugins.join(", ")));
                plugins.clear();
            }
        };

    for raw_line in text.lines() {
        let line_no_cr = raw_line.trim_end_matches('\r');
        let trimmed = line_no_cr.trim();
        if trimmed.is_empty() {
            continue;
        }
        let indent_len = line_no_cr.len() - line_no_cr.trim_start().len();

        if let Some(p_ind) = plugins_indent {
            if indent_len > p_ind {
                if let Some(ver) = trimmed.strip_prefix("Version:")
                    && let Some(p) = cur_plugin.as_mut()
                {
                    let v = ver.trim();
                    if !v.is_empty() {
                        p.push(' ');
                        p.push_str(v);
                    }
                } else if indent_len == p_ind + 1
                    && let Some((name, _)) = trimmed.split_once(':')
                {
                    if let Some(p) = cur_plugin.take() {
                        plugins.push(p);
                    }
                    cur_plugin = Some(name.trim().to_string());
                }
                continue;
            }
            flush_plugins(&mut out, &mut cur_plugin, &mut plugins);
            plugins_indent = None;
        }

        if trimmed == "Plugins:" && indent_len <= 1 {
            plugins_indent = Some(indent_len);
            continue;
        }

        if let Some((key, val)) = split_kv_line(line_no_cr.trim_start()) {
            let k = key.trim();
            if val.is_empty()
                || is_empty_describe_value(val)
                || matches!(
                    (k, val),
                    ("Debug Mode", "false")
                        | ("Experimental", "false")
                        | ("Live Restore Enabled", "false")
                        | ("Swarm", "inactive")
                        | ("Paused", "0")
                        | ("Stopped", "0")
                        | ("No Proxy", "")
                        | ("HTTP Proxy", "")
                        | ("HTTPS Proxy", "")
                        | ("Context", "default")
                )
            {
                continue;
            }
            let indent = &line_no_cr[..indent_len];
            out.push_str(indent);
            out.push_str(k);
            out.push_str(": ");
            out.push_str(val);
            out.push('\n');
            continue;
        }

        out.push_str(line_no_cr.trim_end());
        out.push('\n');
    }
    if plugins_indent.is_some() {
        flush_plugins(&mut out, &mut cur_plugin, &mut plugins);
    }
    collapse_blank_lines(&out)
}

fn compact_kubectl_describe(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_images = false;
    let mut image_count = 0usize;
    let mut in_node_pods = false;
    let mut node_pods_lines: Vec<String> = Vec::new();

    let flush_images = |out: &mut String, count: &mut usize| {
        if *count > 0 {
            out.push_str(&format!("[tkr: {} container images omitted]\n", *count));
            *count = 0;
        }
    };
    let flush_node_pods = |out: &mut String, rows: &mut Vec<String>| {
        if rows.len() >= 8 {
            out.push_str(&format!("[tkr: {} pods listed on node]\n", rows.len()));
        } else {
            for r in rows.iter() {
                out.push_str(r);
                out.push('\n');
            }
        }
        rows.clear();
    };

    for raw_line in text.lines() {
        let line_no_cr = raw_line.trim_end_matches('\r');
        if line_no_cr.trim().is_empty() {
            if in_images {
                flush_images(&mut out, &mut image_count);
                in_images = false;
            }
            if in_node_pods {
                flush_node_pods(&mut out, &mut node_pods_lines);
                in_node_pods = false;
            }
            out.push('\n');
            continue;
        }

        let indent_len = line_no_cr.len() - line_no_cr.trim_start().len();
        let indent = &line_no_cr[..indent_len];
        let raw_body = &line_no_cr[indent_len..];
        let body = raw_body.trim_end();

        if in_images {
            if indent_len > 0 {
                if !body.starts_with("Names") && !body.starts_with("-----") {
                    image_count += 1;
                }
                continue;
            }
            flush_images(&mut out, &mut image_count);
            in_images = false;
        }
        if in_node_pods {
            if indent_len > 0 {
                if !body.starts_with("Namespace") && !body.starts_with("---------") {
                    node_pods_lines
                        .push(format!("{indent}{}", split_multi_space(body).join(" | ")));
                }
                continue;
            }
            flush_node_pods(&mut out, &mut node_pods_lines);
            in_node_pods = false;
        }

        if indent_len == 0 && body == "Images:" {
            out.push_str("Images:\n");
            in_images = true;
            continue;
        }
        if indent_len == 0 && body.starts_with("Non-terminated Pods:") {
            out.push_str(body);
            out.push('\n');
            in_node_pods = true;
            continue;
        }

        if body.starts_with("kubectl.kubernetes.io/last-applied-configuration:") {
            out.push_str(indent);
            out.push_str("kubectl.kubernetes.io/last-applied-configuration: <omitted>\n");
            continue;
        }

        // Empty leaf fields in `kubectl describe` (`IP:   `, `Container ID:  `) have spaces after `:`,
        // whereas section headers (`Containers:`, `Events:`) end directly at `:`.
        if let Some((key, val)) = split_kv_line(raw_body) {
            if val.is_empty() || is_empty_describe_value(val) {
                continue;
            }
            out.push_str(indent);
            out.push_str(key);
            out.push_str(": ");
            out.push_str(val);
            out.push('\n');
            continue;
        }

        // Collapse multi-space column padding inside Conditions/Events rows while keeping indent.
        let collapsed = split_multi_space(body).join(" | ");
        out.push_str(indent);
        out.push_str(&collapsed);
        out.push('\n');
    }

    if in_images {
        flush_images(&mut out, &mut image_count);
    }
    if in_node_pods {
        flush_node_pods(&mut out, &mut node_pods_lines);
    }
    collapse_blank_lines(&out)
}

/// Splits `Key:     Value` (at least one space after `:`) into `("Key", "Value")` while
/// leaving section headers (`Containers:`) and URLs (`http://...`) untouched.
fn split_kv_line(raw_body: &str) -> Option<(&str, &str)> {
    let colon = raw_body.find(": ")?;
    let key = &raw_body[..colon];
    if key.is_empty() || key.contains("  ") || key.starts_with("http") {
        return None;
    }
    let rest = raw_body[colon + 1..].trim();
    Some((key, rest))
}

fn is_empty_describe_value(val: &str) -> bool {
    matches!(val, "<none>" | "<unset>" | "<nil>")
}
