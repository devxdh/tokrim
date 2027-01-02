//! Terminal and dark-mode SVG card renderers for `tkr learn`.

use std::fmt::Write as _;

use super::commands::short_path_tail;
use super::{CONTEXT_BLOAT_LINES, LearnReport, LearnedFinding, MAX_EMITTED_RULES};
use crate::transformer::redact;
use crate::ui;

pub(super) fn render_terminal(report: &LearnReport, p: &ui::Palette) {
    let scope = report
        .repo_scope
        .as_deref()
        .map(|s| format!(" · repo {}", short_path_tail(s)))
        .unwrap_or_default();
    let agent_summary = if report.agents_scanned.is_empty() {
        "none".to_string()
    } else {
        report
            .agents_scanned
            .iter()
            .map(|(a, c)| format!("{a}:{c}"))
            .collect::<Vec<_>>()
            .join(" · ")
    };

    println!(
        "{}tkr learn{} (last {}d · {} sessions scanned{scope} · local only)\n",
        p.bold, p.reset, report.days, report.sessions_scanned
    );
    println!("  Harnesses:       {agent_summary}");
    println!(
        "  Tool errors:     {}  ·  Host truncations: {}  ·  Est. avoidable: ~{} tok",
        report.total_errors,
        report.total_truncations,
        format_k(report.total_est_wasted_tokens)
    );

    if !report.context_audits.is_empty() {
        println!("\n{}Context File Health:{}", p.bold, p.reset);
        for a in &report.context_audits {
            let status = if !a.ghost_paths.is_empty() {
                format!("{}[{} dead path(s)]{}", p.red, a.ghost_paths.len(), p.reset)
            } else if a.bloated {
                format!("{}[bloated]{}", p.yellow, p.reset)
            } else {
                format!("{}[lean]{}", p.green, p.reset)
            };
            println!(
                "  {status} {}: {} lines (~{} tok/turn)",
                a.path,
                a.lines,
                format_k(a.est_tokens_per_turn)
            );
            if a.bloated {
                println!(
                    "     {}Tip: keep root instructions under {CONTEXT_BLOAT_LINES} lines; long files dilute attention and burn tokens every turn.{}",
                    p.dim, p.reset
                );
            }
            if !a.ghost_paths.is_empty() {
                println!(
                    "     {}Dead paths: {} (not found on disk){}",
                    p.dim,
                    a.ghost_paths.join(", "),
                    p.reset
                );
            }
        }
    }

    if let Some(ref eff) = report.effectiveness {
        println!(
            "\n{}Rule Effectiveness (since {}):{}",
            p.bold, eff.since_human, p.reset
        );
        println!(
            "  Errors: {} -> {}  ·  Edit mismatches: {} -> {}",
            eff.prev_errors, eff.curr_errors, eff.prev_edits, eff.curr_edits
        );
        if !eff.stale_rules.is_empty() {
            println!(
                "  {}Stale rules (no recent hits, consider pruning):{}",
                p.yellow, p.reset
            );
            for r in eff.stale_rules.iter().take(5) {
                println!("    - {r}");
            }
        }
    }

    if report.findings.is_empty() {
        println!(
            "\n{}No recurring mistake patterns met the threshold. Try `--days 90` or `--min-count 1`.{}",
            p.dim, p.reset
        );
        return;
    }

    let actionable: Vec<&LearnedFinding> = report
        .findings
        .iter()
        .filter(|f| f.category != "loop")
        .collect();
    let loops_only: Vec<&LearnedFinding> = report
        .findings
        .iter()
        .filter(|f| f.category == "loop")
        .collect();

    if !actionable.is_empty() {
        println!("\n{}Actionable Fixes:{}", p.bold, p.reset);
        for (idx, f) in actionable.iter().enumerate() {
            print_finding(idx + 1, f, p);
        }
    }
    if !loops_only.is_empty() {
        println!(
            "\n{}Failure Diagnostics{} {}(kept out of AGENTS.md unless --all-rules):{}",
            p.bold, p.reset, p.dim, p.reset
        );
        for (idx, f) in loops_only.iter().enumerate() {
            print_finding(idx + 1, f, p);
        }
    }

    if !report.agents_md_block.trim().is_empty() {
        println!(
            "\n{}Learned Rules{} {}(capped at {MAX_EMITTED_RULES} concrete rules):{}",
            p.bold, p.reset, p.dim, p.reset
        );
        for line in report.agents_md_block.lines() {
            println!("  {line}");
        }
    }

    if report.agents_scanned.contains_key("claude") && report.days >= 30 {
        println!(
            "\n{}Note:{} Claude Code deletes transcripts after 30d by default (`cleanupPeriodDays` in ~/.claude/settings.json).",
            p.dim, p.reset
        );
    }
}

fn print_finding(num: usize, f: &LearnedFinding, p: &ui::Palette) {
    let badge = match f.category.as_str() {
        "manifest" => format!("{}[repo]{}", p.green, p.reset),
        "swap" => format!("{}[swap]{}", p.green, p.reset),
        "error-sig" => format!("{}[err]{}", p.yellow, p.reset),
        "loop" => format!("{}[loop]{}", p.red, p.reset),
        "edit-loop" => format!("{}[edit]{}", p.yellow, p.reset),
        "truncation" => format!("{}[trunc]{}", p.yellow, p.reset),
        "secret" => format!("{}[secret]{}", p.red, p.reset),
        _ => format!("{}[read]{}", p.cyan, p.reset),
    };
    let tok_note = if f.est_wasted_tokens > 0 {
        format!("  (~{} tok)", format_k(f.est_wasted_tokens))
    } else {
        String::new()
    };
    println!(
        "  {num}. {badge} {}{}{}{}",
        p.bold, f.title, p.reset, tok_note
    );
    println!("     {}{}{}", p.dim, f.evidence, p.reset);
    if f.category != "loop" {
        println!("     {}Rule:{} {}{}", p.reset, p.cyan, f.rule, p.reset);
    }
}

/// Renders a shareable dark-mode SVG card summarizing top `tkr learn` receipts.
pub fn render_learn_svg(report: &LearnReport) -> String {
    let agents = if report.agents_scanned.is_empty() {
        "none".to_string()
    } else {
        report
            .agents_scanned
            .iter()
            .take(5)
            .map(|(a, c)| format!("{a}: {c}"))
            .collect::<Vec<_>>()
            .join("  ·  ")
    };
    let mut rows = String::new();
    for (idx, f) in report.findings.iter().take(4).enumerate() {
        let y = 166 + (idx as i32) * 38;
        let color = match f.category.as_str() {
            "swap" => "#3fb950",
            "loop" | "secret" => "#f85149",
            "edit-loop" | "truncation" => "#e3b341",
            _ => "#58a6ff",
        };
        let tag = f.category.to_ascii_uppercase();
        let title = escape_xml(&truncate_chars(&f.title.replace('`', ""), 58));
        let count = format!("{}x", f.occurrences);
        let _ = writeln!(
            rows,
            r##"  <rect x="32" y="{ry}" width="78" height="22" rx="4" fill="#161b22" stroke="{color}" stroke-width="1"/>
  <text x="71" y="{ty}" fill="{color}" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="10" font-weight="700" text-anchor="middle">{tag}</text>
  <text x="122" y="{ty}" fill="#e6edf3" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="12.5">{title}</text>
  <text x="688" y="{ty}" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="12" font-weight="700" text-anchor="end">{count}</text>"##,
            ry = y - 15,
            ty = y,
        );
    }
    if rows.is_empty() {
        rows = r##"  <text x="32" y="180" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="13">No recurring mistake patterns found in this window.</text>"##.to_string();
    }

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="720" height="350" viewBox="0 0 720 350">
  <rect width="720" height="350" rx="14" fill="#0d1117" stroke="#30363d" stroke-width="1.5"/>
  <text x="32" y="44" fill="#f0f6fc" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="22" font-weight="700">tkr learn</text>
  <text x="164" y="44" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="13">last {days}d · {sessions} sessions · local only</text>
  <text x="32" y="70" fill="#58a6ff" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="12">{agents}</text>
  <line x1="32" y1="88" x2="688" y2="88" stroke="#21262d" stroke-width="1"/>
  <text x="32" y="118" fill="#f85149" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="22" font-weight="700">{errors}</text>
  <text x="32" y="136" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11">tool errors</text>
  <text x="180" y="118" fill="#e3b341" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="22" font-weight="700">{truncs}</text>
  <text x="180" y="136" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11">host truncations</text>
  <text x="360" y="118" fill="#3fb950" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="22" font-weight="700">~{wasted} tok</text>
  <text x="360" y="136" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11">est. avoidable</text>
  <text x="560" y="118" fill="#d2a8ff" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="22" font-weight="700">{findings_n}</text>
  <text x="560" y="136" fill="#8b949e" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11">rules mined</text>
{rows}
  <line x1="32" y1="306" x2="688" y2="306" stroke="#21262d" stroke-width="1"/>
  <text x="32" y="328" fill="#6e7681" font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11.5">github.com/devxdh/tokrim  ·  local only, secrets redacted</text>
</svg>
"##,
        days = report.days,
        sessions = report.sessions_scanned,
        agents = escape_xml(&agents),
        errors = report.total_errors,
        truncs = report.total_truncations,
        wasted = format_k(report.total_est_wasted_tokens),
        findings_n = report.findings.len(),
    )
}

pub(super) fn redact_excerpt(s: &str) -> String {
    let red = redact::redact_secrets_always(s);
    truncate_chars(red.trim(), 120)
}

pub(super) fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(3)).collect();
        out.push_str("...");
        out
    }
}

pub(super) fn format_k(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

pub(super) fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
