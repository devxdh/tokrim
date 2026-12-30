# JS/TS Runners, Package Ops & Bundlers Benchmark Report

**Updated:** 2026-12-27  
**Environment:** Linux (x86_64), `tkr 1.33.3`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `npm-test` | `npm test` | 605 B (~152 tok) | 603 B (0%) | 63 B (**89%**) |
| `npm-install` | `npm install --dry-run` | 485 B (~122 tok) | 485 B (0%) | 422 B (**12%**) |
| `vite-build` | `vite build` | 563 B (~141 tok) | 563 B (0%) | 269 B (**52%**) |
| `esbuild` | `esbuild src/main.ts --bundle --splitting --format=esm --outdir=dist-esbuild` | 252 B (~63 tok) | 252 B (0%) | 88 B (**65%**) |
| `esbuild-err` | `esbuild src/broken.ts --bundle --outdir=dist-err` | 164 B (~41 tok) | 164 B (0%) | 164 B (**0%**) |
| `npx` | `npx tsc --noEmit` | 753 B (~189 tok) | 864 B (-14%) | 283 B (**62%**) |

---

## Totals

- **All 6 targets**: Raw 2,822 B (~706 tok) → `tkr` 1,289 B (~323 tok) (**54.3%**) | `rtk` 2,931 B (~733 tok) (-3.9%)



---

## Notes

- Runs against `/tmp/js-eco-bench` (`npm`, `npx`, `vite@8.4.4`, `esbuild@0.28.2`, `node --test`).
- All targets use `capture_both: true` so both `stdout` and `stderr` are measured fairly.
- `npm test` and `npx tsc` delegate automatically to `JsTestTransformer` and `JsDiagTransformer`; `vite build` and `esbuild` collapse repeated hashed chunks while keeping warnings, errors, and totals.
