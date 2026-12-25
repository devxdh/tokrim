#!/usr/bin/env python3
"""Deterministic Markdown marker-block syncer for tokrim benchmarks.

Reads committed JSON results from `scripts/bench/results/` across all four
benchmark families:
  1. Unconstrained prompt-only vs tkr eval (`results/prompt_eval/results.json`)
  2. Multi-turn raw vs rtk vs tkr agent eval (`results/agent_eval/*.json`)
  3. CoACT Next-Action Preservation gate (`results/nap/nap_eval.json`)
  4. 83-command deterministic CLI output cuts (`results/*.json`)

Updates only explicitly marked HTML comment blocks in `REPORT.md` and `README.md`.
Fail-closed: exits 1 if any expected marker block is missing or stale.

Zero network calls. Zero LLM calls. Pure Python stdlib.

Usage:
    python3 scripts/bench/sync_reports.py          # update files in place
    python3 scripts/bench/sync_reports.py --check  # exit 1 if stale or missing markers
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

BENCH_DIR = Path(__file__).resolve().parent
if str(BENCH_DIR) not in sys.path:
    sys.path.insert(0, str(BENCH_DIR))

import stats_math  # noqa: E402

ROOT = BENCH_DIR.parent.parent
BENCH_RESULTS_DIR = ROOT / "scripts" / "bench" / "results"
AGENT_EVAL_RESULTS_DIR = BENCH_RESULTS_DIR / "agent_eval"
PROMPT_EVAL_JSON = BENCH_RESULTS_DIR / "prompt_eval" / "results.json"
NAP_EVAL_JSON = BENCH_RESULTS_DIR / "nap" / "nap_eval.json"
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


def signed_pct_saved(base: float, val: float) -> str:
    if base <= 0:
        return "0.0%"
    diff = (base - val) * 100.0 / base
    return f"{diff:+.1f}%"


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


def load_agent_eval_results(
    results_dir: Path = AGENT_EVAL_RESULTS_DIR,
    legacy_path: Path = LEGACY_AGENT_EVAL_JSON,
) -> list[dict[str, Any]]:
    by_id: dict[str, dict[str, Any]] = {}
    if legacy_path.is_file():
        try:
            data = json.loads(legacy_path.read_text(encoding="utf-8"))
            for item in data.get("results", []):
                by_id[item["id"]] = item
        except Exception:
            pass
    if results_dir.is_dir():
        for path in sorted(results_dir.glob("*.json")):
            try:
                data = json.loads(path.read_text(encoding="utf-8"))
                for item in data.get("results", []):
                    by_id[item["id"]] = item
            except Exception:
                continue
    return list(by_id.values())


def load_prompt_eval_results(path: Path = PROMPT_EVAL_JSON) -> dict[str, Any] | None:
    if not path.is_file():
        return None
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except Exception:
        return None
    return data if isinstance(data, dict) and data.get("tasks") else None


def load_nap_eval_results(path: Path = NAP_EVAL_JSON) -> dict[str, Any] | None:
    if not path.is_file():
        return None
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except Exception:
        return None
    return data if isinstance(data, dict) and data.get("cases") else None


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


def _prompt_eval_stats(prompt_eval: dict[str, Any]) -> dict[str, Any]:
    tasks = prompt_eval.get("tasks", [])
    modes = ("raw", "prompt_only", "tkr")
    agg: dict[str, dict[str, Any]] = {}
    for m in modes:
        runs = [t["modes"][m] for t in tasks if m in t.get("modes", {})]
        usds = [float(r.get("sonnet_cached_usd", 0.0)) for r in runs]
        agg[m] = {
            "tokens": sum(int(r.get("total_tokens", 0)) for r in runs),
            "out_tokens": sum(int(r.get("output_tokens", 0)) for r in runs),
            "usd": sum(usds),
            "median_usd": stats_math.median(usds) if usds else 0.0,
            "turns": sum(int(r.get("turns", 0)) for r in runs),
            "fails": sum(int(r.get("failed_shells", 0)) for r in runs),
            "facts_passed": sum(int(r.get("facts_passed", 0)) for r in runs),
            "facts_total": sum(int(r.get("facts_total", 0)) for r in runs),
            "usds": usds,
        }
    raw_usds = agg["raw"]["usds"]
    tkr_usds = agg["tkr"]["usds"]
    w_stat, w_n, w_p = stats_math.wilcoxon_signed_rank(raw_usds, tkr_usds)
    wins = sum(1 for r, t in zip(raw_usds, tkr_usds) if t < r - 1e-9)
    ties = sum(1 for r, t in zip(raw_usds, tkr_usds) if abs(t - r) <= 1e-9)
    losses = len(raw_usds) - wins - ties
    return {
        "tasks_n": len(tasks),
        "runs_per_mode": int(prompt_eval.get("runs_per_mode", 1)),
        "model": str(prompt_eval.get("model", "")),
        "updated": str(prompt_eval.get("updated", "")),
        "agg": agg,
        "wilcoxon_w": w_stat,
        "wilcoxon_n": w_n,
        "wilcoxon_p": w_p,
        "wins": wins,
        "ties": ties,
        "losses": losses,
    }


def _agent_eval_stats(eval_tasks: list[dict[str, Any]]) -> dict[str, Any]:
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
            "facts_total": sum(int(r.get("facts_total", 0)) for r in runs),
            "iso_raw": sum(int(r.get("iso_raw_bytes", 0)) for r in runs),
            "iso_out": sum(int(r.get("iso_out_bytes", 0)) for r in runs),
        }
    return {"tasks_n": len(eval_tasks), "agg": agg}


def _nap_stats(nap_eval: dict[str, Any]) -> dict[str, Any]:
    cases = nap_eval.get("cases", [])
    passed = sum(1 for c in cases if c.get("nap_preserved"))
    raw_b = sum(int(c.get("raw_bytes", 0)) for c in cases)
    tkr_b = sum(int(c.get("tkr_bytes", 0)) for c in cases)
    raw_tok = sum(int(c.get("raw_prompt_tokens", 0)) for c in cases)
    tkr_tok = sum(int(c.get("tkr_prompt_tokens", 0)) for c in cases)
    return {
        "total": len(cases),
        "passed": passed,
        "pct": (passed * 100.0 / len(cases)) if cases else 0.0,
        "raw_bytes": raw_b,
        "tkr_bytes": tkr_b,
        "raw_tokens": raw_tok,
        "tkr_tokens": tkr_tok,
        "model": str(nap_eval.get("model", "")),
        "updated": str(nap_eval.get("updated", "")),
    }


def render_report_overview(
    prompt_eval: dict[str, Any] | None,
    eval_tasks: list[dict[str, Any]],
    nap_eval: dict[str, Any] | None,
    tools: list[dict[str, Any]],
) -> str:
    rows: list[str] = [
        "| Benchmark Suite | Scope | Headline `tkr` Result | Full Details |",
        "| :--- | :--- | :--- | :--- |",
    ]
    if prompt_eval:
        ps = _prompt_eval_stats(prompt_eval)
        a = ps["agg"]
        tok_vs_raw = pct_str(a["raw"]["tokens"], a["tkr"]["tokens"])
        usd_vs_raw = (
            f"{(a['raw']['usd'] - a['tkr']['usd']) * 100.0 / a['raw']['usd']:.1f}%"
            if a["raw"]["usd"] > 0
            else "0.0%"
        )
        usd_vs_prompt = (
            f"{(a['prompt_only']['usd'] - a['tkr']['usd']) * 100.0 / a['prompt_only']['usd']:.1f}%"
            if a["prompt_only"]["usd"] > 0
            else "0.0%"
        )
        rows.append(
            f"| **Unconstrained `raw` vs `prompt_only` vs `tkr`** | {ps['tasks_n']} tasks (`k={ps['runs_per_mode']}`, 0 prompt tax) "
            f"| **{tok_vs_raw}** tokens / **{usd_vs_raw}** est. USD vs `raw`; **{usd_vs_prompt}** est. USD vs `prompt_only` (`p={ps['wilcoxon_p']:.4f}`) "
            f"| [`reports/prompt_vs_tkr.md`](./reports/prompt_vs_tkr.md) |"
        )
    if eval_tasks:
        ae = _agent_eval_stats(eval_tasks)
        a = ae["agg"]
        rows.append(
            f"| **Agent Eval (`raw` vs `rtk` vs `tkr`)** | {ae['tasks_n']} coding tasks (Gemini API) "
            f"| **{pct_str(a['raw']['tokens'], a['tkr']['tokens'])}** vs `raw`, **{pct_str(a['rtk']['tokens'], a['tkr']['tokens'])}** fewer than `rtk`, **{a['tkr']['spills']}** cut-offs "
            f"| [`reports/agent_eval.md`](./reports/agent_eval.md) |"
        )
    if nap_eval:
        ns = _nap_stats(nap_eval)
        rows.append(
            f"| **Next-Action Preservation (CoACT NAP)** | {ns['total']} decision scenarios (`temp=0.0`) "
            f"| **{ns['passed']}/{ns['total']} ({ns['pct']:.1f}%)** exact action match, **{pct_str(ns['raw_tokens'], ns['tkr_tokens'])}** prompt-token cut "
            f"| [`reports/nap_eval.md`](./reports/nap_eval.md) |"
        )
    if tools:
        tot_n = tot_raw = tot_rtk = tot_tkr = 0
        for data in tools:
            n, raw_b, rtk_b, tkr_b, *_ = _tool_totals(data)
            tot_n += n
            tot_raw += raw_b
            tot_rtk += rtk_b
            tot_tkr += tkr_b
        rows.append(
            f"| **Deterministic CLI Output Cuts** | {tot_n} real commands ({len(tools)} tool groups) "
            f"| **{pct_str(tot_raw, tot_tkr)}** combined output cut vs {pct_str(tot_raw, tot_rtk)} `rtk` "
            f"| [Tool breakdown below](#command-output-cuts) |"
        )
    return "\n".join(rows)


def render_prompt_eval_summary(prompt_eval: dict[str, Any] | None) -> str:
    if not prompt_eval:
        return "_No unconstrained prompt_only eval results found. Run `make prompt-eval` to generate them._"
    ps = _prompt_eval_stats(prompt_eval)
    a = ps["agg"]
    raw_tok = a["raw"]["tokens"]
    raw_usd = a["raw"]["usd"]
    pr_tok = a["prompt_only"]["tokens"]
    pr_usd = a["prompt_only"]["usd"]
    tkr_tok = a["tkr"]["tokens"]
    tkr_usd = a["tkr"]["usd"]

    non_neg = ps["wins"] + ps["ties"]
    lines = [
        f"## Unconstrained `raw` vs `prompt_only` vs `tkr` ({ps['tasks_n']} tasks, `k={ps['runs_per_mode']}`)",
        "",
        f"Updated `{ps['updated']}` on `{ps['model']}` — zero pipe/redirect bans, 0 extra prompt tokens for `tkr`, cache-aware Sonnet 4 pricing (`5×` output weight).",
        "",
        f"**`tkr` saved {pct_str(raw_tok, tkr_tok)} tokens / {signed_pct_saved(raw_usd, tkr_usd)} est. USD vs `raw`** "
        f"and **{pct_str(pr_tok, tkr_tok)} tokens / {signed_pct_saved(pr_usd, tkr_usd)} est. USD vs `prompt_only`** "
        f"({non_neg}/{ps['tasks_n']} non-negative: {ps['wins']} wins, {ps['ties']} ties, {ps['losses']} losses; "
        f"Wilcoxon `n={ps['wilcoxon_n']}`, `p={ps['wilcoxon_p']:.4f}`).",
        "",
        "| Mode | Total Tokens | Output Tokens (5×) | Est. Billed USD | Median Task USD | Turns | Failed Shells | Accuracy |",
        "| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    for m in ("raw", "prompt_only", "tkr"):
        r = a[m]
        tok_delta = "baseline" if m == "raw" else signed_pct_saved(raw_tok, r["tokens"])
        usd_delta = "baseline" if m == "raw" else signed_pct_saved(raw_usd, r["usd"])
        label = f"**`{m}`**" if m == "tkr" else f"`{m}`"
        lines.append(
            f"| {label} | {r['tokens']:,} ({tok_delta}) | {r['out_tokens']:,} "
            f"| ${r['usd']:.4f} ({usd_delta}) | ${r['median_usd']:.4f} "
            f"| {r['turns']} | {r['fails']} | {r['facts_passed']}/{r['facts_total']} |"
        )
    lines.append("")
    lines.append(
        "**Explore:** [Full per-task breakdown & shell traces (`reports/prompt_vs_tkr.md`)](./reports/prompt_vs_tkr.md)"
    )
    return "\n".join(lines)


def render_nap_summary(nap_eval: dict[str, Any] | None) -> str:
    if not nap_eval:
        return "_No NAP evaluation results found. Run `make nap` to generate them._"
    ns = _nap_stats(nap_eval)
    lines = [
        f"## Next-Action Preservation Gate (CoACT NAP, {ns['total']} scenarios)",
        "",
        f"Updated `{ns['updated']}` on `{ns['model']}` at `temperature=0.0`.",
        "",
        "| Scenarios | Exact Next-Action Match | Raw Observation Size | `tkr` Size (Cut) | Prompt Tokens (Cut) | Full Report |",
        "| ---: | ---: | ---: | ---: | ---: | :--- |",
        f"| {ns['total']} | **{ns['passed']}/{ns['total']} ({ns['pct']:.1f}%)** "
        f"| {ns['raw_bytes']:,} B | {ns['tkr_bytes']:,} B (**{pct_str(ns['raw_bytes'], ns['tkr_bytes'])}**) "
        f"| {ns['raw_tokens']:,} → {ns['tkr_tokens']:,} (**{pct_str(ns['raw_tokens'], ns['tkr_tokens'])}**) "
        f"| [`reports/nap_eval.md`](./reports/nap_eval.md) |",
    ]
    return "\n".join(lines)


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


def render_agent_eval_table(eval_tasks: list[dict[str, Any]]) -> str:
    if not eval_tasks:
        return "_No agent_eval results found. Run `make eval` to generate them._"
    ae = _agent_eval_stats(eval_tasks)
    agg = ae["agg"]
    raw_tok = agg["raw"]["tokens"]
    rtk_tok = agg["rtk"]["tokens"]
    tkr_tok = agg["tkr"]["tokens"]

    lines = [
        f"## Full AI Agent Run (`raw` vs `rtk` vs `tkr`, {ae['tasks_n']} tasks)",
        "",
        f"**`tkr` saved {pct_str(raw_tok, tkr_tok)} total API tokens vs `raw`** ({tkr_tok:,} vs {raw_tok:,}) "
        f"and used **{pct_str(rtk_tok, tkr_tok)} fewer than `rtk`** ({rtk_tok:,}) — "
        f"**{pct_str(agg['tkr']['iso_raw'], agg['tkr']['iso_out'])} raw output cut**, "
        f"**{agg['tkr']['rep']} repeated calls, {agg['tkr']['spills']} cut-off outputs**.",
        "",
        "| Mode | Total API Tokens (vs `raw`) | Output Cut | Turns | Commands | Repeated | Failed | Cut-off | Accuracy |",
        "| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    for m in ("raw", "rtk", "tkr"):
        a = agg[m]
        vs = "baseline" if m == "raw" else f"**{pct_str(raw_tok, a['tokens'])}**"
        out_cut = (
            "0.0% (baseline)"
            if m == "raw"
            else f"**{pct_str(a['iso_raw'], a['iso_out'])}** ({a['iso_out']:,} B)"
        )
        acc = f"{a['facts_passed']}/{a['facts_total']}" if a["facts_total"] else "n/a"
        lines.append(
            f"| `{m}` | {a['tokens']:,} ({vs}) | {out_cut} | {a['turns']} | {a['cmds']} | {a['rep']} | {a['fail']} | {a['spills']} | {acc} |"
        )
    lines.append("")
    lines.append(
        "**Explore:** [Full agent trace (`reports/agent_eval.md`)](./reports/agent_eval.md) · "
        "[Per-tool reports below](#browse-by-tool) · [Back to `README.md`](./README.md)"
    )
    return "\n".join(lines)


def render_readme_agent_eval(eval_tasks: list[dict[str, Any]]) -> str:
    if not eval_tasks:
        return "_No agent_eval results found. Run `make eval` to generate them._"
    ae = _agent_eval_stats(eval_tasks)
    agg = ae["agg"]
    raw_tok = agg["raw"]["tokens"]
    rtk_tok = agg["rtk"]["tokens"]
    tkr_tok = agg["tkr"]["tokens"]

    def vs_raw(val: int) -> str:
        if raw_tok <= 0:
            return "0.0%"
        diff = (raw_tok - val) * 100.0 / raw_tok
        return f"{diff:.1f}% saved" if diff >= 0 else f"{abs(diff):.1f}% worse"

    def out_cut(a: dict[str, int]) -> str:
        return pct_str(a["iso_raw"], a["iso_out"])

    def acc_str(a: dict[str, int]) -> str:
        return f"{a['facts_passed']}/{a['facts_total']}" if a["facts_total"] else "n/a"

    lines = [
        f"| {ae['tasks_n']} real coding tasks (Gemini API) | Total API Tokens | Output Cut | Cut-off Outputs | Repeated Calls | Accuracy |",
        "| :--- | ---: | ---: | ---: | ---: | ---: |",
        f"| `raw` (no tool) | {raw_tok:,} (baseline) | 0.0% | {agg['raw']['spills']} | {agg['raw']['rep']} | {acc_str(agg['raw'])} |",
        f"| `rtk` | {rtk_tok:,} ({vs_raw(rtk_tok)}) | {out_cut(agg['rtk'])} | {agg['rtk']['spills']} | {agg['rtk']['rep']} | {acc_str(agg['rtk'])} |",
        f"| **`tkr`** | **{tkr_tok:,} ({vs_raw(tkr_tok)})** | **{out_cut(agg['tkr'])}** | **{agg['tkr']['spills']}** | **{agg['tkr']['rep']}** | **{acc_str(agg['tkr'])}** |",
        "",
        f"- **{pct_str(rtk_tok, tkr_tok)} fewer total API tokens than `rtk`** on the same {ae['tasks_n']} tasks, with **{out_cut(agg['tkr'])} raw output cut** and {agg['tkr']['spills']} cut-off outputs. [See full `REPORT.md`](./REPORT.md) · [full agent trace (`reports/agent_eval.md`)](./reports/agent_eval.md).",
    ]
    return "\n".join(lines)


def render_readme_prompt_and_nap(
    prompt_eval: dict[str, Any] | None,
    nap_eval: dict[str, Any] | None,
) -> str:
    bullets: list[str] = []
    if prompt_eval:
        ps = _prompt_eval_stats(prompt_eval)
        a = ps["agg"]
        non_neg = ps["wins"] + ps["ties"]
        tok_vs_raw = pct_str(a["raw"]["tokens"], a["tkr"]["tokens"])
        usd_vs_raw = (
            f"{(a['raw']['usd'] - a['tkr']['usd']) * 100.0 / a['raw']['usd']:.1f}%"
            if a["raw"]["usd"] > 0
            else "0.0%"
        )
        tok_vs_pr = pct_str(a["prompt_only"]["tokens"], a["tkr"]["tokens"])
        usd_vs_pr = (
            f"{(a['prompt_only']['usd'] - a['tkr']['usd']) * 100.0 / a['prompt_only']['usd']:.1f}%"
            if a["prompt_only"]["usd"] > 0
            else "0.0%"
        )
        bullets.append(
            f"- **Unconstrained `raw` vs `prompt_only` vs `tkr` eval ({ps['tasks_n']} tasks, `k={ps['runs_per_mode']}`, zero pipe/redirect bans, 0 extra prompt tokens for `tkr`):** "
            f"`tkr` cut **{tok_vs_raw} tokens / {usd_vs_raw} est. USD vs `raw`** "
            f"(`{non_neg}/{ps['tasks_n']}` non-negative, Wilcoxon `p={ps['wilcoxon_p']:.4f}`, "
            f"`{a['tkr']['facts_passed']}/{a['tkr']['facts_total']}` vs `{a['raw']['facts_passed']}/{a['raw']['facts_total']}` facts) "
            f"and **{tok_vs_pr} tokens / {usd_vs_pr} est. USD vs steelmanned `prompt_only`** "
            f"(`${a['tkr']['median_usd']:.4f}` vs `${a['prompt_only']['median_usd']:.4f}` median task USD, "
            f"`{a['tkr']['turns']}` vs `{a['prompt_only']['turns']}` turns), with full wins, losses, and shell traces in [reports/prompt_vs_tkr.md](./reports/prompt_vs_tkr.md)."
        )
    if nap_eval:
        ns = _nap_stats(nap_eval)
        bullets.append(
            f"- **Next-Action Preservation (CoACT NAP gate, {ns['passed']}/{ns['total']} = {ns['pct']:.0f}%):** "
            f"[Read `reports/nap_eval.md`](./reports/nap_eval.md) (verifies `tkr` compaction preserves the exact immediate next action vs `raw` at `temperature=0.0`)."
        )
    return "\n".join(bullets)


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


def sync_file(
    path: Path,
    updates: dict[str, str],
    check_only: bool,
    require_all: bool = True,
) -> tuple[list[str], list[str]]:
    """Syncs marker blocks in `path`.

    Returns `(changed_files, missing_markers)`. When `require_all=True`, any key
    in `updates` that has no matching `<!-- BEGIN:k -->` / `<!-- END:k -->` pair
    is reported in `missing_markers` so drift fails closed.
    """
    if not path.is_file():
        missing = [f"{path.name}:{k}" for k in updates] if require_all else []
        return [], missing
    original = path.read_text(encoding="utf-8")
    updated = original
    missing: list[str] = []
    for marker, body in updates.items():
        next_text, found = replace_marker_block(updated, marker, body)
        if found:
            updated = next_text
        elif require_all:
            rel = str(path.relative_to(ROOT)) if path.is_relative_to(ROOT) else path.name
            missing.append(f"{rel}:{marker}")
    if updated == original:
        return [], missing
    rel = str(path.relative_to(ROOT)) if path.is_relative_to(ROOT) else path.name
    if check_only:
        return [rel], missing
    atomic_write(path, updated)
    return [rel], missing


def sync_all(check_only: bool = False) -> int:
    tools = load_bench_results()
    eval_tasks = load_agent_eval_results()
    prompt_eval = load_prompt_eval_results()
    nap_eval = load_nap_eval_results()

    report_updates: dict[str, str] = {
        "TKR_REPORT_OVERVIEW": render_report_overview(prompt_eval, eval_tasks, nap_eval, tools),
        "TKR_PROMPT_EVAL_SUMMARY": render_prompt_eval_summary(prompt_eval),
        "TKR_AGENT_EVAL_TABLE": render_agent_eval_table(eval_tasks),
        "TKR_NAP_SUMMARY": render_nap_summary(nap_eval),
        "TKR_BENCH_TABLE": render_bench_table(tools),
        "TKR_TOOL_LINKS": render_tool_links(tools),
    }
    readme_updates: dict[str, str] = {
        "TKR_README_AGENT_EVAL": render_readme_agent_eval(eval_tasks),
        "TKR_README_PROMPT_AND_NAP": render_readme_prompt_and_nap(prompt_eval, nap_eval),
        "TKR_README_BENCH_TABLE": render_readme_bench_table(tools),
    }

    changed: list[str] = []
    missing: list[str] = []
    for target_path, target_updates in ((REPORT_MD, report_updates), (README_MD, readme_updates)):
        c, m = sync_file(target_path, target_updates, check_only=check_only, require_all=True)
        changed.extend(c)
        missing.extend(m)

    if missing:
        print("Missing required benchmark marker blocks:")
        for item in missing:
            print(f"  - {item}")
        return 1

    if check_only:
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


def main() -> int:
    parser = argparse.ArgumentParser(description="Sync modular Markdown benchmark marker blocks.")
    parser.add_argument(
        "--check",
        action="store_true",
        help="Verify blocks exist and are up to date without writing files (exits 1 if stale).",
    )
    args = parser.parse_args()
    return sync_all(check_only=args.check)


if __name__ == "__main__":
    raise SystemExit(main())
