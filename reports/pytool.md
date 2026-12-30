# Python Lint & Env (`ruff`, `mypy`, `pip`, `uv`) Benchmark Report

**Updated:** 2026-12-27  
**Environment:** Linux (x86_64), `tkr 1.33.3`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `ruff-check` | `ruff check .` | 4,428 B (~1,107 tok) | 1,285 B (70%) | 707 B (**84%**) |
| `ruff-format` | `ruff format --check .` | 728 B (~182 tok) | 728 B (0%) | 40 B (**94%**) |
| `mypy` | `/tmp/py-bench/.venv/bin/mypy app.py utils.py` | 361 B (~91 tok) | 361 B (0%) | 46 B (**87%**) |
| `pip-list` | `pip list` | 3,322 B (~831 tok) | 2,185 B (34%) | 1,764 B (**46%**) |
| `uv-dry-run` | `uv pip install --python /tmp/py-bench/.venv/bin/python --dry-run ruff` | 50 B (~13 tok) | 50 B (0%) | 50 B (**0%**) |

---

## Totals

- **All 5 targets**: Raw 8,889 B (~2,223 tok) → `tkr` 2,607 B (~652 tok) (**70.7%**) | `rtk` 4,609 B (~1,153 tok) (48.1%)



---

## Notes

- Runs against `/tmp/py-bench` (15 ruff issues across 2 files, formatting diffs, mypy type errors, pip list, and uv pip install dry-run).
- All targets use `capture_both: true` so both `stdout` and `stderr` are measured fairly.
- `tkr` groups repeated `ruff`/`mypy` codes per file, strips source gutters and `help:` diffs, compacts `pip list` to `pkg==ver`, and strips `uv`/`pip` download noise while keeping 100% of errors and conflicts.
