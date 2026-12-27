# JS/TS Diagnostics (`tsc`, `eslint`, `biome`, `prettier`) Benchmark Report

**Updated:** 2026-12-27  
**Environment:** Linux (x86_64), `tkr 1.33.3`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `tsc` | `tsc --noEmit` | 2,141 B (~536 tok) | 2,217 B (-3%) | 154 B (**92%**) |
| `eslint` | `eslint src/noisy.js` | 3,096 B (~774 tok) | 3,096 B (0%) | 328 B (**89%**) |
| `biome` | `biome check src/noisy2.js` | 15,223 B (~3,806 tok) | 15,223 B (0%) | 898 B (**94%**) |
| `prettier` | `prettier --check src/` | 162 B (~41 tok) | 162 B (0%) | 162 B (**0%**) |

---

## Totals

- **All 4 targets**: Raw 20,622 B (~5,156 tok) → `tkr` 1,542 B (~386 tok) (**92.5%**) | `rtk` 20,698 B (~5,175 tok) (-0.4%)



---

## Notes

- Runs against `/tmp/jsdiag-bench` (`typescript@7.1.2`, `eslint@10.17.0`, `@biomejs/biome@2.6.11`, `prettier@3.10.3`).
- All 4 tools use `capture_both: true` so both `stdout` and `stderr` diagnostics are measured fairly.
- `tkr` groups repeated identical diagnostics per file/rule/error-code with line references while keeping every unique error, message, fix hint, and count.
