# JS/TS Test Runners (`bun test` & `node --test`) Benchmark Report

**Updated:** 2026-12-27  
**Environment:** Linux (x86_64), `tkr 1.33.3`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `node-pass` | `node --test /tmp/jstest-sample/pass.test.mjs` | 1,225 B (~307 tok) | 1,222 B (0%) | 25 B (**97%**) |
| `node-fail` | `node --test /tmp/jstest-sample/fail.test.mjs` | 1,540 B (~385 tok) | 1,540 B (0%) | 475 B (**69%**) |
| `bun-pass` | `bun test /tmp/jstest-sample/bun_pass.test.js` | 979 B (~245 tok) | 69 B (92%) | 83 B (**91%**) |
| `bun-fail` | `bun test /tmp/jstest-sample/bun_fail.test.js` | 988 B (~247 tok) | 249 B (74%) | 270 B (**72%**) |

---

## Totals

- **All 4 targets**: Raw 4,732 B (~1,183 tok) → `tkr` 853 B (~214 tok) (**82.0%**) | `rtk` 3,080 B (~770 tok) (34.9%)



---

## Notes

- Runs against `/tmp/jstest-sample` (35 passing tests + failing suite with `console.log` and thrown error).
- `bun test` writes test output to `stderr`, so these targets measure combined `stdout+stderr` bytes (`capture_both: true`).
- `tkr` preserves 100% of failing test names, assertion diffs, user stack frames, and captured `console.log` while stripping passing rows and internal framework frames.
