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
# Single tool group (resumes completed runs, rotates keys on 429)
make eval TOOL=gh

# Multiple runs per task for median/min-max spread
make eval TOOL=git RUNS=3
```

Per-tool JSON is saved to `scripts/bench/results/agent_eval/<tool>.json` (survives `cargo clean`).

## Verify before opening a PR

```bash
make test-bench
make verify-reports
```
