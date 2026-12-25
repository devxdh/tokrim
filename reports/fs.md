# Search & Filesystem Utilities (`rg`, `grep`, `find`, `ls`, `tree`) Benchmark Report

**Updated:** 2026-12-25  
**Environment:** Linux (x86_64), `tkr 1.27.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `rg` | `rg -n TargetTool src/` | 15,873 B (~3,969 tok) | 2,859 B (81%) | 2,223 B (**85%**) |
| `grep` | `grep -rn TargetTool src/` | 15,873 B (~3,969 tok) | 2,859 B (81%) | 2,225 B (**85%**) |
| `find` | `find src tests -name *.rs` | 1,466 B (~367 tok) | 601 B (59%) | 943 B (**35%**) |
| `ls` | `ls -la src/transformer` | 1,142 B (~286 tok) | 425 B (62%) | 261 B (**77%**) |
| `tree` | `tree -L 2 src` | 1,320 B (~330 tok) | 1,295 B (1%) | 532 B (**59%**) |

---

## Totals

- **All 5 targets**: Raw 35,674 B (~8,919 tok) → `tkr` 6,184 B (~1,546 tok) (**82.7%**) | `rtk` 8,039 B (~2,010 tok) (77.5%)

---

## Full AI Agent Run (Gemini API)

### Search & Filesystem Utilities (`rg`, `grep`, `find`, `ls`, `tree`, 5 commands) (`fs_search_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 14,646 (baseline) | 2 | 0 | 0 | 0 | 0.0% | 2/2 |
| `rtk` | 16,667 (**-13.8%**) | 6 | 0 | 0 | 0 | 78.1% | 2/2 |
| `tkr` | 13,964 (**4.7%**) | 6 | 0 | 0 | 0 | 84.2% | 2/2 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs directly against this repository (`src/` and `tests/`).
- Groups search matches by file, hides noise directories in `find`/`tree`, and compacts `ls -la` permission/date columns.
