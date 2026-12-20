# Pytest (`pytest`) Benchmark Report

**Updated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.1.0`, `rtk 1.3.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `pytest-pass` | `pytest -v /tmp/pytest-sample/test_pass.py` | 8,950 B (~2,238 tok) | 27 B (99%) | 311 B (**96%**) |
| `pytest-pass` | `pytest /tmp/pytest-sample/test_pass.py` | 6,218 B (~1,555 tok) | 27 B (99%) | 311 B (**94%**) |
| `pytest-fail` | `pytest -v /tmp/pytest-sample/test_fail.py` | 1,621 B (~406 tok) | 403 B (75%) | 444 B (**72%**) |
| `pytest-fail` | `pytest --tb=short /tmp/pytest-sample/test_fail.py` | 1,248 B (~312 tok) | 403 B (67%) | 355 B (**71%**) |

---

## Totals

- **All 4 targets**: Raw 18,037 B (~4,510 tok) → `tkr` 1,421 B (~356 tok) (**92.1%**) | `rtk` 860 B (~215 tok) (95.2%)

---

## Full AI Agent Run (Gemini API)

### Pytest Pass & Failure Debugging (2 commands) (`pytest_suite_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 4,758 (baseline) | 2 | 0 | 1 | 0 | 0.0% | 2/3 |
| `rtk` | 2,843 (**40.2%**) | 3 | 0 | 1 | 0 | 96.1% | 2/3 |
| `tkr` | 1,874 (**60.6%**) | 2 | 0 | 1 | 0 | 93.2% | 2/3 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs against `/tmp/pytest-sample` when present (or any `pytest` suite on `PATH`).
- Passing runs collapse session banners, progress dots, verbose `PASSED`/`SKIPPED`/`XFAIL` lines, and warning spam into a single summary line.
- Failing runs preserve 100% of `ERRORS`, `FAILURES`, source context, `E` assertion diffs, and `Captured stdout/stderr call` so agents never need to re-run `pytest`.
