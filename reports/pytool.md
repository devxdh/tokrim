# Python Lint & Env (`ruff`, `mypy`, `pip`, `uv`) Benchmark Report

**Updated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.5.0`, `rtk 1.3.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `ruff-check` | `ruff check .` | 3,989 B (~998 tok) | 1,087 B (72%) | 503 B (**87%**) |
| `ruff-format` | `ruff format --check .` | 370 B (~93 tok) | 370 B (0%) | 40 B (**89%**) |
| `mypy` | `/tmp/py-bench/.venv/bin/mypy app.py utils.py` | 316 B (~79 tok) | 316 B (0%) | 115 B (**63%**) |
| `pip-list` | `pip list` | 3,320 B (~830 tok) | 2,183 B (34%) | 1,762 B (**46%**) |
| `uv-dry-run` | `uv pip install --python /tmp/py-bench/.venv/bin/python --dry-run ruff` | 93 B (~24 tok) | 91 B (2%) | 91 B (**2%**) |

---

## Totals

- **All 5 targets**: Raw 8,088 B (~2,022 tok) → `tkr` 2,511 B (~628 tok) (**69.0%**) | `rtk` 4,047 B (~1,012 tok) (50.0%)

---

## Full AI Agent Run (Gemini API)

### Python Lint & Env (`ruff`, `pip`, `uv`, 4 commands) (`pytool_suite_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 4,236 (baseline) | 2 | 0 | 2 | 0 | 0.0% | 4/4 |
| `rtk` | 3,600 (**15.0%**) | 2 | 0 | 2 | 0 | 52.6% | 4/4 |
| `tkr` | 3,024 (**28.6%**) | 2 | 0 | 2 | 0 | 70.0% | 4/4 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs against `/tmp/py-bench` (15 ruff issues across 2 files, formatting diffs, mypy type errors, pip list, and uv pip install dry-run).
- All targets use `capture_both: true` so both `stdout` and `stderr` are measured fairly.
- `tkr` groups repeated `ruff`/`mypy` codes per file, strips source gutters and `help:` diffs, compacts `pip list` to `pkg==ver`, and strips `uv`/`pip` download noise while keeping 100% of errors and conflicts.
