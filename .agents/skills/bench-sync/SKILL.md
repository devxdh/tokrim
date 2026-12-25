---
name: bench-sync
description: Run deterministic tool benchmarks, prompt-only evals, NAP gates, and agent_eval, then sync HTML marker blocks in REPORT.md and README.md without hand-editing tables.
---

# Benchmark & Report Sync Workflow

Use committed JSON files under `scripts/bench/results/` as the single source of truth across all four suites. Never hand-edit numbers inside `<!-- BEGIN:TKR_* -->` ... `<!-- END:TKR_* -->` blocks.

## 1. Deterministic output benchmarks (`run.py`)

```bash
# Single tool
make bench TOOL=gh

# Full suite
make bench
```

Saves `scripts/bench/results/<tool>.json` and `reports/<tool>.md`, then auto-runs `scripts/bench/sync_reports.py`.

## 2. Unconstrained `raw` vs `prompt_only` vs `tkr` eval (`prompt_baseline_eval.py`)

Requires one or more API keys in `.env` (`GEMINI_API_KEY`, `GEMINI_API_KEY2`, ...). Zero artificial pipe/redirect bans, 0 extra prompt tokens for `tkr`, cache-aware Sonnet 4 USD + Wilcoxon `p`.

```bash
# Selective tasks (merges into results.json in canonical order)
make prompt-eval TOOL=unknown_json_needle,web_docs_api RUNS=3 PARALLEL=1

# Full 12-task suite (including 4 holdouts)
make prompt-eval RUNS=3 PARALLEL=1
```

Saves `scripts/bench/results/prompt_eval/results.json` and `reports/prompt_vs_tkr.md`, then auto-runs `sync_reports.py`.

## 3. CoACT Next-Action Preservation gate (`nap_eval.py`)

```bash
make nap
```

Verifies exact next-action preservation vs `raw` at `temperature=0.0` across 20 scenarios. Saves `scripts/bench/results/nap/nap_eval.json` and `reports/nap_eval.md`, then auto-runs `sync_reports.py`.

## 4. Multi-turn `raw` vs `rtk` vs `tkr` eval (`agent_eval.py`)

```bash
# Single tool group (fresh run, rotates keys on 429)
make eval TOOL=git RUNS=3 PARALLEL=1

# Resume from saved checkpoints after an interruption
make eval-resume PARALLEL=1
```

Per-tool JSON is saved to `scripts/bench/results/agent_eval/<tool>.json` (survives `cargo clean`).

## 5. Sync & CI verification

`make sync-reports` deterministically updates all marker blocks in **`REPORT.md`** (`TKR_REPORT_OVERVIEW`, `TKR_PROMPT_EVAL_SUMMARY`, `TKR_AGENT_EVAL_TABLE`, `TKR_NAP_SUMMARY`, `TKR_BENCH_TABLE`, `TKR_TOOL_LINKS`) and **`README.md`** (`TKR_README_AGENT_EVAL`, `TKR_README_PROMPT_AND_NAP`, `TKR_README_BENCH_TABLE`).

`make verify-reports` (`sync_reports.py --check`) is **fail-closed**: it exits `1` if any required marker block is missing or stale.

```bash
make test-bench
make verify-reports
```

## Honesty & Turn-Tax Rules

- Never hand-edit `<!-- BEGIN:TKR_* -->` blocks or equate command byte cuts with API bill savings.
- Always inspect **est. billed USD** (cache-aware, 5× output weight), **median task USD**, **turn delta (`tkr - raw <= 0`)**, **Wilcoxon `p`**, and **fact accuracy**.
- Run `tkr discover --replay` on local transcripts ($0 cost) to verify `Outputs grown: 0` before publishing claims.
