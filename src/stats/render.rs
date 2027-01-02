//! Terminal, Markdown, SVG/PNG card, JSON renderers, and rate/window parsers for `tkr stats`.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;

use super::{DetailedStats, MODEL_RATES, RateSpec, ToolStats};

pub fn render_stats_card(stats: &DetailedStats, tool_filter: Option<&str>, color: bool) -> String {
    render_stats_card_with_opts(stats, tool_filter, None, &RateSpec::default(), color)
}

/// Renders the terminal savings card with optional `--since` window and `--rate` pricing.
pub fn render_stats_card_with_opts(
    stats: &DetailedStats,
    tool_filter: Option<&str>,
    since_label: Option<&str>,
    rate: &RateSpec,
    color: bool,
) -> String {
    let p = crate::ui::Palette::new(color);
    let (bold, dim, cyan, green, yellow, reset) =
        (p.bold, p.dim, p.cyan, p.green, p.yellow, p.reset);

    let s = &stats.total;
    let saved = s.raw_bytes.saturating_sub(s.compacted_bytes);
    let pct = (saved * 100).checked_div(s.raw_bytes).unwrap_or(0);
    let est_tokens = saved / 4;
    let est_usd = (est_tokens as f64 / 1_000_000.0) * rate.per_m_tokens;
    let pct_color = if pct >= 70 {
        green
    } else if pct >= 35 {
        yellow
    } else {
        dim
    };

    let scope = match (tool_filter, since_label) {
        (Some(t), Some(w)) => format!("stats ({t}, last {w})"),
        (Some(t), None) => format!("stats ({t})"),
        (None, Some(w)) => format!("savings summary (last {w})"),
        (None, None) => "savings summary".to_string(),
    };
    let title = format!("tokrim v{} · {scope}", env!("CARGO_PKG_VERSION"));
    let rule = "──────────────────────────────────────────────────────────────────";

    let mut out = String::new();
    out.push_str(&format!("{bold}{cyan}{title}{reset}\n"));
    out.push_str(&format!("{dim}{rule}{reset}\n"));
    out.push_str(&format!(
        "  {dim}Runs{reset}      {:>10}      {dim}Raw{reset}     {:>10}\n",
        fmt_count(s.runs),
        fmt_bytes(s.raw_bytes)
    ));
    out.push_str(&format!(
        "  {dim}Spills{reset}    {:>10}      {dim}Out{reset}     {:>10}\n",
        fmt_count(stats.total_spills),
        fmt_bytes(s.compacted_bytes)
    ));
    out.push_str(&format!(
        "  {dim}Tokens{reset}    {:>10}      {dim}Saved{reset}   {:>10}\n",
        format!("~{}", fmt_tokens(est_tokens)),
        fmt_bytes(saved)
    ));
    out.push_str(&format!(
        "  {dim}Est. ${reset}    {:>10}      {dim}Cut{reset}     {pct_color}{} {:>3}%{reset}\n",
        format!("${est_usd:.2}"),
        render_bar(pct, 10),
        pct
    ));
    if stats.delivered_raw_bytes > 0 && stats.delivered_raw_bytes < s.raw_bytes {
        let d_saved = stats
            .delivered_raw_bytes
            .saturating_sub(stats.delivered_compacted_bytes);
        let d_pct = (d_saved * 100)
            .checked_div(stats.delivered_raw_bytes)
            .unwrap_or(0);
        out.push_str(&format!(
            "  {dim}Delivered*{reset} {:>10} ({d_pct}% capped at 24KB/cmd; realistic counterfactual)\n",
            fmt_bytes(d_saved)
        ));
    }

    if !stats.by_tool.is_empty() {
        out.push_str(&format!("{dim}{rule}{reset}\n"));
        out.push_str(&format!(
            "  {dim}{:<14} {:>5} {:>6} {:>9} {:>9} {:>9}  {}{reset}\n",
            "Tool", "Runs", "Spill", "Raw", "Out", "Saved", "Cut"
        ));
        for t in &stats.by_tool {
            let ts = t.raw_bytes.saturating_sub(t.compacted_bytes);
            let tp = (ts * 100).checked_div(t.raw_bytes).unwrap_or(0);
            let bar_col = if tp >= 70 {
                green
            } else if tp >= 35 {
                yellow
            } else {
                dim
            };
            let recall_note = if t.recalls > 0 && t.spills > 0 {
                let r_pct = (t.recalls * 100) / t.spills;
                format!("  {dim}recall {r_pct}% ({}){reset}", fmt_count(t.recalls))
            } else if t.recalls > 0 {
                format!("  {dim}recall ({}){reset}", fmt_count(t.recalls))
            } else {
                String::new()
            };
            out.push_str(&format!(
            "  {bold}{:<14}{reset} {:>5} {:>6} {:>9} {:>9} {:>9}  {bar_col}{} {:>3}%{reset}{recall_note}\n",
            t.tool,
            fmt_count(t.runs),
            fmt_count(t.spills),
            fmt_bytes(t.raw_bytes),
            fmt_bytes(t.compacted_bytes),
            fmt_bytes(ts),
            render_bar(tp, 10),
            tp
        ));
        }
    } else if s.runs == 0 {
        out.push_str(&format!(
            "\n  {dim}No runs recorded yet. Run commands via `tkr` to start tracking.{reset}\n"
        ));
    }

    out.push_str(&format!("{dim}{rule}{reset}\n"));
    let rate_desc = fmt_rate(rate);
    let mut foot = format!("{dim}Est. tokens = saved bytes / 4 · Est. $ = @{rate_desc}");
    if stats.legacy_runs > 0 {
        foot.push_str(&format!(
            " · {} legacy run(s) without tool tag",
            fmt_count(stats.legacy_runs)
        ));
    }
    if stats.untimestamped_runs > 0 {
        foot.push_str(&format!(
            " · {} older untimestamped run(s) excluded",
            fmt_count(stats.untimestamped_runs)
        ));
    }
    foot.push_str(&format!("{reset}\n"));
    out.push_str(&foot);
    out
}

/// Renders a compact, copy-paste-ready Markdown card for sharing (`--share` / `--markdown`).
pub fn render_share_card(
    stats: &DetailedStats,
    tool_filter: Option<&str>,
    since_label: Option<&str>,
    rate: &RateSpec,
) -> String {
    let s = &stats.total;
    let saved = s.raw_bytes.saturating_sub(s.compacted_bytes);
    let pct = (saved * 100).checked_div(s.raw_bytes).unwrap_or(0);
    let est_tokens = saved / 4;
    let est_usd = (est_tokens as f64 / 1_000_000.0) * rate.per_m_tokens;

    let heading = match (tool_filter, since_label) {
        (Some(t), Some(w)) => format!("**tokrim (`tkr`) · `{t}`, last {w}**"),
        (Some(t), None) => format!("**tokrim (`tkr`) · `{t}`**"),
        (None, Some(w)) => format!("**tokrim (`tkr`) · last {w}**"),
        (None, None) => "**tokrim (`tkr`) · lifetime savings**".to_string(),
    };

    let mut out = format!(
        "{heading}\n\
         {} runs · {} → {} (**{pct}% cut**, ~{} tokens saved)\n",
        fmt_count(s.runs),
        fmt_bytes(s.raw_bytes),
        fmt_bytes(s.compacted_bytes),
        fmt_tokens(est_tokens)
    );

    if tool_filter.is_none() && !stats.by_tool.is_empty() && saved > 0 {
        let top: Vec<String> = stats
            .by_tool
            .iter()
            .take(3)
            .map(|t| {
                let ts = t.raw_bytes.saturating_sub(t.compacted_bytes);
                let share = (ts * 100).checked_div(saved).unwrap_or(0);
                format!("`{}` ({share}%)", t.tool)
            })
            .collect();
        out.push_str(&format!("Top tools: {}\n", top.join(", ")));
    }

    let rate_desc = fmt_rate(rate);
    out.push_str(&format!(
        "Est. saved: ~${est_usd:.2} (@ {rate_desc}) · `.raw` spills: {}\n",
        fmt_count(stats.total_spills)
    ));
    if stats.untimestamped_runs > 0 {
        out.push_str(&format!(
            "_({} older untimestamped run(s) excluded)_\n",
            fmt_count(stats.untimestamped_runs)
        ));
    }
    out
}

/// Renders a clean, dependency-free, shareable SVG savings card matching
/// `assets/images/stats-card-template.png` (`1000x540`, widescreen dark slate + emerald).
/// Every `<text>` element carries explicit inline `font-family` and `fill` attributes
/// (no `<style>` blocks) so text renders identically in GitHub, X, Discord, and ImageMagick.
pub fn render_svg_card(
    stats: &DetailedStats,
    tool_filter: Option<&str>,
    since_label: Option<&str>,
    rate: &RateSpec,
) -> String {
    let s = &stats.total;
    let saved = s.raw_bytes.saturating_sub(s.compacted_bytes);
    let pct_f = if s.raw_bytes > 0 {
        (saved as f64 / s.raw_bytes as f64) * 100.0
    } else {
        0.0
    };
    let est_tokens = saved / 4;
    let est_usd = (est_tokens as f64 / 1_000_000.0) * rate.per_m_tokens;

    let scope = match (tool_filter, since_label) {
        (Some(t), Some(w)) => format!("{t} · Last {w}"),
        (Some(t), None) => format!("{t} Stats"),
        (None, Some(w)) => format!("Last {w} Stats"),
        (None, None) => "Lifetime Stats".to_string(),
    };
    let rate_desc = match rate.label {
        Some(lbl) => format!("{lbl} (${:.2}/1M tokens)", rate.per_m_tokens),
        None => format!("${:.2}/1M tokens", rate.per_m_tokens),
    };
    let header_right = format!("{scope} · {rate_desc}");

    let top_tools: Vec<&ToolStats> = if tool_filter.is_none() {
        stats.by_tool.iter().take(6).collect()
    } else {
        Vec::new()
    };

    let has_savers = !top_tools.is_empty();
    let height: usize = if has_savers { 540 } else { 408 };
    let footer_div_y = height - 62;
    let footer_y = height - 30;
    let hero_bar_w = ((pct_f.clamp(0.0, 100.0) / 100.0) * 240.0).round();

    let spill_sub = if stats.total_spills == 1 {
        "1 .raw log saved".to_string()
    } else {
        format!("{} .raw logs saved", fmt_count(stats.total_spills))
    };

    const SANS: &str =
        "ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, Helvetica, Arial, sans-serif";
    const MONO: &str = "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace";

    let mut svg = String::with_capacity(6144);
    svg.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="{height}" viewBox="0 0 1000 {height}" role="img" aria-label="tokrim savings card">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#0b1018"/>
      <stop offset="100%" stop-color="#0f1522"/>
    </linearGradient>
    <linearGradient id="emeraldBar" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="#079f6e"/>
      <stop offset="100%" stop-color="#17e396"/>
    </linearGradient>
  </defs>

  <rect x="0.5" y="0.5" width="999" height="{h_border}" rx="16" fill="url(#bg)" stroke="#263244" stroke-width="1.2"/>

  <!-- Header -->
  <rect x="34" y="25" width="38" height="38" rx="9" fill="#08241d" stroke="#164e3e" stroke-width="1.2"/>
  <text x="53" y="50" font-family="{MONO}" font-size="16" font-weight="800" fill="#10d88b" text-anchor="middle">&gt;_</text>
  <text x="88" y="51" font-family="{SANS}" font-size="22" font-weight="700" fill="#f8fafc" letter-spacing="-0.3">tokrim</text>
  <text x="966" y="49" font-family="{SANS}" font-size="15" font-weight="500" fill="#cbd5e1" text-anchor="end">{header_right}</text>

  <line x1="34" y1="84" x2="966" y2="84" stroke="#1f2a3a" stroke-width="1"/>

  <!-- Hero 3-column row -->
  <text x="184" y="158" font-family="{MONO}" font-size="48" font-weight="800" fill="#f8fafc" text-anchor="middle" letter-spacing="-1.5">{tokens}</text>
  <text x="184" y="186" font-family="{SANS}" font-size="16" fill="#94a3b8" text-anchor="middle">tokens saved</text>

  <line x1="336" y1="112" x2="336" y2="206" stroke="#1f2a3a" stroke-width="1"/>

  <text x="500" y="158" font-family="{MONO}" font-size="48" font-weight="800" fill="#10d88b" text-anchor="middle" letter-spacing="-1.5">~${usd:.2}</text>
  <text x="500" y="186" font-family="{SANS}" font-size="16" fill="#94a3b8" text-anchor="middle">estimated cost saved</text>

  <line x1="664" y1="112" x2="664" y2="206" stroke="#1f2a3a" stroke-width="1"/>

  <text x="816" y="158" font-family="{MONO}" font-size="48" font-weight="800" fill="#f8fafc" text-anchor="middle" letter-spacing="-1.5">{pct_f:.1}%</text>
  <text x="816" y="186" font-family="{SANS}" font-size="16" fill="#94a3b8" text-anchor="middle">average output reduction</text>
  <rect x="696" y="201" width="240" height="8" rx="4" fill="#243041"/>
  <rect x="696" y="201" width="{hero_bar_w}" height="8" rx="4" fill="url(#emeraldBar)"/>

  <!-- 3 Metric tiles -->
  <rect x="34" y="232" width="298" height="106" rx="12" fill="#111926" stroke="#253244" stroke-width="1.2"/>
  <text x="58" y="264" font-family="{SANS}" font-size="15" font-weight="600" fill="#e2e8f0">Output Size</text>
  <text x="58" y="298" font-family="{MONO}" font-size="22" font-weight="700" fill="#f8fafc">{raw_sz} <tspan fill="#94a3b8">-&gt;</tspan> <tspan fill="#10d88b">{out_sz}</tspan></text>
  <text x="58" y="321" font-family="{SANS}" font-size="13" fill="#94a3b8">{saved_sz} removed</text>

  <rect x="351" y="232" width="298" height="106" rx="12" fill="#111926" stroke="#253244" stroke-width="1.2"/>
  <text x="375" y="264" font-family="{SANS}" font-size="15" font-weight="600" fill="#e2e8f0">Commands Cleaned</text>
  <text x="375" y="298" font-family="{MONO}" font-size="24" font-weight="700" fill="#f8fafc">{runs}</text>
  <text x="375" y="321" font-family="{SANS}" font-size="13" fill="#94a3b8">processed locally</text>

  <rect x="668" y="232" width="298" height="106" rx="12" fill="#111926" stroke="#253244" stroke-width="1.2"/>
  <text x="692" y="264" font-family="{SANS}" font-size="15" font-weight="600" fill="#e2e8f0">Safety Backups</text>
  <text x="692" y="298" font-family="{MONO}" font-size="24" font-weight="700" fill="#f8fafc">{spills}</text>
  <text x="692" y="321" font-family="{SANS}" font-size="13" fill="#94a3b8">{spill_sub}</text>
"##,
        height = height,
        h_border = height - 1,
        SANS = SANS,
        MONO = MONO,
        header_right = xml_escape(&header_right),
        tokens = xml_escape(&fmt_tokens(est_tokens)),
        usd = est_usd,
        pct_f = pct_f,
        hero_bar_w = hero_bar_w,
        raw_sz = xml_escape(&fmt_bytes(s.raw_bytes)),
        out_sz = xml_escape(&fmt_bytes(s.compacted_bytes)),
        saved_sz = xml_escape(&fmt_bytes(saved)),
        runs = xml_escape(&fmt_count(s.runs)),
        spills = xml_escape(&fmt_count(stats.total_spills)),
        spill_sub = xml_escape(&spill_sub),
    ));

    if has_savers {
        svg.push_str(&format!(
            r##"  <text x="34" y="376" font-family="{SANS}" font-size="13" font-weight="700" fill="#cbd5e1" letter-spacing="0.4">TOP SAVERS <tspan font-weight="400" fill="#94a3b8">(% cut)</tspan></text>
"##
        ));
        for (idx, t) in top_tools.iter().enumerate() {
            let col = idx / 3;
            let row = idx % 3;
            let y = 406 + row * 28;
            let name_x = if col == 0 { 34 } else { 516 };
            let bar_x = if col == 0 { 166 } else { 646 };
            let pct_x = if col == 0 { 488 } else { 966 };
            let bar_max = 246.0;
            let ts = t.raw_bytes.saturating_sub(t.compacted_bytes);
            let tp = (ts * 100).checked_div(t.raw_bytes).unwrap_or(0);
            let bw = ((tp.min(100) as f64 / 100.0) * bar_max).round();
            svg.push_str(&format!(
                r##"  <text x="{name_x}" y="{y}" font-family="{MONO}" font-size="15" font-weight="600" fill="#e2e8f0">{name}</text>
  <rect x="{bar_x}" y="{bar_y}" width="246" height="14" rx="4" fill="#243041"/>
  <rect x="{bar_x}" y="{bar_y}" width="{bw}" height="14" rx="4" fill="url(#emeraldBar)"/>
  <text x="{pct_x}" y="{y}" font-family="{MONO}" font-size="14" fill="#94a3b8" text-anchor="end">{tp}% cut</text>
"##,
                name_x = name_x,
                bar_x = bar_x,
                pct_x = pct_x,
                y = y,
                bar_y = y - 12,
                MONO = MONO,
                name = xml_escape(&t.tool),
                bw = bw,
                tp = tp,
            ));
        }
    }

    // Minimal GitHub mark + footer (no watermark).
    let gh_y = footer_y - 14;
    svg.push_str(&format!(
        r##"  <line x1="34" y1="{footer_div_y}" x2="966" y2="{footer_div_y}" stroke="#1f2a3a" stroke-width="1"/>
  <g transform="translate(34, {gh_y}) scale(0.95)">
    <path fill="#94a3b8" fill-rule="evenodd" d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z"/>
  </g>
  <text x="58" y="{footer_y}" font-family="{SANS}" font-size="13" fill="#94a3b8">github.com/devxdh/tokrim</text>
  <text x="966" y="{footer_y}" font-family="{SANS}" font-size="13" fill="#94a3b8" text-anchor="end">bytes / 4 estimate · zero telemetry · no data leaves your machine</text>
</svg>
"##
    ));
    svg
}

/// Returns `path` if it does not already exist, otherwise appends `-2`, `-3`, ...
/// before the file extension (e.g. `tkr-stats.png` -> `tkr-stats-2.png`).
pub fn resolve_unique_card_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let parent = path.parent();
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("tkr-stats");
    let ext = path.extension().and_then(|e| e.to_str());
    for n in 2u64.. {
        let file_name = match ext {
            Some(e) if !e.is_empty() => format!("{stem}-{n}.{e}"),
            _ => format!("{stem}-{n}"),
        };
        let candidate = match parent {
            Some(dir) if !dir.as_os_str().is_empty() => dir.join(file_name),
            _ => PathBuf::from(file_name),
        };
        if !candidate.exists() {
            return candidate;
        }
    }
    path.to_path_buf()
}

/// Converts an SVG string to a crisp high-DPI PNG by invoking an available local
/// converter (`rsvg-convert`, `magick`, `inkscape`, or `convert`) with zero Rust deps.
pub(super) fn export_svg_to_png(svg: &str, dest: &Path) -> Result<&'static str, String> {
    let tmp_svg = std::env::temp_dir().join(format!("tokrim-card-{}.svg", fastrand::u64(..)));
    fs::write(&tmp_svg, svg.as_bytes())
        .map_err(|e| format!("failed to write temp SVG {}: {e}", tmp_svg.display()))?;

    let tmp_s = tmp_svg.to_string_lossy().into_owned();
    let dest_s = dest.to_string_lossy().into_owned();

    let candidates: &[(&'static str, Vec<&str>)] = &[
        ("rsvg-convert", vec!["-z", "2", "-o", &dest_s, &tmp_s]),
        (
            "magick",
            vec!["-density", "192", "-background", "none", &tmp_s, &dest_s],
        ),
        (
            "inkscape",
            vec![
                &tmp_s,
                "--export-type=png",
                "--export-dpi=192",
                "-o",
                &dest_s,
            ],
        ),
        // Never invoke bare `convert` on Windows (`C:\Windows\System32\convert.exe` is FAT->NTFS).
        #[cfg(not(windows))]
        (
            "convert",
            vec!["-density", "192", "-background", "none", &tmp_s, &dest_s],
        ),
    ];

    let mut used = None;
    for (bin, args) in candidates {
        if let Ok(status) = std::process::Command::new(bin)
            .args(args)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            && status.success()
        {
            used = Some(*bin);
            break;
        }
    }
    let _ = fs::remove_file(&tmp_svg);

    used.ok_or_else(|| {
        "PNG export requires one of `rsvg-convert`, `magick`, `inkscape`, or `convert` in PATH (or use --card --svg --out card.svg)".to_string()
    })
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

pub(super) fn print_json(
    path: &Path,
    stats: &DetailedStats,
    tool_filter: Option<&str>,
    since_label: Option<&str>,
    rate: &RateSpec,
) {
    let s = &stats.total;
    let saved = s.raw_bytes.saturating_sub(s.compacted_bytes);
    let pct = (saved * 100).checked_div(s.raw_bytes).unwrap_or(0);
    let est_tokens_saved = saved / 4;
    let est_usd = (est_tokens_saved as f64 / 1_000_000.0) * rate.per_m_tokens;

    let tools: Vec<_> = stats
        .by_tool
        .iter()
        .map(|t| {
            let ts = t.raw_bytes.saturating_sub(t.compacted_bytes);
            let tp = (ts * 100).checked_div(t.raw_bytes).unwrap_or(0);
            json!({
                "tool": t.tool,
                "runs": t.runs,
                "spills": t.spills,
                "recalls": t.recalls,
                "raw_bytes": t.raw_bytes,
                "compacted_bytes": t.compacted_bytes,
                "saved_bytes": ts,
                "saved_pct": tp,
                "est_tokens_saved": ts / 4,
            })
        })
        .collect();

    let payload = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "path": path.to_string_lossy(),
        "tool_filter": tool_filter,
        "since": since_label,
        "rate_per_m_tokens": rate.per_m_tokens,
        "rate_label": rate.label,
        "runs": s.runs,
        "spills": stats.total_spills,
        "recalls": stats.total_recalls,
        "legacy_runs": stats.legacy_runs,
        "untimestamped_runs": stats.untimestamped_runs,
        "raw_bytes": s.raw_bytes,
        "compacted_bytes": s.compacted_bytes,
        "saved_bytes": saved,
        "saved_pct": pct,
        "delivered_raw_bytes": stats.delivered_raw_bytes,
        "delivered_saved_bytes": stats
            .delivered_raw_bytes
            .saturating_sub(stats.delivered_compacted_bytes),
        "est_tokens_saved": est_tokens_saved,
        "est_usd_saved": (est_usd * 10_000.0).round() / 10_000.0,
        "by_tool": tools,
    });
    println!("{}", serde_json::to_string_pretty(&payload).unwrap());
}

/// Parses `--since <Nh|Nd|Nm|all>` into `(canonical_label, optional_duration_secs)`.
pub fn parse_since(raw: &str) -> Result<(String, Option<u64>), String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed == "all" {
        return Ok(("all".to_string(), None));
    }
    if trimmed.len() < 2 {
        return Err(format!(
            "invalid --since value '{raw}' (expected e.g. 24h, 7d, 30d, 60m, or all)"
        ));
    }
    let Some(unit_char) = trimmed.chars().next_back() else {
        return Err(format!(
            "invalid --since value '{raw}' (expected e.g. 24h, 7d, 30d, 60m, or all)"
        ));
    };
    let num_str = &trimmed[..trimmed.len() - unit_char.len_utf8()];
    let unit = &trimmed[trimmed.len() - unit_char.len_utf8()..];
    let n: u64 = num_str.parse().map_err(|_| {
        format!("invalid --since value '{raw}' (expected e.g. 24h, 7d, 30d, 60m, or all)")
    })?;
    if n == 0 {
        return Err(format!(
            "invalid --since value '{raw}' (duration must be > 0)"
        ));
    }
    let mult = match unit {
        "m" => 60,
        "h" => 3_600,
        "d" => 86_400,
        _ => {
            return Err(format!(
                "invalid --since unit in '{raw}' (expected m, h, or d)"
            ));
        }
    };
    Ok((format!("{n}{unit}"), Some(n.saturating_mul(mult))))
}

/// Parses `--rate <$/1M or preset name>` into a [`RateSpec`].
pub fn parse_rate(raw: &str) -> Result<RateSpec, String> {
    let lower = raw.trim().to_ascii_lowercase();
    if let Ok(price) = lower.parse::<f64>() {
        if price.is_finite() && price >= 0.0 {
            return Ok(RateSpec {
                per_m_tokens: price,
                label: None,
            });
        }
        return Err(format!("invalid --rate value '{raw}' (must be >= 0)"));
    }

    for &(preset, price) in MODEL_RATES {
        if lower == preset {
            return Ok(RateSpec {
                per_m_tokens: price,
                label: Some(preset),
            });
        }
    }

    let normalized = lower
        .strip_prefix("gemini-4-")
        .or_else(|| lower.strip_prefix("gemini-"))
        .or_else(|| lower.strip_prefix("claude-"))
        .or_else(|| lower.strip_prefix("gpt-"))
        .unwrap_or(&lower);
    let normalized = normalized
        .strip_prefix("4-")
        .or_else(|| normalized.strip_prefix("5-5-"))
        .or_else(|| normalized.strip_prefix("6-"))
        .unwrap_or(normalized);

    for &(preset, price) in MODEL_RATES {
        if normalized == preset {
            return Ok(RateSpec {
                per_m_tokens: price,
                label: Some(preset),
            });
        }
    }

    let names: Vec<&str> = MODEL_RATES.iter().map(|(n, _)| *n).collect();
    Err(format!(
        "unknown --rate '{raw}' (pass a $/1M number or preset: {})",
        names.join(", ")
    ))
}

pub(crate) fn fmt_rate(rate: &RateSpec) -> String {
    match rate.label {
        Some(name) => format!("${:.2}/1M uncached input, {name}", rate.per_m_tokens),
        None => format!("${:.2}/1M uncached input", rate.per_m_tokens),
    }
}

fn render_bar(pct: u64, width: usize) -> String {
    let clamped = pct.min(100) as usize;
    let filled = (clamped * width + 50) / 100;
    let empty = width.saturating_sub(filled);
    format!("{}{}", "█".repeat(filled), "░".repeat(empty))
}

fn fmt_count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub(crate) fn fmt_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub(crate) fn fmt_tokens(tokens: u64) -> String {
    if tokens >= 1_000_000 {
        format!("{:.1}M", tokens as f64 / 1_000_000.0)
    } else if tokens >= 1_000 {
        format!("{:.1}k", tokens as f64 / 1_000.0)
    } else {
        format!("{tokens}")
    }
}
