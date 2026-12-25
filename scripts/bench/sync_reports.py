#!/usr/bin/env python3
"""Deterministic Markdown marker-block syncer for tokrim benchmarks.

Reads committed JSON results from `scripts/bench/results/` (and optional
`scripts/bench/results/agent_eval/` or `target/agent_eval_results.json`) and
updates only explicitly marked HTML comment blocks in `REPORT.md` and `README.md`.

Zero network calls. Zero LLM calls. Pure Python stdlib.

Usage:
    python3 scripts/bench/sync_reports.py          # update files in place
    python3 scripts/bench/sync_reports.py --check  # exit 1 if any block is stale
"""

from __future__ import annotations

import argparse
import json
import math
import os
import sys
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
BENCH_RESULTS_DIR = ROOT / "scripts" / "bench" / "results"
AGENT_EVAL_RESULTS_DIR = BENCH_RESULTS_DIR / "agent_eval"
LEGACY_AGENT_EVAL_JSON = ROOT / "target" / "agent_eval_results.json"
REPORT_MD = ROOT / "REPORT.md"
README_MD = ROOT / "README.md"

TOOL_ORDER = [
    ("gh", "GitHub CLI (`gh`) Benchmark Report"),
    ("curl_wget", "HTTP (`curl` & `wget`) Benchmark Report"),
    ("kubectl", "Kubernetes (`kubectl`) Benchmark Report"),
    ("glab", "GitLab CLI (`glab`) Benchmark Report"),
    ("docker", "Docker CLI (`docker`) Benchmark Report"),
    ("git", "Git CLI (`git`) Benchmark Report"),
    ("pytest", "Pytest (`pytest`) Benchmark Report"),
    ("cargo", "Cargo (`cargo`) Benchmark Report"),
    ("jstest", "JS/TS Test Runners (`bun test` & `node --test`) Benchmark Report"),
    ("jsdiag", "JS/TS Diagnostics (`tsc`, `eslint`, `biome`, `prettier`) Benchmark Report"),
    ("jspkg", "JS/TS Runners, Package Ops & Bundlers Benchmark Report"),
    ("go", "Go (`go test`, `go vet`, `go build`) Benchmark Report"),
    ("pytool", "Python Lint & Env (`ruff`, `mypy`, `pip`, `uv`) Benchmark Report"),
    ("cpp", "C/C++ Build & Test (`ninja`, `ctest`) Benchmark Report"),
    ("fs", "Search & Filesystem Utilities (`rg`, `grep`, `find`, `ls`, `tree`) Benchmark Report"),
]


def est_tokens(byte_count: int) -> int:
    return math.ceil(byte_count / 4) if byte_count > 0 else 0


def pct_str(raw_b: int, new_b: int) -> str:
    if raw_b <= 0:
        return "0.0%"
    return f"{(raw_b - new_b) * 100.0 / raw_b:.1f}%"


def atomic_write(path: Path, content: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(prefix=f".{path.name}.", dir=str(path.parent))
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as f:
            f.write(content)
        os.replace(tmp_name, path)
    except Exception:
        try:
            os.unlink(tmp_name)
        except OSError:
            pass
        raise


def replace_marker_block(text: str, marker: str, body: str) -> tuple[str, bool]:
    """Replaces content between `<!-- BEGIN:marker -->` and `<!-- END:marker -->`.

    Ignores markers that appear inside fenced code blocks (``` or ~~~).
    Returns `(updated_text, found)`.
    """
    begin_tag = f"<!-- BEGIN:{marker} -->"
    end_tag = f"<!-- END:{marker} -->"
    lines = text.splitlines(keepends=True)
    in_fence = False
    fence_char = ""
    start_idx: int | None = None
    end_idx: int | None = None

    for idx, line in enumerate(lines):
        stripped = line.lstrip()
        if stripped.startswith("```") or stripped.startswith("~~~"):
            ch = stripped[0]
            if not in_fence:
                in_fence = True
                fence_char = ch
            elif ch == fence_char:
                in_fence = False
                fence_char = ""
            continue
        if in_fence:
            continue
        if stripped.strip() == begin_tag and start_idx is None:
            start_idx = idx
        elif stripped.strip() == end_tag and start_idx is not None:
            end_idx = idx
            break

    if start_idx is None or end_idx is None:
        return text, False

    body_norm = body.rstrip("\n") + "\n"
    new_lines = lines[: start_idx + 1] + [body_norm] + lines[end_idx:]
    return "".join(new_lines), True


def load_bench_results(results_dir: Path = BENCH_RESULTS_DIR) -> list[dict[str, Any]]:
    by_id: dict[str, dict[str, Any]] = {}
    if not results_dir.is_dir():
        return []
    for path in sorted(results_dir.glob("*.json")):
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except Exception:
            continue
        if not isinstance(data, dict) or "id" not in data:
            continue
        tool_id = data["id"]
        by_id[tool_id] = data

    ordered: list[dict[str, Any]] = []
    seen: set[str] = set()
    for tool_id, _ in TOOL_ORDER:
        if tool_id in by_id:
            ordered.append(by_id[tool_id])
            seen.add(tool_id)
    for tool_id in sorted(by_id):
        if tool_id not in seen:
            ordered.append(by_id[tool_id])
    return ordered


def _tool_totals(data: dict[str, Any]) -> tuple[int, int, int, int, int, int, int, int]:
    """Returns (targets, raw_b, rtk_b, tkr_b, both_targets, both_raw, both_rtk, both_tkr)."""
    items = data.get("targets") or data.get("cases") or []
    raw_b = rtk_b = tkr_b = 0
    both_n = both_raw = both_rtk = both_tkr = 0
    for c in items:
        r = int(c.get("raw_bytes", 0))
        k = int(c.get("rtk_bytes", 0))
        t = int(c.get("tkr_bytes", 0))
        raw_b += r
        tkr_b += t
        if c.get("rtk_bytes") is not None:
            rtk_b += k
            failed_empty = c.get("rtk_exit", 0) != 0 and k == 0
            if not failed_empty:
                both_n += 1
                both_raw += r
                both_rtk += k
                both_tkr += t
    return len(items), raw_b, rtk_b, tkr_b, both_n, both_raw, both_rtk, both_tkr


def render_bench_table(tools: list[dict[str, Any]]) -> str:
    if not tools:
        return "_No benchmark JSON results found._"
    lines = [
        "| Tool | Commands | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** | Report |",
        "| :--- | ---: | ---: | ---: | ---: | :--- |",
    ]
    tot_n = tot_raw = tot_rtk = tot_tkr = 0
    tot_bn = tot_br = tot_bk = tot_bt = 0
    for data in tools:
        tid = data["id"]
        n, raw_b, rtk_b, tkr_b, bn, br, bk, bt = _tool_totals(data)
        tot_n += n
        tot_raw += raw_b
        tot_rtk += rtk_b
        tot_tkr += tkr_b
        tot_bn += bn
        tot_br += br
        tot_bk += bk
        tot_bt += bt
        lines.append(
            f"| `{tid}` | {n} | {raw_b:,} B (~{est_tokens(raw_b):,} tok) "
            f"| {rtk_b:,} B ({pct_str(raw_b, rtk_b)}) "
            f"| {tkr_b:,} B (**{pct_str(raw_b, tkr_b)}**) "
            f"| [`reports/{tid}.md`](./reports/{tid}.md) |"
        )

    lines.append("")
    lines.append(
        f"**Combined ({tot_n} targets):** Raw {tot_raw:,} B (~{est_tokens(tot_raw):,} tok) "
        f"→ `tkr` {tot_tkr:,} B (~{est_tokens(tot_tkr):,} tok) (**{pct_str(tot_raw, tot_tkr)}**) "
        f"| `rtk` {tot_rtk:,} B (~{est_tokens(tot_rtk):,} tok) ({pct_str(tot_raw, tot_rtk)})"
    )
    if tot_bn > 0:
        lines.append("")
        lines.append(
            f"**Where both `rtk` and `tkr` succeeded ({tot_bn} targets):** "
            f"Raw {tot_br:,} B (~{est_tokens(tot_br):,} tok) "
            f"→ `tkr` {tot_bt:,} B (~{est_tokens(tot_bt):,} tok) (**{pct_str(tot_br, tot_bt)}**) "
            f"| `rtk` {tot_bk:,} B (~{est_tokens(tot_bk):,} tok) ({pct_str(tot_br, tot_bk)})"
        )
    return "\n".join(lines)


def render_tool_links(tools: list[dict[str, Any]]) -> str:
    label_map = dict(TOOL_ORDER)
    lines = []
    for data in tools:
        tid = data["id"]
        n, raw_b, _, tkr_b, *_ = _tool_totals(data)
        label = label_map.get(tid, f"`{tid}` Benchmark Report")
        lines.append(
            f"- [{label}](./reports/{tid}.md) — {n} targets, **{pct_str(raw_b, tkr_b)}** saved"
        )
    return "\n".join(lines)


def load_agent_eval_results() -> list[dict[str, Any]]:
    by_id: dict[str, dict[str, Any]] = {}
    if LEGACY_AGENT_EVAL_JSON.is_file():
        try:
            data = json.loads(LEGACY_AGENT_EVAL_JSON.read_text(encoding="utf-8"))
            for item in data.get("results", []):
                by_id[item["id"]] = item
        except Exception:
            pass
    if AGENT_EVAL_RESULTS_DIR.is_dir():
        for path in sorted(AGENT_EVAL_RESULTS_DIR.glob("*.json")):
            try:
                data = json.loads(path.read_text(encoding="utf-8"))
                for item in data.get("results", []):
                    by_id[item["id"]] = item
            except Exception:
                continue
    return list(by_id.values())


def render_agent_eval_table(eval_tasks: list[dict[str, Any]]) -> str:
    if not eval_tasks:
        return "_No agent_eval results found. Run `make eval` to generate them._"
    modes = ("raw", "rtk", "tkr")
    agg: dict[str, dict[str, int]] = {}
    for m in modes:
        runs = [t["modes"][m] for t in eval_tasks if m in t.get("modes", {})]
        agg[m] = {
            "tokens": sum(int(r.get("total_tokens", 0)) for r in runs),
            "turns": sum(int(r.get("turns", 0)) for r in runs),
            "cmds": sum(int(r.get("shell_call_count", 0)) for r in runs),
            "rep": sum(int(r.get("repeated_shell_calls", 0)) for r in runs),
            "fail": sum(int(r.get("failed_shell_calls", 0)) for r in runs),
            "spills": sum(int(r.get("harness_spills", 0)) for r in runs),
            "facts_passed": sum(int(r.get("facts_passed", 0)) for r in runs),
            "facts_tot": sum(int(r.get("facts_total", 0)) for r in runs),
            "iso_raw": sum(int(r.get("iso_raw_bytes", 0)) for r in runs),
            "iso_out": sum(int(r.get("iso_out_bytes", 0)) for r in runs),
        }
    raw_tok = agg["raw"]["tokens"]
    rtk_tok = agg["rtk"]["tokens"]
    tkr_tok = agg["tkr"]["tokens"]

    def pct_saved(base: int, val: int) -> str:
        if base <= 0:
            return "0.0%"
        return f"{(base - val) * 100.0 / base:.1f}%"

    lines = [
        f"## Full AI Agent Run ({len(eval_tasks)} tasks, Gemini API)",
        "",
        f"**`tkr` saved {pct_saved(raw_tok, tkr_tok)} total API tokens vs `raw`** ({tkr_tok:,} vs {raw_tok:,}) "
        f"and used **{pct_saved(rtk_tok, tkr_tok)} fewer than `rtk`** ({rtk_tok:,}) — "
        f"**{pct_saved(agg['tkr']['iso_raw'], agg['tkr']['iso_out'])} raw output cut**, "
        f"**{agg['tkr']['rep']} repeated calls, {agg['tkr']['spills']} cut-off outputs**.",
        "",
        "| Mode | Total API Tokens (vs `raw`) | Output Cut | Turns | Commands | Repeated | Failed | Cut-off | Accuracy |",
        "| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    for m in modes:
        a = agg[m]
        vs = "baseline" if m == "raw" else f"**{pct_saved(raw_tok, a['tokens'])}**"
        out_cut = (
            "0.0% (baseline)"
            if m == "raw"
            else f"**{pct_saved(a['iso_raw'], a['iso_out'])}** ({a['iso_out']:,} B)"
        )
        acc = f"{a['facts_passed']}/{a['facts_tot']}" if a["facts_tot"] else "n/a"
        lines.append(
            f"| `{m}` | {a['tokens']:,} ({vs}) | {out_cut} | {a['turns']} | {a['cmds']} | {a['rep']} | {a['fail']} | {a['spills']} | {acc} |"
        )
    lines.append("")
    lines.append(
        "**Explore:** [Full agent trace (`reports/agent_eval.md`)](./reports/agent_eval.md) · "
        "[Per-tool reports below](#browse-by-tool) · [Back to `README.md`](./README.md)"
    )
    return "\n".join(lines)


def sync_file(path: Path, updates: dict[str, str], check_only: bool) -> list[str]:
    if not path.is_file():
        return []
    original = path.read_text(encoding="utf-8")
    updated = original
    touched = False
    for marker, body in updates.items():
        next_text, found = replace_marker_block(updated, marker, body)
        if found:
            updated = next_text
            touched = True
    if not touched or updated == original:
        return []
    if check_only:
        return [str(path.relative_to(ROOT))]
    atomic_write(path, updated)
    return [str(path.relative_to(ROOT))]


def render_readme_agent_eval(eval_tasks: list[dict[str, Any]]) -> str:
    if not eval_tasks:
        return "_No agent_eval results found. Run `make eval` to generate them._"
    modes = ("raw", "rtk", "tkr")
    agg: dict[str, dict[str, int]] = {}
    for m in modes:
        runs = [t["modes"][m] for t in eval_tasks if m in t.get("modes", {})]
        agg[m] = {
            "tokens": sum(int(r.get("total_tokens", 0)) for r in runs),
            "rep": sum(int(r.get("repeated_shell_calls", 0)) for r in runs),
            "spills": sum(int(r.get("harness_spills", 0)) for r in runs),
            "facts_passed": sum(int(r.get("facts_passed", 0)) for r in runs),
            "facts_total": sum(int(r.get("facts_total", 0)) for r in runs),
            "iso_raw": sum(int(r.get("iso_raw_bytes", 0)) for r in runs),
            "iso_out": sum(int(r.get("iso_out_bytes", 0)) for r in runs),
        }
    raw_tok = agg["raw"]["tokens"]
    rtk_tok = agg["rtk"]["tokens"]
    tkr_tok = agg["tkr"]["tokens"]

    def vs_raw(val: int) -> str:
        if raw_tok <= 0:
            return "0.0%"
        diff = (raw_tok - val) * 100.0 / raw_tok
        return f"{diff:.1f}% saved" if diff >= 0 else f"{abs(diff):.1f}% worse"

    def fewer_pct(base: int, val: int) -> str:
        if base <= 0:
            return "0.0%"
        return f"{(base - val) * 100.0 / base:.1f}%"

    def out_cut(a: dict[str, int]) -> str:
        return fewer_pct(a["iso_raw"], a["iso_out"])

    def acc_str(a: dict[str, int]) -> str:
        return f"{a['facts_passed']}/{a['facts_total']}" if a["facts_total"] else "n/a"

    lines = [
        f"| {len(eval_tasks)} real coding tasks (Gemini API) | Total API Tokens | Output Cut | Cut-off Outputs | Repeated Calls | Accuracy |",
        "| :--- | ---: | ---: | ---: | ---: | ---: |",
        f"| `raw` (no tool) | {raw_tok:,} (baseline) | 0.0% | {agg['raw']['spills']} | {agg['raw']['rep']} | {acc_str(agg['raw'])} |",
        f"| `rtk` | {rtk_tok:,} ({vs_raw(rtk_tok)}) | {out_cut(agg['rtk'])} | {agg['rtk']['spills']} | {agg['rtk']['rep']} | {acc_str(agg['rtk'])} |",
        f"| **`tkr`** | **{tkr_tok:,} ({vs_raw(tkr_tok)})** | **{out_cut(agg['tkr'])}** | **{agg['tkr']['spills']}** | **{agg['tkr']['rep']}** | **{acc_str(agg['tkr'])}** |",
        "",
        f"- **{fewer_pct(rtk_tok, tkr_tok)} fewer total API tokens than `rtk`** on the same {len(eval_tasks)} tasks, with **{out_cut(agg['tkr'])} raw output cut** and {agg['tkr']['spills']} cut-off outputs. [See full `REPORT.md`](./REPORT.md) · [full agent trace (`reports/agent_eval.md`)](./reports/agent_eval.md).",
    ]
    return "\n".join(lines)


def render_readme_bench_table(tools: list[dict[str, Any]]) -> str:
    if not tools:
        return "_No benchmark JSON results found._"
    tot_n = tot_raw = tot_rtk = tot_tkr = 0
    rows = []
    for data in tools:
        tid = data["id"]
        n, raw_b, rtk_b, tkr_b, *_ = _tool_totals(data)
        tot_n += n
        tot_raw += raw_b
        tot_rtk += rtk_b
        tot_tkr += tkr_b
        raw_kb = f"{round(raw_b / 1024):,} KB" if raw_b >= 1024 else f"{raw_b:,} B"
        rows.append(
            f"| **`{tid}`** | {n} | {raw_kb} | {pct_str(raw_b, rtk_b)} | **{pct_str(raw_b, tkr_b)}** | [reports/{tid}.md](./reports/{tid}.md) |"
        )
    tot_kb = f"{round(tot_raw / 1024):,} KB" if tot_raw >= 1024 else f"{tot_raw:,} B"
    lines = [
        "<details>",
        f"<summary>Full {tot_n}-command benchmark table ({pct_str(tot_raw, tot_tkr)} combined cut vs {pct_str(tot_raw, tot_rtk)} <code>rtk</code>)</summary>",
        "",
        "| Tool | Commands | Raw Size | `rtk` Cut | **`tkr` Cut** | Report |",
        "| :--- | ---: | ---: | ---: | ---: | :--- |",
        *rows,
        f"| **Combined** | **{tot_n}** | **{tot_kb}** | **{pct_str(tot_raw, tot_rtk)}** | **{pct_str(tot_raw, tot_tkr)}** | [REPORT.md](./REPORT.md) |",
        "",
        "Every report records the exact `tkr`/`rtk` version measured. You can reproduce these numbers with `make bench` or run your own agent comparison with `make eval` (see [`.agents/skills/bench-sync/SKILL.md`](./.agents/skills/bench-sync/SKILL.md) and [`reports/agents/`](./reports/agents/README.md)).",
        "",
        "</details>",
    ]
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description="Sync modular Markdown benchmark marker blocks.")
    parser.add_argument(
        "--check",
        action="store_true",
        help="Verify blocks are up to date without writing files (exits 1 if stale).",
    )
    args = parser.parse_args()

    tools = load_bench_results()
    eval_tasks = load_agent_eval_results()
    report_updates = {
        "TKR_BENCH_TABLE": render_bench_table(tools),
        "TKR_TOOL_LINKS": render_tool_links(tools),
    }
    readme_updates = {
        "TKR_README_BENCH_TABLE": render_readme_bench_table(tools),
    }
    if eval_tasks:
        report_updates["TKR_AGENT_EVAL_TABLE"] = render_agent_eval_table(eval_tasks)
        readme_updates["TKR_README_AGENT_EVAL"] = render_readme_agent_eval(eval_tasks)

    changed: list[str] = []
    changed.extend(sync_file(REPORT_MD, report_updates, args.check))
    changed.extend(sync_file(README_MD, readme_updates, args.check))

    if args.check:
        if changed:
            print("Stale generated benchmark blocks in:")
            for item in changed:
                print(f"  - {item}")
            print("Run `python3 scripts/bench/sync_reports.py` (or `make sync-reports`) to update.")
            return 1
        print("All benchmark marker blocks are up to date.")
        return 0

    if changed:
        print("Updated:")
        for item in changed:
            print(f"  - {item}")
    else:
        print("All benchmark marker blocks were already up to date.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
