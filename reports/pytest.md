# Pytest (`pytest`) Benchmark Report

**Updated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.5.0`, `rtk 1.3.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `pytest-pass` | `pytest -v /tmp/pytest-sample/test_pass.py` | 366 B (~92 tok) | 274 B (25%) | 22 B (**93%**) |
| `pytest-pass` | `pytest /tmp/pytest-sample/test_pass.py` | 274 B (~69 tok) | 22 B (91%) | 22 B (**91%**) |
| `pytest-fail` | `pytest -v /tmp/pytest-sample/test_fail.py` | 366 B (~92 tok) | 274 B (25%) | 22 B (**93%**) |
| `pytest-fail` | `pytest --tb=short /tmp/pytest-sample/test_fail.py` | 274 B (~69 tok) | 22 B (91%) | 22 B (**91%**) |

---

## Totals

- **All 4 targets**: Raw 1,280 B (~320 tok) → `tkr` 88 B (~22 tok) (**93.1%**) | `rtk` 592 B (~148 tok) (53.8%)

---

## Full AI Agent Run (Gemini API)

### Pytest Pass & Failure Debugging (2 commands) (`pytest_suite_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 4,726 (baseline) | 2 | 0 | 1 | 0 | 0.0% | 3/3 |
| `rtk` | 2,862 (**39.4%**) | 3 | 0 | 1 | 0 | 96.1% | 3/3 |
| `tkr` | 6,683 (**-41.4%**) | 3 | 0 | 1 | 0 | 93.2% | 3/3 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs against `/tmp/pytest-sample` when present (or any `pytest` suite on `PATH`).
- Passing runs collapse session banners, progress dots, verbose `PASSED`/`SKIPPED`/`XFAIL` lines, and warning spam into a single summary line.
- Failing runs preserve 100% of `ERRORS`, `FAILURES`, source context, `E` assertion diffs, and `Captured stdout/stderr call` so agents never need to re-run `pytest`.
