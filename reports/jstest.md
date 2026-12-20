# JS/TS Test Runners (`bun test` & `node --test`) Benchmark Report

**Generated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.1.4`, `rtk 1.3.0`  
**Token estimate:** `~4 bytes/token` (`ceil(bytes / 4)`). Every run is piped (`| cat`) to match how AI agents capture `stdout`.

---

## Results

| Category | Command | Raw (Est. Tok) | `rtk` (Cut) | `tkr` (Cut) |
| :--- | :--- | ---: | ---: | ---: |
| `node-pass` | `node --test /tmp/jstest-sample/pass.test.mjs` | 1,219 B (~305 tok) | 1,225 B (0%) | 26 B (**97%**) |
| `node-fail` | `node --test /tmp/jstest-sample/fail.test.mjs` | 1,633 B (~409 tok) | 1,637 B (0%) | 720 B (**55%**) |
| `bun-pass` | `bun test /tmp/jstest-sample/bun_pass.test.js` | 1,368 B (~342 tok) | 70 B (94%) | 83 B (**93%**) |
| `bun-fail` | `bun test /tmp/jstest-sample/bun_fail.test.js` | 980 B (~245 tok) | 422 B (56%) | 901 B (**8%**) |

---

## Totals

- **All 4 targets**: Raw 5,200 B (~1,300 tok) → `tkr` 1,730 B (~433 tok) (**66.7%**) | `rtk` 3,354 B (~839 tok) (35.5%)

---

## Notes

- Runs against `/tmp/jstest-sample` (35 passing tests + failing suite with `console.log` and thrown error).
- `bun test` writes test output to `stderr`, so these targets measure combined `stdout+stderr` bytes (`capture_both: true`).
- `tkr` preserves 100% of failing test names, assertion diffs, user stack frames, and captured `console.log` while stripping passing rows and internal framework frames.
