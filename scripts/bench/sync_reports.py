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
        tool_id = data.get("id") or path.stem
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
    if AGENT_EVAL_RESULTS_DIR.is_dir():
        for path in sorted(AGENT_EVAL_RESULTS_DIR.glob("*.json")):
            try:
                data = json.loads(path.read_text(encoding="utf-8"))
                for item in data.get("results", []):
                    by_id[item["id"]] = item
            except Exception:
                continue
    if not by_id and LEGACY_AGENT_EVAL_JSON.is_file():
        try:
            data = json.loads(LEGACY_AGENT_EVAL_JSON.read_text(encoding="utf-8"))
            for item in data.get("results", []):
                by_id[item["id"]] = item
        except Exception:
            pass
    return list(by_id.values())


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


def main() -> int:
    parser = argparse.ArgumentParser(description="Sync modular Markdown benchmark marker blocks.")
    parser.add_argument(
        "--check",
        action="store_true",
        help="Verify blocks are up to date without writing files (exits 1 if stale).",
    )
    args = parser.parse_args()

    tools = load_bench_results()
    report_updates = {
        "TKR_BENCH_TABLE": render_bench_table(tools),
        "TKR_TOOL_LINKS": render_tool_links(tools),
    }

    changed: list[str] = []
    changed.extend(sync_file(REPORT_MD, report_updates, args.check))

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
