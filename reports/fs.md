# Search & Filesystem Utilities (`rg`, `grep`, `find`, `ls`, `tree`) Benchmark Report

**Updated:** 2026-12-22  
**Environment:** Linux (x86_64), `tkr 1.13.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `rg` | `rg -n TargetTool src/` | 13,976 B (~3,494 tok) | 2,755 B (80%) | 2,184 B (**84%**) |
| `grep` | `grep -rn TargetTool src/` | 13,976 B (~3,494 tok) | 2,755 B (80%) | 2,186 B (**84%**) |
| `find` | `find src tests -name *.rs` | 1,044 B (~261 tok) | 635 B (39%) | 638 B (**38%**) |
| `ls` | `ls -la src/transformer` | 1,091 B (~273 tok) | 403 B (63%) | 246 B (**77%**) |
| `tree` | `tree -L 2 src` | 994 B (~249 tok) | 969 B (2%) | 392 B (**60%**) |

---

## Totals

- **All 5 targets**: Raw 31,081 B (~7,771 tok) → `tkr` 5,646 B (~1,412 tok) (**81.8%**) | `rtk` 7,517 B (~1,880 tok) (75.8%)

---

## Full AI Agent Run (Gemini API)

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs directly against this repository (`src/` and `tests/`).
- Groups search matches by file, hides noise directories in `find`/`tree`, and compacts `ls -la` permission/date columns.
