#!/usr/bin/env python3
"""Deterministic benchmark runner and Markdown report generator for tokrim (tkr).

Reads targets from scripts/bench/targets.json, runs raw / rtk / tkr commands,
saves raw JSON results, and renders per-tool reports plus root REPORT.md.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import math
import os
import platform
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BENCH_DIR = Path(__file__).resolve().parent
TARGETS_PATH = BENCH_DIR / "targets.json"
TOOL_TEMPLATE_PATH = BENCH_DIR / "template.md"
ROOT_TEMPLATE_PATH = BENCH_DIR / "root_template.md"
RESULTS_DIR = BENCH_DIR / "results"
DEFAULT_CACHE_PATH = Path("/tmp/tkr_bench_results.json")
AGENT_EVAL_JSON_PATH = ROOT / "target" / "agent_eval_results.json"


def est_tokens(byte_count: int) -> int:
    return math.ceil(byte_count / 4) if byte_count > 0 else 0


def fmt_bytes_tok(byte_count: int) -> str:
    return f"{byte_count:,} B (~{est_tokens(byte_count):,} tok)"


def pct_cut(raw_b: int, new_b: int) -> int:
    if raw_b <= 0:
        return 0
    return int((raw_b - new_b) * 100 / raw_b)


def pct_cut_float(raw_b: int, new_b: int) -> str:
    if raw_b <= 0:
        return "0.0%"
    return f"{(raw_b - new_b) * 100.0 / raw_b:.1f}%"


def cmd_str(cmd: list[str]) -> str:
    return " ".join(shlex.quote(part) if " " in part or "(" in part or "?" in part else part for part in cmd)


def resolve_tkr(explicit: str | None) -> str:
    if explicit:
        return str(Path(explicit).resolve())
    rel = ROOT / "target" / "release" / "tkr"
    if rel.is_file() and os.access(rel, os.X_OK):
        return str(rel)
    found = shutil.which("tkr")
    if found:
        return found
    raise SystemExit("error: tkr binary not found (build target/release/tkr or pass --tkr)")


def get_version(bin_path: str) -> str:
    res = subprocess.run([bin_path, "--version"], capture_output=True, text=True, check=False)
    out = (res.stdout or res.stderr).strip()
    return out.splitlines()[0] if out else bin_path


def run_capture(
    cmd: list[str],
    capture_both: bool = False,
    cwd: str | None = None,
    env: dict[str, str] | None = None,
) -> tuple[int, int]:
    """Runs cmd and returns (exit_code, captured_byte_len)."""
    res = subprocess.run(
        cmd,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT if capture_both else subprocess.DEVNULL,
        cwd=cwd,
        env=env,
        check=False,
    )
    return res.returncode, len(res.stdout)


def check_tool_ready(tool_cfg: dict) -> tuple[bool, str]:
    req_bin = tool_cfg.get("requires_bin")
    if req_bin and not shutil.which(req_bin):
        return False, f"binary `{req_bin}` not found in PATH"
    preflight = tool_cfg.get("preflight")
    if preflight:
        res = subprocess.run(preflight, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)
        if res.returncode != 0:
            return False, f"preflight failed (`{' '.join(preflight)}`)"
    return True, "ok"


def load_agent_eval(path: Path = AGENT_EVAL_JSON_PATH) -> list[dict]:
    if not path.is_file():
        return []
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
        return list(data.get("results", []))
    except Exception:
        return []


def render_root_agent_eval(eval_tasks: list[dict]) -> str:
    if not eval_tasks:
        return ""
    modes = ("raw", "rtk", "tkr")
    agg: dict[str, dict[str, int]] = {}
    for m in modes:
        runs = [t["modes"][m] for t in eval_tasks if m in t.get("modes", {})]
        if not runs:
            continue
        agg[m] = {
            "tokens": sum(r.get("total_tokens", 0) for r in runs),
            "turns": sum(r.get("turns", 0) for r in runs),
            "shell": sum(r.get("shell_call_count", 0) for r in runs),
            "rep": sum(r.get("repeated_shell_calls", 0) for r in runs),
            "fail": sum(r.get("failed_shell_calls", 0) for r in runs),
            "spills": sum(r.get("harness_spills", 0) for r in runs),
            "facts_ok": sum(r.get("facts_passed", 0) for r in runs),
            "facts_tot": sum(r.get("facts_total", 0) for r in runs),
        }
    if "raw" not in agg or "tkr" not in agg:
        return ""

    raw_tok = agg["raw"]["tokens"]
    tkr_tok = agg["tkr"]["tokens"]
    tkr_vs_raw = pct_cut_float(raw_tok, tkr_tok)
    headline = f"**`tkr` saved {tkr_vs_raw} total API tokens vs `raw`** ({tkr_tok:,} vs {raw_tok:,})"
    if "rtk" in agg:
        rtk_tok = agg["rtk"]["tokens"]
        headline += f" and used **{pct_cut_float(rtk_tok, tkr_tok)} fewer than `rtk`** ({rtk_tok:,})"

    rows = []
    for m in modes:
        if m not in agg:
            continue
        a = agg[m]
        delta = "baseline" if m == "raw" else f"**{pct_cut_float(raw_tok, a['tokens'])}**"
        acc = f"{a['facts_ok']}/{a['facts_tot']}" if a["facts_tot"] else "—"
        rows.append(
            f"| `{m}` | {a['tokens']:,} ({delta}) | {a['turns']} | {a['shell']} | {a['rep']} | {a['fail']} | {a['spills']} | {acc} |"
        )

    return "\n".join(
        [
            f"## Full AI Agent Run ({len(eval_tasks)} tasks, Gemini API)",
            "",
            headline + f" — **{agg['tkr']['rep']} repeated calls, {agg['tkr']['spills']} cut-off outputs**.",
            "",
            "| Mode | Total API Tokens (vs `raw`) | Turns | Commands | Repeated | Failed | Cut-off Outputs | Accuracy |",
            "| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
            *rows,
            "",
            "See every command and reply in [`reports/agent_eval.md`](./reports/agent_eval.md).",
            "",
            "---",
            "",
        ]
    )


def render_tool_agent_eval(tool_id: str, eval_tasks: list[dict]) -> str:
    matched = [t for t in eval_tasks if t.get("tool_group") == tool_id]
    if not matched:
        return ""
    lines = ["---", "", "## Full AI Agent Run (Gemini API)", ""]
    for t in matched:
        modes = t.get("modes", {})
        if "raw" not in modes or "tkr" not in modes:
            continue
        raw_tok = modes["raw"]["total_tokens"]
        lines.extend(
            [
                f"### {t['title']} (`{t['id']}`)",
                "",
                "| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |",
                "| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
            ]
        )
        for m in ("raw", "rtk", "tkr"):
            if m not in modes:
                continue
            r = modes[m]
            delta = "baseline" if m == "raw" else f"**{pct_cut_float(raw_tok, r['total_tokens'])}**"
            acc = f"{r.get('facts_passed', 0)}/{r.get('facts_total', 0)}" if r.get("facts_total") else "—"
            lines.append(
                f"| `{m}` | {r['total_tokens']:,} ({delta}) | {r['turns']} | {r['repeated_shell_calls']} | {r['failed_shell_calls']} | {r.get('harness_spills', 0)} | {r['iso_cut_pct']}% | {acc} |"
            )
        lines.append("")
    lines.append("Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).")
    return "\n".join(lines)


def render_tool_report(
    tool_result: dict,
    template: str,
    env_line: str,
    date_str: str,
    eval_tasks: list[dict] | None = None,
) -> str:
    rows = []
    for t in tool_result["targets"]:
        raw_b = t["raw_bytes"]
        tkr_b = t["tkr_bytes"]
        tkr_cell = f"{tkr_b:,} B (**{pct_cut(raw_b, tkr_b)}%**)"

        if t["rtk_bytes"] is None:
            rtk_cell = "—"
        elif t["rtk_exit"] != 0 and t["rtk_bytes"] == 0:
            rtk_cell = f"0 B *(exit {t['rtk_exit']})*"
        else:
            rtk_b = t["rtk_bytes"]
            rtk_cell = f"{rtk_b:,} B ({pct_cut(raw_b, rtk_b)}%)"

        rows.append(
            f"| `{t['category']}` | `{t['cmd_display']}` | {fmt_bytes_tok(raw_b)} | {rtk_cell} | {tkr_cell} |"
        )

    totals = compute_totals(tool_result["targets"])
    total_lines = [
        f"- **All {totals['count']} targets**: Raw {fmt_bytes_tok(totals['raw'])} → `tkr` {fmt_bytes_tok(totals['tkr'])} (**{pct_cut_float(totals['raw'], totals['tkr'])}**)"
    ]
    if totals["has_rtk"]:
        total_lines[0] += f" | `rtk` {fmt_bytes_tok(totals['rtk'])} ({pct_cut_float(totals['raw'], totals['rtk'])})"
    if totals["ok_count"] != totals["count"]:
        total_lines.append(
            f"- **Targets where both succeeded ({totals['ok_count']})**: Raw {fmt_bytes_tok(totals['ok_raw'])} → `tkr` {fmt_bytes_tok(totals['ok_tkr'])} (**{pct_cut_float(totals['ok_raw'], totals['ok_tkr'])}**) | `rtk` {fmt_bytes_tok(totals['ok_rtk'])} ({pct_cut_float(totals['ok_raw'], totals['ok_rtk'])})"
        )

    notes_md = "\n".join(f"- {n}" for n in tool_result.get("notes", [])) or "- None."

    return (
        template.replace("{{TITLE}}", tool_result["title"])
        .replace("{{DATE}}", date_str)
        .replace("{{ENV}}", env_line)
        .replace("{{TABLE_ROWS}}", "\n".join(rows))
        .replace("{{TOTALS}}", "\n".join(total_lines))
        .replace("{{TOOL_AGENT_EVAL}}", render_tool_agent_eval(tool_result["id"], eval_tasks or []))
        .replace("{{NOTES}}", notes_md)
    )


def compute_totals(targets: list[dict]) -> dict:
    raw = sum(t["raw_bytes"] for t in targets)
    tkr = sum(t["tkr_bytes"] for t in targets)
    has_rtk = any(t["rtk_bytes"] is not None for t in targets)
    rtk = sum(t["rtk_bytes"] or 0 for t in targets)

    both_ok = [t for t in targets if t["rtk_bytes"] is not None and not (t["rtk_exit"] != 0 and t["rtk_bytes"] == 0)]
    return {
        "count": len(targets),
        "raw": raw,
        "tkr": tkr,
        "rtk": rtk,
        "has_rtk": has_rtk,
        "ok_count": len(both_ok),
        "ok_raw": sum(t["raw_bytes"] for t in both_ok),
        "ok_tkr": sum(t["tkr_bytes"] for t in both_ok),
        "ok_rtk": sum(t["rtk_bytes"] or 0 for t in both_ok),
    }


def render_root_report(
    all_results: list[dict],
    template: str,
    env_line: str,
    date_str: str,
    eval_tasks: list[dict] | None = None,
) -> str:
    summary_rows = []
    report_links = []
    all_targets = []

    for res in all_results:
        targets = res["targets"]
        all_targets.extend(targets)
        tot = compute_totals(targets)
        rtk_col = (
            f"{tot['rtk']:,} B ({pct_cut_float(tot['raw'], tot['rtk'])})"
            if tot["has_rtk"]
            else "—"
        )
        tkr_col = f"{tot['tkr']:,} B (**{pct_cut_float(tot['raw'], tot['tkr'])}**)"
        rel_path = res["report_path"]
        summary_rows.append(
            f"| `{res['id']}` | {tot['count']} | {fmt_bytes_tok(tot['raw'])} | {rtk_col} | {tkr_col} | [`{rel_path}`](./{rel_path}) |"
        )
        report_links.append(f"- [{res['title']}](./{rel_path}) — {tot['count']} targets, **{pct_cut_float(tot['raw'], tot['tkr'])}** saved")

    overall = compute_totals(all_targets)
    overall_lines = [
        f"**Combined ({overall['count']} targets):** Raw {fmt_bytes_tok(overall['raw'])} → `tkr` {fmt_bytes_tok(overall['tkr'])} (**{pct_cut_float(overall['raw'], overall['tkr'])}**)"
    ]
    if overall["has_rtk"]:
        overall_lines[0] += f" | `rtk` {fmt_bytes_tok(overall['rtk'])} ({pct_cut_float(overall['raw'], overall['rtk'])})"
    if overall["ok_count"] != overall["count"] and overall["ok_count"] > 0:
        overall_lines.append(
            f"\n**Where both `rtk` and `tkr` succeeded ({overall['ok_count']} targets):** Raw {fmt_bytes_tok(overall['ok_raw'])} → `tkr` {fmt_bytes_tok(overall['ok_tkr'])} (**{pct_cut_float(overall['ok_raw'], overall['ok_tkr'])}**) | `rtk` {fmt_bytes_tok(overall['ok_rtk'])} ({pct_cut_float(overall['ok_raw'], overall['ok_rtk'])})"
        )

    return (
        template.replace("{{DATE}}", date_str)
        .replace("{{ENV}}", env_line)
        .replace("{{AGENT_EVAL_SECTION}}", render_root_agent_eval(eval_tasks or []))
        .replace("{{TOTAL_TARGETS}}", str(overall["count"]))
        .replace("{{SUMMARY_ROWS}}", "\n".join(summary_rows))
        .replace("{{OVERALL_TOTAL}}", "\n".join(overall_lines))
        .replace("{{REPORT_LINKS}}", "\n".join(report_links))
    )


def write_json_atomic(path: Path, payload: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    tmp.replace(path)


def load_existing_results(results_dir: Path, cache_path: Path) -> tuple[dict[str, dict], str, str]:
    """Loads per-tool JSON files from results_dir, falling back to legacy cache_path."""
    by_id: dict[str, dict] = {}
    env_line = ""
    date_str = ""

    if results_dir.is_dir():
        for p in sorted(results_dir.glob("*.json")):
            try:
                data = json.loads(p.read_text(encoding="utf-8"))
                if "id" in data and "targets" in data:
                    by_id[data["id"]] = data
                    date_str = max(date_str, data.get("date", ""))
                    if not env_line and data.get("env"):
                        env_line = data["env"]
            except Exception:
                continue

    if not by_id and cache_path.exists():
        try:
            payload = json.loads(cache_path.read_text(encoding="utf-8"))
            env_line = payload.get("env", env_line)
            date_str = payload.get("date", date_str)
            for r in payload.get("results", []):
                if "id" in r and "targets" in r:
                    by_id[r["id"]] = r
        except Exception:
            pass

    return by_id, env_line, date_str


def main() -> int:
    parser = argparse.ArgumentParser(description="Run tokrim benchmarks and generate Markdown reports.")
    parser.add_argument("--tool", action="append", help="Tool id to run (repeatable, e.g. --tool gh)")
    parser.add_argument("--tkr", help="Path to tkr binary")
    parser.add_argument("--rtk", help="Path to rtk binary (optional)")
    parser.add_argument("--results-dir", default=str(RESULTS_DIR), help="Per-tool JSON results directory")
    parser.add_argument("--cache", default=str(DEFAULT_CACHE_PATH), help="Combined JSON results cache path")
    parser.add_argument(
        "--from-cache",
        "--report-only",
        dest="from_cache",
        action="store_true",
        help="Re-render Markdown reports from stored per-tool JSON (or --cache) without running commands",
    )
    args = parser.parse_args()

    results_dir = Path(args.results_dir)
    cache_path = Path(args.cache)
    config = json.loads(TARGETS_PATH.read_text(encoding="utf-8"))
    tool_template = TOOL_TEMPLATE_PATH.read_text(encoding="utf-8")
    root_template = ROOT_TEMPLATE_PATH.read_text(encoding="utf-8")

    existing_by_id, cached_env, cached_date = load_existing_results(results_dir, cache_path)

    if args.from_cache:
        if not existing_by_id:
            raise SystemExit(f"error: no cached results found in {results_dir} or {cache_path}")
        env_line = cached_env or "unknown"
        date_str = cached_date or dt.date.today().isoformat()
        ordered_ids = [t["id"] for t in config["tools"]]
        results = [existing_by_id[tid] for tid in ordered_ids if tid in existing_by_id]
        for tid, data in existing_by_id.items():
            if tid not in ordered_ids:
                results.append(data)
    else:
        tkr_bin = resolve_tkr(args.tkr)
        rtk_bin = args.rtk or shutil.which("rtk")
        tkr_ver = get_version(tkr_bin)
        rtk_ver = get_version(rtk_bin) if rtk_bin else "not installed"
        env_line = f"{platform.system()} ({platform.machine()}), `{tkr_ver}`, `{rtk_ver}`"
        date_str = dt.date.today().isoformat()

        selected = set(args.tool or [])
        results = []

        for tool_cfg in config["tools"]:
            tid = tool_cfg["id"]
            if selected and tid not in selected:
                if tid in existing_by_id:
                    results.append(existing_by_id[tid])
                continue

            ready, reason = check_tool_ready(tool_cfg)
            if not ready:
                print(f"[skip] {tid}: {reason}", file=sys.stderr)
                if tid in existing_by_id:
                    results.append(existing_by_id[tid])
                continue

            print(f"[bench] {tid} ({len(tool_cfg['targets'])} targets)...", file=sys.stderr)
            measured = []
            for t in tool_cfg["targets"]:
                cmd = t["cmd"]
                cap_both = bool(t.get("capture_both", False))
                t_cwd = t.get("cwd") or tool_cfg.get("cwd")
                t_env = None
                if tool_cfg.get("path_prepend"):
                    t_env = dict(os.environ)
                    t_env["PATH"] = f"{tool_cfg['path_prepend']}{os.pathsep}{t_env.get('PATH', '')}"
                _, raw_b = run_capture(cmd, capture_both=cap_both, cwd=t_cwd, env=t_env)
                _, tkr_b = run_capture([tkr_bin, *cmd], capture_both=cap_both, cwd=t_cwd, env=t_env)
                if rtk_bin:
                    rtk_exit, rtk_b = run_capture([rtk_bin, *cmd], capture_both=cap_both, cwd=t_cwd, env=t_env)
                else:
                    rtk_exit, rtk_b = 0, None
                print(
                    f"  {t['name']:<24} raw={raw_b:>8,} B  rtk={str(rtk_b) if rtk_b is not None else '-':>8}  tkr={tkr_b:>8,} B ({pct_cut(raw_b, tkr_b)}%)",
                    file=sys.stderr,
                )
                measured.append(
                    {
                        "category": t["category"],
                        "name": t["name"],
                        "cmd_display": cmd_str(cmd),
                        "raw_bytes": raw_b,
                        "rtk_bytes": rtk_b,
                        "rtk_exit": rtk_exit,
                        "tkr_bytes": tkr_b,
                    }
                )
            tool_res = {
                "id": tid,
                "title": tool_cfg["title"],
                "report_path": tool_cfg["report_path"],
                "date": date_str,
                "env": env_line,
                "notes": tool_cfg.get("notes", []),
                "targets": measured,
            }
            write_json_atomic(results_dir / f"{tid}.json", tool_res)
            results.append(tool_res)

        write_json_atomic(cache_path, {"date": date_str, "env": env_line, "results": results})

    eval_tasks = load_agent_eval()
    for res in results:
        out_path = ROOT / res["report_path"]
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(
            render_tool_report(
                res,
                tool_template,
                res.get("env", env_line),
                res.get("date", date_str),
                eval_tasks=eval_tasks,
            ),
            encoding="utf-8",
        )
        print(f"[wrote] {res['report_path']}")

    # Always regenerate REPORT.md from all stored tool results so selective runs never leave it stale.
    (ROOT / "REPORT.md").write_text(
        render_root_report(results, root_template, env_line, date_str, eval_tasks=eval_tasks),
        encoding="utf-8",
    )
    print("[wrote] REPORT.md")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
