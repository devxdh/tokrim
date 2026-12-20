# JS/TS Test Runners (`bun test` & `node --test`) Benchmark Report

**Updated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.2.0`, `rtk 1.3.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `node-pass` | `node --test /tmp/jstest-sample/pass.test.mjs` | 1,225 B (~307 tok) | 1,226 B (0%) | 25 B (**97%**) |
| `node-fail` | `node --test /tmp/jstest-sample/fail.test.mjs` | 1,636 B (~409 tok) | 1,633 B (0%) | 721 B (**55%**) |
| `bun-pass` | `bun test /tmp/jstest-sample/bun_pass.test.js` | 1,305 B (~327 tok) | 70 B (94%) | 83 B (**93%**) |
| `bun-fail` | `bun test /tmp/jstest-sample/bun_fail.test.js` | 979 B (~245 tok) | 422 B (56%) | 900 B (**8%**) |

---

## Totals

- **All 4 targets**: Raw 5,145 B (~1,287 tok) → `tkr` 1,729 B (~433 tok) (**66.4%**) | `rtk` 3,351 B (~838 tok) (34.9%)

---

## Full AI Agent Run (Gemini API)

### JS/TS Test Runners (`bun test` & `node --test`, 4 commands) (`jstest_suite_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 4,049 (baseline) | 2 | 0 | 2 | 0 | 0.0% | 3/3 |
| `rtk` | 3,340 (**17.5%**) | 2 | 0 | 2 | 0 | -14.5% | 3/3 |
| `tkr` | 2,601 (**35.8%**) | 2 | 0 | 2 | 0 | 73.6% | 3/3 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs against `/tmp/jstest-sample` (35 passing tests + failing suite with `console.log` and thrown error).
- `bun test` writes test output to `stderr`, so these targets measure combined `stdout+stderr` bytes (`capture_both: true`).
- `tkr` preserves 100% of failing test names, assertion diffs, user stack frames, and captured `console.log` while stripping passing rows and internal framework frames.
