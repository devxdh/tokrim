---
name: bench-sync
description: Run deterministic tool benchmarks and sync modular HTML marker blocks in REPORT.md without hand-editing benchmark tables. Use when updating benchmark numbers, adding a target to scripts/bench/targets.json, or running per-tool agent_eval suites.
---

# Benchmark & Report Sync Workflow

Use the committed JSON files as the single source of truth. Never hand-edit numbers inside `<!-- BEGIN:TKR_* -->` ... `<!-- END:TKR_* -->` blocks.

## Deterministic output benchmarks (`run.py`)

```bash
# Single tool
make bench TOOL=gh

# Full suite
make bench
```

Results are saved under `scripts/bench/results/<tool>.json`, and `scripts/bench/sync_reports.py` updates the marked tables in `REPORT.md`.

## End-to-end agentic eval (`agent_eval.py`)

Set one or more keys in `.env` (`GEMINI_API_KEY`, `GEMINI_API_KEY2`, `GEMINI_API_KEY3`, ... or `GEMINI_API_KEYS=k1,k2,k3`). Never commit `.env` or paste keys into reports.

```bash
# Single tool group (fresh run, rotates all keys on 429)
make eval TOOL=git

# Run raw, rtk, and tkr simultaneously (best with 3+ Gemini keys)
make eval TOOL=git PARALLEL=1

# Multiple runs per task for median/min-max spread
make eval TOOL=git RUNS=3 PARALLEL=1

# Resume from saved checkpoints after an interruption
make eval-resume PARALLEL=1
```

Per-tool JSON is saved to `scripts/bench/results/agent_eval/<tool>.json` (survives `cargo clean`).

`make sync-reports` updates both **`REPORT.md`** (`TKR_AGENT_EVAL_TABLE`, `TKR_BENCH_TABLE`, `TKR_TOOL_LINKS`) and **`README.md`** (`TKR_README_AGENT_EVAL`, `TKR_README_BENCH_TABLE`), including **Output Cut** percentages and cross-links.

## Verify before opening a PR

```bash
make test-bench
make verify-reports
```

## Honesty & Turn-Tax Rules

- Never hand-edit `<!-- BEGIN:TKR_* -->` blocks or equate command byte cuts with API bill savings.
- Check paired **median billed USD**, **turn delta (`tkr - raw <= 0`)**, **Wilcoxon `p`**, **exact sign test `p`**, and **`>24 KB` truncations prevented** in `reports/agent_eval.md`.
- Run `tkr discover --replay` on local transcripts ($0 cost) to verify `grew == 0` and measure the honest 24 KB delivered ceiling before making public claims.
