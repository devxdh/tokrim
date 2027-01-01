//! Terminal and JSON rendering helpers for `tkr review`.

use serde_json::json;

use super::{ReviewFinding, ReviewReport, Severity};
use crate::ui;

// ============================================================================
// Rendering
// ============================================================================

pub(super) fn render_text(report: &ReviewReport, max_findings: usize, no_color: bool) -> String {
    let p = ui::Palette::for_stdout(no_color);
    render_text_with_palette(report, max_findings, p)
}

pub(super) fn render_text_with_palette(
    report: &ReviewReport,
    max_findings: usize,
    p: ui::Palette,
) -> String {
    let r = &report.radius;
    let verdict = report.verdict();
    let v_color = match report.max_severity() {
        None => p.green,
        Some(Severity::Warn) => p.yellow,
        Some(Severity::High) | Some(Severity::Critical) => p.red,
    };
    let v_glyph = match report.max_severity() {
        None => "✓",
        Some(Severity::Warn) => "▲",
        Some(Severity::High) | Some(Severity::Critical) => "✖",
    };

    let mut extras = Vec::new();
    if r.lockfiles_ignored > 0 {
        extras.push(format!("{} lockfile(s) ignored", r.lockfiles_ignored));
    }
    if r.generated_ignored > 0 {
        extras.push(format!("{} generated ignored", r.generated_ignored));
    }
    if r.binary_files > 0 {
        extras.push(format!("{} binary", r.binary_files));
    }
    let extra_str = if extras.is_empty() {
        String::new()
    } else {
        format!(", {}", extras.join(", "))
    };

    let mut out = format!(
        "{}tkr review{} {}({} · {} file(s),{} {}+{}{}{}/{}{}-{}{}{}{}){}  {}{}{} {}{}\n",
        p.bold,
        p.reset,
        p.dim,
        report.source,
        r.files_changed,
        p.reset,
        p.green,
        r.lines_added,
        p.reset,
        p.dim,
        p.reset,
        p.red,
        r.lines_removed,
        p.reset,
        p.dim,
        extra_str,
        p.reset,
        p.bold,
        v_color,
        v_glyph,
        verdict,
        p.reset,
    );

    if report.findings.is_empty() {
        out.push_str(&format!(
            "\n  {}✓{} No secrets, new deps, weakened tests, unsafe patterns, or debug leftovers found.\n",
            p.green, p.reset
        ));
    } else {
        for (sev, label, color) in [
            (Severity::Critical, "Critical", p.red),
            (Severity::High, "High", p.red),
            (Severity::Warn, "Warnings", p.yellow),
        ] {
            let group: Vec<&ReviewFinding> = report
                .findings
                .iter()
                .filter(|f| f.severity == sev)
                .collect();
            if group.is_empty() {
                continue;
            }
            out.push_str(&format!(
                "\n{}{}{} ({}){}\n",
                p.bold,
                color,
                label,
                group.len(),
                p.reset
            ));
            let limit = if max_findings == 0 {
                group.len()
            } else {
                max_findings
            };
            for f in group.iter().take(limit) {
                let loc = match f.line {
                    Some(ln) => format!("{}:{ln}", f.file),
                    None => f.file.clone(),
                };
                out.push_str(&format!(
                    "  {}[{:<11}]{} {}{}{}  {}\n",
                    color, f.category, p.reset, p.cyan, loc, p.reset, f.message
                ));
                if let Some(ref snip) = f.snippet {
                    out.push_str(&format!("                {}│ {}{}\n", p.dim, snip, p.reset));
                }
            }
            if group.len() > limit {
                out.push_str(&format!(
                    "  {}... {} more {label} finding(s) (pass --max-findings 0 to show all){}\n",
                    p.dim,
                    group.len() - limit,
                    p.reset
                ));
            }
        }
    }

    // Compact blast-radius summary
    out.push_str(&format!("\n{}Blast Radius{}\n", p.bold, p.reset));
    out.push_str(&format!(
        "  {}Files:{}        {} total ({} source, {} test)\n",
        p.dim, p.reset, r.files_changed, r.source_files_changed, r.test_files_changed
    ));
    if !r.public_added.is_empty() || !r.public_removed.is_empty() {
        out.push_str(&format!(
            "  {}Public API:{}   {}+{} added{}, {}-{} removed{}\n",
            p.dim,
            p.reset,
            p.green,
            r.public_added.len(),
            p.reset,
            if r.public_removed.is_empty() {
                p.dim
            } else {
                p.yellow
            },
            r.public_removed.len(),
            p.reset
        ));
    }
    if !r.deps_added.is_empty() {
        let names: Vec<&str> = r
            .deps_added
            .iter()
            .take(8)
            .map(|(_, d)| d.as_str())
            .collect();
        out.push_str(&format!(
            "  {}Dependencies:{} {}+{} ({}){}\n",
            p.dim,
            p.reset,
            p.yellow,
            r.deps_added.len(),
            names.join(", "),
            p.reset
        ));
    }
    if r.tests_added > 0 || r.tests_removed > 0 || r.tests_skipped > 0 {
        out.push_str(&format!(
            "  {}Tests:{}        {}+{} added{}, {}-{} removed{}, {}{} skipped/ignored{}\n",
            p.dim,
            p.reset,
            p.green,
            r.tests_added,
            p.reset,
            if r.tests_removed > 0 { p.red } else { p.dim },
            r.tests_removed,
            p.reset,
            if r.tests_skipped > 0 { p.red } else { p.dim },
            r.tests_skipped,
            p.reset
        ));
    }
    if report.max_severity().is_some_and(|s| s >= Severity::High) {
        out.push_str(&format!(
            "\n{}Next: review Critical/High items before committing (use `--strict` in pre-commit/CI).{}\n",
            p.dim, p.reset
        ));
    }
    out
}

pub(super) fn render_json(report: &ReviewReport) -> String {
    let r = &report.radius;
    let findings: Vec<_> = report
        .findings
        .iter()
        .map(|f| {
            json!({
                "severity": f.severity.as_str(),
                "category": f.category,
                "file": f.file,
                "line": f.line,
                "message": f.message,
                "snippet": f.snippet,
            })
        })
        .collect();
    serde_json::to_string_pretty(&json!({
        "source": report.source,
        "verdict": report.verdict(),
        "blast_radius": {
            "files_changed": r.files_changed,
            "source_files_changed": r.source_files_changed,
            "test_files_changed": r.test_files_changed,
            "lockfiles_ignored": r.lockfiles_ignored,
            "generated_ignored": r.generated_ignored,
            "binary_files": r.binary_files,
            "lines_added": r.lines_added,
            "lines_removed": r.lines_removed,
            "deps_added": r.deps_added,
            "public_added": r.public_added,
            "public_removed": r.public_removed,
            "tests_added": r.tests_added,
            "tests_removed": r.tests_removed,
            "tests_skipped": r.tests_skipped,
        },
        "findings": findings,
    }))
    .unwrap_or_else(|_| "{}".to_string())
}
