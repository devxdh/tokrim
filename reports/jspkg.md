# JS/TS Runners, Package Ops & Bundlers Benchmark Report

**Updated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.5.0`, `rtk 1.3.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `npm-test` | `npm test` | 665 B (~167 tok) | 633 B (4%) | 85 B (**87%**) |
| `npm-install` | `npm install --dry-run` | 550 B (~138 tok) | 548 B (0%) | 483 B (**12%**) |
| `vite-build` | `vite build` | 880 B (~220 tok) | 880 B (0%) | 457 B (**48%**) |
| `esbuild` | `esbuild src/main.ts --bundle --splitting --format=esm --outdir=dist-esbuild` | 438 B (~110 tok) | 438 B (0%) | 92 B (**78%**) |
| `esbuild-err` | `esbuild src/broken.ts --bundle --outdir=dist-err` | 194 B (~49 tok) | 194 B (0%) | 194 B (**0%**) |

---

## Totals

- **All 5 targets**: Raw 2,727 B (~682 tok) → `tkr` 1,311 B (~328 tok) (**51.9%**) | `rtk` 2,693 B (~674 tok) (1.2%)



---

## Notes

- Runs against `/tmp/js-eco-bench` (`npm`, `npx`, `vite@8.4.4`, `esbuild@0.28.2`, `node --test`).
- All targets use `capture_both: true` so both `stdout` and `stderr` are measured fairly.
- `npm test` and `npx tsc` delegate automatically to `JsTestTransformer` and `JsDiagTransformer`; `vite build` and `esbuild` collapse repeated hashed chunks while keeping warnings, errors, and totals.
