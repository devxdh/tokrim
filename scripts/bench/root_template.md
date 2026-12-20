# `tokrim` (`tkr`) Benchmark Report

**Generated:** {{DATE}}  
**Environment:** {{ENV}}  
**Generator:** [`scripts/bench/run.py`](./scripts/bench/run.py) (from [`scripts/bench/results/*.json`](./scripts/bench/results) and `target/agent_eval_results.json`)

> **Why we publish two numbers:** Isolated byte cuts measure how much CLI noise `tkr` strips before it enters context. End-to-end Gemini API tokens measure the *actual* total bill including system prompts, tool schemas, retries, and recovery reads.

---

{{AGENT_EVAL_SECTION}}

## Deterministic CLI Output Cuts (Isolated `stdout` / `stderr`)

Token estimate: `~4 bytes/token` (`ceil(bytes / 4)`). Every command runs piped (`| cat`) to match how AI agents capture output.

| Tool | Targets | Raw (Est. Tok) | `rtk` (Cut) | **`tkr` (Cut)** | Detailed Report |
| :--- | ---: | ---: | ---: | ---: | :--- |
{{SUMMARY_ROWS}}

{{OVERALL_TOTAL}}

---

## Per-Tool Reports

{{REPORT_LINKS}}
