# Search & Filesystem Utilities (`rg`, `grep`, `find`, `ls`, `tree`) Benchmark Report

**Updated:** 2026-12-24  
**Environment:** Linux (x86_64), `tkr 1.19.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `rg` | `rg -n TargetTool src/` | 15,697 B (~3,925 tok) | 2,707 B (82%) | 2,101 B (**86%**) |
| `grep` | `grep -rn TargetTool src/` | 15,697 B (~3,925 tok) | 2,707 B (82%) | 2,103 B (**86%**) |
| `find` | `find src tests -name *.rs` | 1,212 B (~303 tok) | 647 B (46%) | 761 B (**37%**) |
| `ls` | `ls -la src/transformer` | 1,091 B (~273 tok) | 404 B (62%) | 248 B (**77%**) |
| `tree` | `tree -L 2 src` | 1,152 B (~288 tok) | 1,127 B (2%) | 456 B (**60%**) |

---

## Totals

- **All 5 targets**: Raw 34,849 B (~8,713 tok) → `tkr` 5,669 B (~1,418 tok) (**83.7%**) | `rtk` 7,592 B (~1,898 tok) (78.2%)

---

## Full AI Agent Run (Gemini API)

### Search & Filesystem Utilities (`rg`, `grep`, `find`, `ls`, `tree`, 5 commands) (`fs_search_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 13,327 (baseline) | 2 | 0 | 0 | 0 | 0.0% | 2/2 |
| `rtk` | 16,227 (**-21.8%**) | 6 | 0 | 0 | 0 | 76.3% | 2/2 |
| `tkr` | 13,804 (**-3.6%**) | 6 | 0 | 0 | 0 | 82.3% | 2/2 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs directly against this repository (`src/` and `tests/`).
- Groups search matches by file, hides noise directories in `find`/`tree`, and compacts `ls -la` permission/date columns.
