# Search & Filesystem Utilities (`rg`, `grep`, `find`, `ls`, `tree`) Benchmark Report

**Updated:** 2026-12-24  
**Environment:** Linux (x86_64), `tkr 1.24.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `rg` | `rg -n TargetTool src/` | 15,655 B (~3,914 tok) | 2,665 B (82%) | 2,056 B (**86%**) |
| `grep` | `grep -rn TargetTool src/` | 15,655 B (~3,914 tok) | 2,665 B (82%) | 2,058 B (**86%**) |
| `find` | `find src tests -name *.rs` | 1,437 B (~360 tok) | 601 B (58%) | 920 B (**35%**) |
| `ls` | `ls -la src/transformer` | 1,142 B (~286 tok) | 425 B (62%) | 261 B (**77%**) |
| `tree` | `tree -L 2 src` | 1,320 B (~330 tok) | 1,295 B (1%) | 532 B (**59%**) |

---

## Totals

- **All 5 targets**: Raw 35,209 B (~8,803 tok) → `tkr` 5,827 B (~1,457 tok) (**83.5%**) | `rtk` 7,651 B (~1,913 tok) (78.3%)



---

## Notes

- Runs directly against this repository (`src/` and `tests/`).
- Groups search matches by file, hides noise directories in `find`/`tree`, and compacts `ls -la` permission/date columns.
