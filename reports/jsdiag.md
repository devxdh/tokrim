# JS/TS Diagnostics (`tsc`, `eslint`, `biome`, `prettier`) Benchmark Report

**Updated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.5.0`, `rtk 1.3.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `tsc` | `tsc --noEmit` | 8,396 B (~2,099 tok) | 8,472 B (0%) | 648 B (**92%**) |
| `eslint` | `eslint src/noisy.js` | 10,168 B (~2,542 tok) | 10,168 B (0%) | 711 B (**93%**) |
| `biome` | `biome check src/noisy2.js` | 15,670 B (~3,918 tok) | 15,670 B (0%) | 1,097 B (**92%**) |
| `prettier` | `prettier --check src/` | 162 B (~41 tok) | 162 B (0%) | 91 B (**43%**) |

---

## Totals

- **All 4 targets**: Raw 34,396 B (~8,599 tok) → `tkr` 2,547 B (~637 tok) (**92.6%**) | `rtk` 34,472 B (~8,618 tok) (-0.2%)



---

## Notes

- Runs against `/tmp/jsdiag-bench` (`typescript@7.1.2`, `eslint@10.17.0`, `@biomejs/biome@2.6.11`, `prettier@3.10.3`).
- All 4 tools use `capture_both: true` so both `stdout` and `stderr` diagnostics are measured fairly.
- `tkr` groups repeated identical diagnostics per file/rule/error-code with line references while keeping every unique error, message, fix hint, and count.
