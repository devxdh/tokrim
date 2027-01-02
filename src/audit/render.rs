//! Terminal, Markdown, and JSON renderers for `tkr audit`.

use serde_json::json;

use super::AuditReport;
use crate::stats;
use crate::ui;

pub fn render_human(report: &AuditReport, show_sample: bool, use_color: bool) -> String {
    let p = ui::Palette::new(use_color);
    let (bold, dim, green, yellow, reset) = (p.bold, p.dim, p.green, p.yellow, p.reset);

    let repo_name = report
        .dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| report.dir.display().to_string());

    let detected = if report.detected.is_empty() {
        "general".to_string()
    } else {
        report.detected.join(", ")
    };

    let mut out = String::new();
    out.push_str(&format!(
        "{bold}tkr audit{reset} · {bold}{repo_name}{reset} ({dim}{detected} · {}{reset})\n",
        report.mode_label
    ));
    if report.may_write_cache_tools.is_empty() {
        out.push_str(&format!(
            "{dim}Checked in {:.1}s. No files were written and your stats history was not changed.{reset}\n\n",
            report.elapsed_ms as f64 / 1000.0
        ));
    } else {
        out.push_str(&format!(
            "{dim}Checked in {:.1}s. Stats history was not changed. Note: {} may write local build/cache folders.{reset}\n\n",
            report.elapsed_ms as f64 / 1000.0,
            report.may_write_cache_tools.join(", ")
        ));
    }

    if report.entries.is_empty() {
        out.push_str("No commands produced output to measure.\n");
    } else {
        let label_w = report
            .entries
            .iter()
            .map(|e| e.label.len())
            .max()
            .unwrap_or(10)
            .clamp(10, 32);

        out.push_str(&format!(
            "  {dim}{:<label_w$}  {:>9}  {:>9}  {:>8}  {:>10}  {}{reset}\n",
            "Command", "Original", "With tkr", "Smaller", "Tokens", "What changed"
        ));
        out.push_str(&format!(
            "  {dim}{}  {}  {}  {}  {}  {}{reset}\n",
            "─".repeat(label_w),
            "─────────",
            "─────────",
            "────────",
            "──────────",
            "────────────────────"
        ));

        let mut total_raw: u64 = 0;
        let mut total_tkr: u64 = 0;
        for entry in &report.entries {
            total_raw += entry.raw_bytes as u64;
            total_tkr += entry.compacted_bytes as u64;
            let saved = entry.raw_bytes.saturating_sub(entry.compacted_bytes) as u64;
            let pct = (saved * 100)
                .checked_div(entry.raw_bytes as u64)
                .unwrap_or(0);
            let est_tok = saved / 4;
            let pct_color = if pct >= 40 {
                green
            } else if pct >= 10 {
                yellow
            } else {
                dim
            };
            out.push_str(&format!(
                "  {:<label_w$}  {:>9}  {:>9}  {pct_color}{:>7}%{reset}  {:>10}  {dim}{}{reset}\n",
                entry.label,
                stats::fmt_bytes(entry.raw_bytes as u64),
                stats::fmt_bytes(entry.compacted_bytes as u64),
                pct,
                format!("-{}", stats::fmt_tokens(est_tok)),
                entry.kept_note,
            ));
        }

        let total_saved = total_raw.saturating_sub(total_tkr);
        let total_pct = (total_saved * 100).checked_div(total_raw).unwrap_or(0);
        let total_tok = total_saved / 4;
        let usd_per_100 = (total_tok as f64 * 100.0 / 1_000_000.0) * report.rate.per_m_tokens;

        out.push_str(&format!(
            "  {dim}{}  {}  {}  {}  {}{reset}\n",
            "─".repeat(label_w),
            "─────────",
            "─────────",
            "────────",
            "──────────"
        ));
        out.push_str(&format!(
            "  {bold}{:<label_w$}  {:>9}  {:>9}  {green}{:>7}%{reset}{bold}  {:>10}{reset}\n\n",
            "Total",
            stats::fmt_bytes(total_raw),
            stats::fmt_bytes(total_tkr),
            total_pct,
            format!("-{}", stats::fmt_tokens(total_tok)),
        ));

        out.push_str(&format!(
            "  Less text to read: {bold}~{} fewer tokens{reset} each time ({dim}estimated as saved bytes / 4{reset})\n",
            stats::fmt_tokens(total_tok)
        ));
        out.push_str(&format!(
            "  Rough cost saved:  {bold}~${usd_per_100:.2}{reset} per 100 runs ({dim}{}{reset})\n",
            stats::fmt_rate(&report.rate)
        ));
        out.push_str(
            "  Safety net:        errors, code matches, and exit codes stay intact. Full output is saved locally if trimmed.\n",
        );

        if show_sample
            && let Some(best) = report
                .entries
                .iter()
                .max_by_key(|e| e.raw_bytes.saturating_sub(e.compacted_bytes))
        {
            let saved = best.raw_bytes.saturating_sub(best.compacted_bytes);
            if saved > 0 {
                out.push_str(&format!(
                    "\n{bold}Sample: {}{reset} ({} -> {})\n",
                    best.label,
                    stats::fmt_bytes(best.raw_bytes as u64),
                    stats::fmt_bytes(best.compacted_bytes as u64),
                ));
                out.push_str(&format!("{dim}--- raw ---{reset}\n{}\n", best.raw_sample));
                out.push_str(&format!(
                    "{green}--- tkr ---{reset}\n{}\n",
                    best.compacted_sample
                ));
            }
        }
    }

    if !report.skipped.is_empty() {
        out.push_str(&format!("\n{bold}Skipped{reset}\n"));
        for item in &report.skipped {
            out.push_str(&format!(
                "  {dim}-{reset} {}: {dim}{}{reset}\n",
                item.label, item.reason
            ));
        }
    }

    if !report.also_available.is_empty() {
        out.push_str(&format!(
            "\n{bold}Also detected in this repo{reset}\n  {dim}{}{reset}\n",
            report.also_available.join(", ")
        ));
    }

    out.push('\n');
    let has_checks = report.skipped.iter().any(|s| s.reason.contains("--checks"));
    let has_tests = report
        .skipped
        .iter()
        .any(|s| s.reason.contains("--with-tests"));
    let has_online = report.skipped.iter().any(|s| s.reason.contains("--online"));
    let mut hints = Vec::new();
    if !report.checks && has_checks {
        hints.push("--checks");
    }
    if !report.with_tests && has_tests {
        hints.push("--with-tests");
    }
    if !report.online && has_online {
        hints.push("--online");
    }
    if !hints.is_empty() {
        out.push_str(&format!(
            "Tip: run {bold}tkr audit {}{reset} to include more tools, or {bold}tkr audit -- <cmd>{reset} to test any single command.\n",
            hints.join(" ")
        ));
    }
    if !show_sample && !report.entries.is_empty() {
        out.push_str(&format!(
            "Tip: add {bold}--sample{reset} to see a before/after example, or {bold}--share --out audit.md{reset} to save a Markdown report.\n"
        ));
    }
    out.push_str(&format!(
        "Ready to use it? Run {bold}tkr init --hook{reset} to connect your AI agent automatically.\n"
    ));

    out
}

/// Renders a copy-pasteable Markdown summary table (`--share`).
pub fn render_share_markdown(report: &AuditReport) -> String {
    let repo_name = report
        .dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| report.dir.display().to_string());

    let mut out = format!(
        "### `tkr audit`: `{repo_name}`\n\nHow much smaller common commands get with `tkr` ({}):\n\n| Command | Original | With `tkr` | Smaller by | Est. tokens saved |\n| :--- | ---: | ---: | ---: | ---: |\n",
        report.mode_label
    );

    let mut total_raw: u64 = 0;
    let mut total_tkr: u64 = 0;
    for entry in &report.entries {
        total_raw += entry.raw_bytes as u64;
        total_tkr += entry.compacted_bytes as u64;
        let saved = entry.raw_bytes.saturating_sub(entry.compacted_bytes) as u64;
        let pct = (saved * 100)
            .checked_div(entry.raw_bytes as u64)
            .unwrap_or(0);
        out.push_str(&format!(
            "| `{}` | {} | {} | {}% | -{} |\n",
            entry.label,
            stats::fmt_bytes(entry.raw_bytes as u64),
            stats::fmt_bytes(entry.compacted_bytes as u64),
            pct,
            stats::fmt_tokens(saved / 4),
        ));
    }
    let total_saved = total_raw.saturating_sub(total_tkr);
    let total_pct = (total_saved * 100).checked_div(total_raw).unwrap_or(0);
    out.push_str(&format!(
        "| **Total** | **{}** | **{}** | **{}%** | **-{}** |\n\n",
        stats::fmt_bytes(total_raw),
        stats::fmt_bytes(total_tkr),
        total_pct,
        stats::fmt_tokens(total_saved / 4),
    ));
    out.push_str(&format!(
        "*Checked in {:.1}s with `tkr {}`. Tokens are estimated as saved bytes / 4.*\n",
        report.elapsed_ms as f64 / 1000.0,
        env!("CARGO_PKG_VERSION"),
    ));
    out
}

/// Renders a machine-readable JSON report.
pub fn render_json(report: &AuditReport, include_sample: bool) -> String {
    let total_raw: u64 = report.entries.iter().map(|e| e.raw_bytes as u64).sum();
    let total_tkr: u64 = report
        .entries
        .iter()
        .map(|e| e.compacted_bytes as u64)
        .sum();
    let total_saved = total_raw.saturating_sub(total_tkr);
    let total_pct = (total_saved * 100).checked_div(total_raw).unwrap_or(0);
    let est_tokens = total_saved / 4;
    let usd_per_100 = (est_tokens as f64 * 100.0 / 1_000_000.0) * report.rate.per_m_tokens;

    let commands: Vec<serde_json::Value> = report
        .entries
        .iter()
        .map(|e| {
            let saved = e.raw_bytes.saturating_sub(e.compacted_bytes) as u64;
            let pct = (saved * 100).checked_div(e.raw_bytes as u64).unwrap_or(0);
            json!({
                "command": e.label,
                "tool": e.tool,
                "raw_bytes": e.raw_bytes,
                "tkr_bytes": e.compacted_bytes,
                "saved_bytes": saved,
                "saved_pct": pct,
                "est_tokens_saved": saved / 4,
                "kept": e.kept_note,
                "exit_code": e.exit_code,
                "duration_ms": e.duration_ms,
            })
        })
        .collect();

    let skipped: Vec<serde_json::Value> = report
        .skipped
        .iter()
        .map(|s| json!({ "command": s.label, "reason": s.reason }))
        .collect();

    let sample = if include_sample {
        report
            .entries
            .iter()
            .max_by_key(|e| e.raw_bytes.saturating_sub(e.compacted_bytes))
            .map(|best| {
                json!({
                    "command": best.label,
                    "raw": best.raw_sample,
                    "tkr": best.compacted_sample,
                })
            })
    } else {
        None
    };

    let payload = json!({
        "dir": report.dir.display().to_string(),
        "mode": report.mode_label,
        "detected": report.detected,
        "checks": report.checks,
        "with_tests": report.with_tests,
        "online": report.online,
        "may_write_cache_tools": report.may_write_cache_tools,
        "elapsed_ms": report.elapsed_ms,
        "rate_per_m_tokens": report.rate.per_m_tokens,
        "rate_label": report.rate.label,
        "totals": {
            "raw_bytes": total_raw,
            "tkr_bytes": total_tkr,
            "saved_bytes": total_saved,
            "saved_pct": total_pct,
            "est_tokens_saved": est_tokens,
            "est_usd_per_100_passes": (usd_per_100 * 1000.0).round() / 1000.0,
        },
        "commands": commands,
        "skipped": skipped,
        "also_available": report.also_available,
        "sample": sample,
    });

    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
}
