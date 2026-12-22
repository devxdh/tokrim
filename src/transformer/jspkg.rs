//! Compacts JavaScript/TypeScript package-manager, script-runner, and bundler output:
//! - Runners (`npm`, `npx`, `pnpm`, `yarn`, `bun run`): sniffs output and delegates directly to
//!   [`JsTestTransformer`] or [`JsDiagTransformer`] when applicable, otherwise cleans package logs.
//! - Package ops (`install`, `audit`, `outdated`): drops spinners, progress overwrites, funding
//!   notices, and decorative table borders while keeping peer-dep conflicts, errors, vulnerability
//!   severity, package names, advisory URLs, and fix versions.
//! - Bundlers (`vite build`, `esbuild`, `next build`): collapses repeated hashed chunk rows into
//!   a summary while preserving route summaries, warnings, and 100% of build errors.

use crate::transformer::jsdiag::JsDiagTransformer;
use crate::transformer::jstest::JsTestTransformer;
use crate::transformer::logs::strip_ansi;
use crate::transformer::{
    TransformContext, TransformResult, Transformer, collapse_blank_lines, split_multi_space,
};

/// Compacts JS/TS script runners, package managers, and bundlers.
pub struct JsPkgTransformer;

impl Transformer for JsPkgTransformer {
    fn transform(&self, input: &[u8], ctx: &TransformContext<'_>) -> TransformResult {
        let Ok(raw_text) = std::str::from_utf8(input) else {
            return TransformResult {
                output: input.to_vec(),
                compacted: false,
            };
        };

        let text = strip_ansi(raw_text);

        // 1. Sniff and delegate script/npx outputs directly to Tier-1 test/diagnostic compactors.
        if looks_like_jstest_output(&text) {
            return JsTestTransformer.transform(text.as_bytes(), ctx);
        }
        if looks_like_jsdiag_output(&text) {
            return JsDiagTransformer.transform(text.as_bytes(), ctx);
        }

        // 2. Bundler / framework build compaction.
        let cleaned = if matches!(ctx.tool, "vite" | "esbuild" | "next")
            || looks_like_bundler_output(&text)
        {
            compact_bundler(&text)
        } else {
            compact_pkg(&text)
        };

        let out = cleaned.into_bytes();
        let compacted = out.len() != input.len() || out.as_slice() != input;
        TransformResult {
            output: out,
            compacted,
        }
    }
}

fn clean_line(raw_line: &str) -> &str {
    raw_line
        .trim_end_matches('\r')
        .rsplit('\r')
        .next()
        .unwrap_or("")
        .trim_end()
}

fn looks_like_jstest_output(text: &str) -> bool {
    text.contains("bun test v")
        || (text.contains("ℹ tests ") && text.contains("ℹ pass "))
        || text.contains("Test Files")
        || text.contains("Test Suites:")
        || (text.contains("Ran ") && text.contains(" tests across "))
        || text.contains("RUN  v")
        || (text.contains("Running ") && text.contains(" worker"))
        || (text.contains(" › ") && (text.contains(" passed") || text.contains(" failed")))
}

fn looks_like_jsdiag_output(text: &str) -> bool {
    text.contains(": error TS")
        || text.contains(" - error TS")
        || text.contains("Checking formatting...")
        || text.contains("Format issues found")
        || text.contains("All matched files use the correct format")
        || text.contains("╭─[")
        || (text.contains("Found ") && text.contains("Finished in "))
        || (text.contains("FIXABLE") && text.contains('━'))
        || (text.contains("lint/") && text.contains('━'))
        || (text.contains("Checked ") && text.contains(" file"))
        || (text.contains("problems (") && text.contains("errors,"))
        || (text.contains("problem (") && text.contains("error,"))
}

fn looks_like_bundler_output(text: &str) -> bool {
    text.contains("building client environment for production")
        || text.contains("✓ built in ")
        || text.contains("⚡ Done in ")
        || text.contains("✘ [ERROR]")
        || text.contains("Creating an optimized production build")
        || text.contains("▲ Next.js")
}

/// Cleans `npm`/`pnpm`/`yarn`/`bun` `install`, `audit`, `outdated`, and generic runner output.
fn compact_pkg(input: &str) -> String {
    let mut out = String::with_capacity(input.len() / 2);
    let mut skip_fund_followup = false;

    for raw_line in input.lines() {
        let line = clean_line(raw_line);
        let trimmed = line.trim();

        if trimmed.is_empty() {
            skip_fund_followup = false;
            out.push('\n');
            continue;
        }

        // Drop npm/yarn/pnpm funding notices.
        if trimmed.contains("looking for funding") || trimmed.starts_with("run `npm fund`") {
            skip_fund_followup = trimmed.contains("looking for funding");
            continue;
        }
        if skip_fund_followup && trimmed.contains("npm fund") {
            skip_fund_followup = false;
            continue;
        }
        skip_fund_followup = false;

        // Drop decorative ASCII/box-drawing borders in audit/outdated tables.
        if is_border_line(trimmed) {
            continue;
        }

        // Drop spinner/progress-only lines (`⸨...⸩`, `Progress: resolved ...`).
        if is_pkg_progress_noise(trimmed) {
            continue;
        }

        // Drop verbose `> pkg@1.0.0 script` echo lines from `npm run`? Keep only if small?
        // Actually dropping `> pkg@x.y.z script` noise saves tokens while keeping all real output.
        if trimmed.starts_with("> ")
            && trimmed.contains('@')
            && !trimmed.contains("error")
            && !trimmed.contains("fail")
        {
            continue;
        }

        // Compact multi-space padded `npm outdated` / `pnpm outdated` / table rows with ` | `.
        if is_outdated_table_row(trimmed) {
            let cols = split_multi_space(trimmed);
            out.push_str(&cols.join(" | "));
            out.push('\n');
            continue;
        }

        // Always preserve errors, peer-dep conflicts (`ERESOLVE`), advisories, URLs, and fix hints verbatim.
        out.push_str(line);
        out.push('\n');
    }

    collapse_blank_lines(&out)
}

/// Cleans `vite build`, `esbuild`, and `next build` output: collapses repeated asset/chunk rows
/// while keeping route summaries, warnings, errors, and total build time.
fn compact_bundler(input: &str) -> String {
    let mut out = String::with_capacity(input.len() / 2);
    let mut vite_assets: Vec<String> = Vec::new();
    let mut esbuild_outputs: Vec<String> = Vec::new();
    let mut in_error_or_warn = false;

    let flush_vite = |out: &mut String, assets: &mut Vec<String>| {
        if assets.is_empty() {
            return;
        }
        if assets.len() <= 4 {
            for a in assets.drain(..) {
                out.push_str(&a);
                out.push('\n');
            }
            return;
        }
        let count = assets.len();
        let mut kept: Vec<String> = Vec::new();
        let mut total_kb = 0.0f64;
        let mut largest: Option<(f64, String)> = None;
        for a in assets.drain(..) {
            let kb = parse_kb_size(&a).unwrap_or(0.0);
            total_kb += kb;
            if a.contains("index.html") {
                kept.push(a);
            } else if largest.as_ref().is_none_or(|(best, _)| kb > *best) {
                largest = Some((kb, a));
            }
        }
        for k in &kept {
            out.push_str(k);
            out.push('\n');
        }
        if let Some((_, big)) = largest {
            out.push_str(&big);
            out.push('\n');
        }
        out.push_str(&format!(
            "  (total output: {total_kb:.2} kB across {count} assets)\n"
        ));
    };

    let flush_esbuild = |out: &mut String, outputs: &mut Vec<String>| {
        if outputs.is_empty() {
            return;
        }
        if outputs.len() <= 4 {
            for o in outputs.drain(..) {
                out.push_str(&o);
                out.push('\n');
            }
            return;
        }
        let count = outputs.len();
        let mut largest: Option<(f64, String)> = None;
        let mut total_bytes = 0.0f64;
        for o in outputs.drain(..) {
            let b = parse_esbuild_bytes(&o).unwrap_or(0.0);
            total_bytes += b;
            if largest.as_ref().is_none_or(|(best, _)| b > *best) {
                largest = Some((b, o));
            }
        }
        if let Some((_, big)) = largest {
            out.push_str(&format!("  {}\n", big.trim()));
        }
        out.push_str(&format!(
            "  ({count} output files, {:.1} kB total)\n",
            total_bytes / 1024.0
        ));
    };

    for raw_line in input.lines() {
        let line = clean_line(raw_line);
        let trimmed = line.trim();

        if trimmed.is_empty() {
            in_error_or_warn = false;
            flush_vite(&mut out, &mut vite_assets);
            flush_esbuild(&mut out, &mut esbuild_outputs);
            out.push('\n');
            continue;
        }

        // Always keep error/warning blocks verbatim.
        if trimmed.starts_with("✘ [ERROR]")
            || trimmed.starts_with("▲ [WARNING]")
            || trimmed.starts_with("[ERROR]")
            || trimmed.starts_with("[WARNING]")
            || trimmed.starts_with("error during build:")
            || trimmed.starts_with("Build error occurred")
            || trimmed.starts_with("Failed to compile")
        {
            in_error_or_warn = true;
            flush_vite(&mut out, &mut vite_assets);
            flush_esbuild(&mut out, &mut esbuild_outputs);
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if in_error_or_warn {
            out.push_str(line);
            out.push('\n');
            continue;
        }

        // Skip transient progress banners from Vite / Next.js.
        if trimmed.starts_with("rendering chunks (")
            || trimmed == "computing gzip size..."
            || trimmed.starts_with("transforming (")
            || trimmed.starts_with("modules transformed")
            || trimmed.starts_with("✓ ") && trimmed.contains("modules transformed")
            || trimmed.starts_with("Creating an optimized production build")
        {
            continue;
        }

        // Buffer Vite asset lines (`dist/assets/chunk_2-abc.js  0.04 kB │ gzip: 0.06 kB`).
        if is_vite_asset_line(trimmed) {
            vite_assets.push(trimmed.to_string());
            continue;
        }

        // Buffer esbuild output lines (`dist-esbuild/main.js  771b`).
        if is_esbuild_output_line(trimmed) {
            esbuild_outputs.push(trimmed.to_string());
            continue;
        }

        flush_vite(&mut out, &mut vite_assets);
        flush_esbuild(&mut out, &mut esbuild_outputs);
        out.push_str(line);
        out.push('\n');
    }

    flush_vite(&mut out, &mut vite_assets);
    flush_esbuild(&mut out, &mut esbuild_outputs);
    collapse_blank_lines(&out)
}

fn is_border_line(trimmed: &str) -> bool {
    !trimmed.is_empty()
        && trimmed.chars().all(|c| {
            matches!(
                c,
                '┌' | '┬' | '┐' | '├' | '┼' | '┤' | '└' | '┴' | '┘' | '─' | '━' | '-'
            )
        })
}

fn is_pkg_progress_noise(trimmed: &str) -> bool {
    trimmed.starts_with("Progress: resolved ")
        || trimmed.starts_with("Downloading ")
        || trimmed.starts_with("Reusing ")
        || trimmed.starts_with("Packages are hard linked")
        || trimmed.starts_with("Content-addressable store")
        || trimmed.starts_with("Virtual store is at")
        || trimmed.starts_with("[") && trimmed.contains("] Resolving packages...")
        || trimmed.starts_with("Resolving dependencies")
}

fn is_outdated_table_row(trimmed: &str) -> bool {
    if trimmed.starts_with("Package ") && trimmed.contains("Current") && trimmed.contains("Latest")
    {
        return true;
    }
    let cols = split_multi_space(trimmed);
    cols.len() >= 4
        && cols[0] != "npm"
        && cols[1].chars().next().is_some_and(|c| c.is_ascii_digit())
        && cols[2].chars().next().is_some_and(|c| c.is_ascii_digit())
        && cols[3].chars().next().is_some_and(|c| c.is_ascii_digit())
}

fn is_vite_asset_line(trimmed: &str) -> bool {
    trimmed.contains(" │ gzip:") && (trimmed.contains(" kB") || trimmed.contains(" B"))
}

fn is_esbuild_output_line(trimmed: &str) -> bool {
    let mut parts = trimmed.split_whitespace();
    let (Some(path), Some(size), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    (path.contains('/') || path.ends_with(".js") || path.ends_with(".css"))
        && size
            .strip_suffix("kb")
            .or_else(|| size.strip_suffix("mb"))
            .or_else(|| size.strip_suffix('b'))
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '.'))
}

fn parse_kb_size(line: &str) -> Option<f64> {
    let before = line.split(" │ gzip:").next()?;
    let mut parts = before.split_whitespace().rev();
    let unit = parts.next()?;
    let num_raw = parts.next()?;
    let num: f64 = num_raw.replace(',', "").parse().ok()?;
    match unit {
        "kB" | "KB" => Some(num),
        "MB" => Some(num * 1024.0),
        "B" => Some(num / 1024.0),
        _ => None,
    }
}

fn parse_esbuild_bytes(line: &str) -> Option<f64> {
    let size = line.split_whitespace().nth(1)?;
    if let Some(n) = size.strip_suffix("mb") {
        return n.parse::<f64>().ok().map(|v| v * 1024.0 * 1024.0);
    }
    if let Some(n) = size.strip_suffix("kb") {
        return n.parse::<f64>().ok().map(|v| v * 1024.0);
    }
    size.strip_suffix('b')?.parse::<f64>().ok()
}
