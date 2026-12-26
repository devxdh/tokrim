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
    diff = (raw_b - new_b) * 100.0 / raw_b
    if diff < 0:
        return f"{abs(diff):.1f}% larger"
    return f"{diff:.1f}%"


def saved_label(base: float, val: float, better_word: str = "saved", worse_word: str = "more") -> str:
    """Plain-English comparison against baseline without ambiguous +/- signs."""
    if base <= 0:
        return "0.0%"
    diff = (base - val) * 100.0 / base
    if diff >= 0:
        return f"{diff:.1f}% {better_word}"
    return f"{abs(diff):.1f}% {worse_word}"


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
        "| Test | Scope | `tkr` Result | Accuracy | Details |",
        "| :--- | :--- | :--- | :--- | :--- |",
    ]
    if prompt_eval:
        ps = _prompt_eval_stats(prompt_eval)
        a = ps["agg"]
        usd_vs_raw = saved_label(a["raw"]["usd"], a["tkr"]["usd"], "cheaper", "more")
        usd_vs_pr = saved_label(a["prompt_only"]["usd"], a["tkr"]["usd"], "cheaper", "more")
        rows.append(
            f"| **Prompting vs. `tkr`** "
            f"| {ps['tasks_n']} tasks ({ps['runs_per_mode']} runs each) "
            f"| **{usd_vs_raw}** vs `raw`, **{usd_vs_pr}** vs `prompt_only` "
            f"| **{a['tkr']['facts_passed']}/{a['tkr']['facts_total']}** ({a['raw']['facts_passed']}/{a['raw']['facts_total']} `raw`) "
            f"| [`prompt_vs_tkr.md`](./reports/prompt_vs_tkr.md) |"
        )
    if eval_tasks:
        ae = _agent_eval_stats(eval_tasks)
        a = ae["agg"]
        vs_raw = saved_label(a["raw"]["tokens"], a["tkr"]["tokens"], "saved", "more")
        vs_rtk = saved_label(a["rtk"]["tokens"], a["tkr"]["tokens"], "less", "more")
        rows.append(
            f"| **`raw` vs. `rtk` vs. `tkr`** "
            f"| {ae['tasks_n']} tasks (Gemini API) "
            f"| **{vs_raw}** vs `raw`, **{vs_rtk}** than `rtk` "
            f"| **{a['tkr']['facts_passed']}/{a['tkr']['facts_total']}** ({a['tkr']['spills']} cut-offs) "
            f"| [`agent_eval.md`](./reports/agent_eval.md) |"
        )
    if nap_eval:
        ns = _nap_stats(nap_eval)
        rows.append(
            f"| **Same-action check** "
            f"| {ns['total']} outputs (`temp=0.0`) "
            f"| **{pct_str(ns['raw_tokens'], ns['tkr_tokens'])}** fewer prompt tokens "
            f"| **{ns['passed']}/{ns['total']} ({ns['pct']:.0f}%)** "
            f"| [`nap_eval.md`](./reports/nap_eval.md) |"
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
            f"| **Single-command cuts** "
            f"| {tot_n} commands ({len(tools)} tools) "
            f"| **{pct_str(tot_raw, tot_tkr)}** smaller output ({pct_str(tot_raw, tot_rtk)} `rtk`) "
            f"| Per-tool reports "
            f"| [Below](#command-output-cuts) |"
        )
    rows.append(
        "| **Live harness runs** "
        "| Real CLI sessions (Antigravity + Gemini Neon High, Claude Opus 5.5) "
        "| **82.3%** output cut vs 53.8% `rtk` (latest `agy 1.6.4`) "
        "| **56/58** facts (no growth) "
        "| [`reports/agents/`](./reports/agents/README.md) |"
    )
    return "\n".join(rows)


def render_prompt_eval_summary(prompt_eval: dict[str, Any] | None) -> str:
    if not prompt_eval:
        return "_No prompt-only comparison results found. Run `make prompt-eval` to generate them._"
    ps = _prompt_eval_stats(prompt_eval)
    a = ps["agg"]
    raw_tok = a["raw"]["tokens"]
    raw_usd = a["raw"]["usd"]
    pr_tok = a["prompt_only"]["tokens"]
    pr_usd = a["prompt_only"]["usd"]
    tkr_tok = a["tkr"]["tokens"]
    tkr_usd = a["tkr"]["usd"]

    lines = [
        f"## Prompting the agent vs. `tkr` ({ps['tasks_n']} tasks, {ps['runs_per_mode']} runs each)",
        "",
        f"Compares bare commands (`raw`), telling the agent to filter output itself with `jq`/`grep`/`head` (`prompt_only`), and `tkr` with no extra prompt instructions. Updated `{ps['updated']}` on `{ps['model']}`; cost uses cache-aware Claude Sonnet 4 pricing (5× output weight).",
        "",
        f"`tkr` used **{saved_label(raw_tok, tkr_tok, 'fewer', 'more')} tokens** and was **{saved_label(raw_usd, tkr_usd, 'cheaper', 'more')}** than `raw`, "
        f"and used **{saved_label(pr_tok, tkr_tok, 'fewer', 'more')} tokens** and was **{saved_label(pr_usd, tkr_usd, 'cheaper', 'more')}** than `prompt_only` "
        f"({ps['wins']} wins, {ps['ties']} ties, {ps['losses']} losses; Wilcoxon `n={ps['wilcoxon_n']}`, `p={ps['wilcoxon_p']:.4f}`).",
        "",
        "| Mode | Total Tokens | Output Tokens (5×) | Est. Cost | Median / Task | Turns | Failed Commands | Accuracy |",
        "| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    for m in ("raw", "prompt_only", "tkr"):
        r = a[m]
        tok_cell = (
            f"{r['tokens']:,}"
            if m == "raw"
            else f"{r['tokens']:,} ({saved_label(raw_tok, r['tokens'], 'saved', 'more')})"
        )
        usd_cell = (
            f"${r['usd']:.4f}"
            if m == "raw"
            else f"${r['usd']:.4f} ({saved_label(raw_usd, r['usd'], 'cheaper', 'more')})"
        )
        if m == "tkr":
            lines.append(
                f"| **`{m}`** | **{tok_cell}** | **{r['out_tokens']:,}** "
                f"| **{usd_cell}** | **${r['median_usd']:.4f}** "
                f"| **{r['turns']}** | **{r['fails']}** | **{r['facts_passed']}/{r['facts_total']}** |"
            )
        else:
            lines.append(
                f"| `{m}` | {tok_cell} | {r['out_tokens']:,} "
                f"| {usd_cell} | ${r['median_usd']:.4f} "
                f"| {r['turns']} | {r['fails']} | {r['facts_passed']}/{r['facts_total']} |"
            )
    lines.append("")
    lines.append(
        "[Per-task results and command logs (`reports/prompt_vs_tkr.md`)](./reports/prompt_vs_tkr.md)"
    )
    return "\n".join(lines)


def render_nap_summary(nap_eval: dict[str, Any] | None) -> str:
    if not nap_eval:
        return "_No accuracy check results found. Run `make nap` to generate them._"
    ns = _nap_stats(nap_eval)
    lines = [
        f"## Same-action accuracy check ({ns['total']} scenarios)",
        "",
        f"Checks whether the model picks the exact same next step after reading `tkr` output instead of raw output (`{ns['model']}`, `temperature=0.0`, updated `{ns['updated']}`).",
        "",
        "| Scenarios | Exact Match | Raw Size | `tkr` Size (Cut) | Prompt Tokens (Cut) | Full Report |",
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

    rep_n = agg["tkr"]["rep"]
    rep_word = "call" if rep_n == 1 else "calls"
    lines = [
        f"## Multi-turn coding tasks: `raw` vs. `rtk` vs. `tkr` ({ae['tasks_n']} tasks)",
        "",
        f"`tkr` used **{saved_label(raw_tok, tkr_tok, 'fewer', 'more')} total API tokens than `raw`** ({tkr_tok:,} vs {raw_tok:,}) "
        f"and **{saved_label(rtk_tok, tkr_tok, 'fewer', 'more')} than `rtk`** ({rtk_tok:,}), "
        f"with **{pct_str(agg['tkr']['iso_raw'], agg['tkr']['iso_out'])}** smaller command output, "
        f"{rep_n} repeated {rep_word}, and {agg['tkr']['spills']} cut-off outputs.",
        "",
        "| Mode | Total Tokens | Output Cut | Turns | Commands | Repeated | Failed | Cut-offs | Accuracy |",
        "| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    for m in ("raw", "rtk", "tkr"):
        a = agg[m]
        tok_cell = (
            f"{a['tokens']:,}"
            if m == "raw"
            else f"{a['tokens']:,} ({saved_label(raw_tok, a['tokens'], 'saved', 'more')})"
        )
        out_cut = (
            "0.0%"
            if m == "raw"
            else f"{pct_str(a['iso_raw'], a['iso_out'])} ({a['iso_out']:,} B)"
        )
        acc = f"{a['facts_passed']}/{a['facts_total']}" if a["facts_total"] else "n/a"
        if m == "tkr":
            lines.append(
                f"| **`{m}`** | **{tok_cell}** | **{out_cut}** | **{a['turns']}** | **{a['cmds']}** | **{a['rep']}** | **{a['fail']}** | **{a['spills']}** | **{acc}** |"
            )
        else:
            lines.append(
                f"| `{m}` | {tok_cell} | {out_cut} | {a['turns']} | {a['cmds']} | {a['rep']} | {a['fail']} | {a['spills']} | {acc} |"
            )
    lines.append("")
    lines.append(
        "[Full run logs (`reports/agent_eval.md`)](./reports/agent_eval.md) · [Back to `README.md`](./README.md)"
    )
    return "\n".join(lines)


def render_readme_hero_table(
    prompt_eval: dict[str, Any] | None,
    eval_tasks: list[dict[str, Any]],
    nap_eval: dict[str, Any] | None,
    tools: list[dict[str, Any]],
) -> str:
    if not prompt_eval:
        return "_No benchmark results found._"
    ps = _prompt_eval_stats(prompt_eval)
    a = ps["agg"]
    raw_tok = a["raw"]["tokens"]
    raw_usd = a["raw"]["usd"]
    pr_usd = a["prompt_only"]["usd"]
    tkr_usd = a["tkr"]["usd"]

    usd_vs_pr = saved_label(pr_usd, tkr_usd, "cheaper", "more")
    lines = [
        f"| Mode ({ps['tasks_n']} coding tasks, {ps['runs_per_mode']} runs each) | Total Tokens | Est. Cost | Median / Task | Turns | Accuracy |",
        "| :--- | ---: | ---: | ---: | ---: | ---: |",
        f"| `raw` (no tool) | {raw_tok:,} | ${raw_usd:.4f} | ${a['raw']['median_usd']:.4f} | {a['raw']['turns']} | {a['raw']['facts_passed']}/{a['raw']['facts_total']} |",
        f"| `prompt_only` (tell agent to filter) | {a['prompt_only']['tokens']:,} ({saved_label(raw_tok, a['prompt_only']['tokens'], 'saved', 'more')}) | ${pr_usd:.4f} ({saved_label(raw_usd, pr_usd, 'cheaper', 'more')}) | ${a['prompt_only']['median_usd']:.4f} | {a['prompt_only']['turns']} | {a['prompt_only']['facts_passed']}/{a['prompt_only']['facts_total']} |",
        f"| **`tkr`** | **{a['tkr']['tokens']:,} ({saved_label(raw_tok, a['tkr']['tokens'], 'saved', 'more')})** | **${tkr_usd:.4f} ({saved_label(raw_usd, tkr_usd, 'cheaper', 'more')})** | **${a['tkr']['median_usd']:.4f}** | **{a['tkr']['turns']}** | **{a['tkr']['facts_passed']}/{a['tkr']['facts_total']}** |",
        "",
        f"- **{usd_vs_pr} than `prompt_only`** (`p={ps['wilcoxon_p']:.4f}`, cache-aware Sonnet 4 pricing, [task logs](./reports/prompt_vs_tkr.md)).",
    ]
    if nap_eval:
        ns = _nap_stats(nap_eval)
        lines.append(
            f"- **Same-action check:** **{ns['passed']}/{ns['total']} ({ns['pct']:.0f}%)** exact match vs `raw` with **{pct_str(ns['raw_tokens'], ns['tkr_tokens'])}** fewer prompt tokens ([details](./reports/nap_eval.md))."
        )
    if tools:
        tot_n = sum(_tool_totals(d)[0] for d in tools)
        tot_raw = sum(_tool_totals(d)[1] for d in tools)
        tot_tkr = sum(_tool_totals(d)[3] for d in tools)
        rtk_hint = ""
        if eval_tasks:
            ae = _agent_eval_stats(eval_tasks)["agg"]
            rtk_hint = (
                f" · **{saved_label(ae['rtk']['tokens'], ae['tkr']['tokens'], 'fewer', 'more')}** tokens than `rtk` "
                f"([comparison below](#full-benchmark-and-switching-from-rtk))"
            )
        lines.append(
            f"- **Single-command cuts:** **{pct_str(tot_raw, tot_tkr)}** smaller output across {tot_n} commands{rtk_hint}."
        )
    lines.append(
        "- **Live agent harness runs:** Real sessions in Antigravity (Gemini Neon High, Claude Opus 5.5) ([reports/agents/](./reports/agents/README.md))."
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

    def out_cut(a: dict[str, int]) -> str:
        return pct_str(a["iso_raw"], a["iso_out"])

    def acc_str(a: dict[str, int]) -> str:
        return f"{a['facts_passed']}/{a['facts_total']}" if a["facts_total"] else "n/a"

    lines = [
        f"| Mode ({ae['tasks_n']} coding tasks, Gemini API) | Total Tokens | Output Cut | Cut-offs | Repeated Calls | Accuracy |",
        "| :--- | ---: | ---: | ---: | ---: | ---: |",
        f"| `raw` (no tool) | {raw_tok:,} | 0.0% | {agg['raw']['spills']} | {agg['raw']['rep']} | {acc_str(agg['raw'])} |",
        f"| `rtk` | {rtk_tok:,} ({saved_label(raw_tok, rtk_tok, 'saved', 'more')}) | {out_cut(agg['rtk'])} | {agg['rtk']['spills']} | {agg['rtk']['rep']} | {acc_str(agg['rtk'])} |",
        f"| **`tkr`** | **{tkr_tok:,} ({saved_label(raw_tok, tkr_tok, 'saved', 'more')})** | **{out_cut(agg['tkr'])}** | **{agg['tkr']['spills']}** | **{agg['tkr']['rep']}** | **{acc_str(agg['tkr'])}** |",
        "",
        f"- **{saved_label(rtk_tok, tkr_tok, 'fewer', 'more')} total tokens than `rtk`** on the same {ae['tasks_n']} tasks, with **{out_cut(agg['tkr'])}** smaller output and {agg['tkr']['spills']} cut-off outputs ([run logs](./reports/agent_eval.md)).",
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
        usd_vs_raw = (
            f"{(a['raw']['usd'] - a['tkr']['usd']) * 100.0 / a['raw']['usd']:.1f}%"
            if a["raw"]["usd"] > 0
            else "0.0%"
        )
        usd_vs_pr = (
            f"{(a['prompt_only']['usd'] - a['tkr']['usd']) * 100.0 / a['prompt_only']['usd']:.1f}%"
            if a["prompt_only"]["usd"] > 0
            else "0.0%"
        )
        bullets.append(
            f"- **Prompting the agent vs. `tkr` ({ps['tasks_n']} tasks, {ps['runs_per_mode']} runs each):** "
            f"Compared bare commands (`raw`), telling the agent to filter output itself with `jq`/`grep`/`head` (`prompt_only`), and `tkr` with no extra prompt instructions. "
            f"`tkr` lowered est. cost by **{usd_vs_raw} vs `raw`** and **{usd_vs_pr} vs `prompt_only`** "
            f"(median `${a['tkr']['median_usd']:.4f}` vs `${a['prompt_only']['median_usd']:.4f}` per task, `p={ps['wilcoxon_p']:.4f}`, "
            f"{a['tkr']['facts_passed']}/{a['tkr']['facts_total']} vs {a['raw']['facts_passed']}/{a['raw']['facts_total']} facts). "
            f"[Full results](./reports/prompt_vs_tkr.md)."
        )
    if nap_eval:
        ns = _nap_stats(nap_eval)
        bullets.append(
            f"- **Same-action check ({ns['passed']}/{ns['total']} = {ns['pct']:.0f}%):** "
            f"Across {ns['total']} real outputs, the model picked the exact same next step from `tkr` output as from raw output while reading **{pct_str(ns['raw_tokens'], ns['tkr_tokens'])} fewer prompt tokens**. "
            f"[Full results](./reports/nap_eval.md)."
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

    overview_table = render_report_overview(prompt_eval, eval_tasks, nap_eval, tools)
    report_updates: dict[str, str] = {
        "TKR_REPORT_OVERVIEW": overview_table,
        "TKR_PROMPT_EVAL_SUMMARY": render_prompt_eval_summary(prompt_eval),
        "TKR_AGENT_EVAL_TABLE": render_agent_eval_table(eval_tasks),
        "TKR_NAP_SUMMARY": render_nap_summary(nap_eval),
        "TKR_BENCH_TABLE": render_bench_table(tools),
        "TKR_TOOL_LINKS": render_tool_links(tools),
    }
    readme_updates: dict[str, str] = {
        "TKR_README_BENCH_SUMMARY": render_readme_hero_table(prompt_eval, eval_tasks, nap_eval, tools),
        "TKR_README_AGENT_EVAL": render_readme_agent_eval(eval_tasks),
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
