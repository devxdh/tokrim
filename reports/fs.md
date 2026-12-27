# Search & Filesystem Utilities (`rg`, `grep`, `find`, `ls`, `tree`) Benchmark Report

**Updated:** 2026-12-27  
**Environment:** Linux (x86_64), `tkr 1.33.1`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `rg` | `rg -n TargetTool src/` | 15,875 B (~3,969 tok) | 2,859 B (81%) | 2,250 B (**85%**) |
| `grep` | `grep -rn TargetTool src/` | 15,875 B (~3,969 tok) | 2,859 B (81%) | 2,252 B (**85%**) |
| `find` | `find src tests -name *.rs` | 1,926 B (~482 tok) | 603 B (68%) | 1,108 B (**42%**) |
| `ls` | `ls -la src/transformer` | 1,193 B (~299 tok) | 449 B (62%) | 276 B (**76%**) |
| `tree` | `tree -L 2 src` | 1,369 B (~343 tok) | 1,344 B (1%) | 553 B (**59%**) |

---

## Totals

- **All 5 targets**: Raw 36,238 B (~9,060 tok) → `tkr` 6,439 B (~1,610 tok) (**82.2%**) | `rtk` 8,114 B (~2,029 tok) (77.6%)

---

## Full AI Agent Run (Gemini API)

### Search & Filesystem Utilities (`rg`, `grep`, `find`, `ls`, `tree`, 5 commands) (`fs_search_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 14,849 (baseline) | 2 | 0 | 0 | 0 | 0.0% | 2/2 |
| `rtk` | 17,273 (**-16.3%**) | 6 | 0 | 0 | 0 | 77.2% | 2/2 |
| `tkr` | 13,383 (**9.9%**) | 6 | 0 | 0 | 0 | 84.5% | 2/2 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs directly against this repository (`src/` and `tests/`).
- Groups search matches by file, hides noise directories in `find`/`tree`, and compacts `ls -la` permission/date columns.
