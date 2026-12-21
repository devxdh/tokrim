# C/C++ Build & Test (`ninja`, `ctest`) Benchmark Report

**Updated:** 2026-12-21  
**Environment:** Linux (x86_64), `tkr 1.5.1`, `rtk 1.3.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `ninja` | `ninja -C build` | 56 B (~14 tok) | 56 B (0%) | 22 B (**60%**) |
| `ctest` | `ctest --test-dir build --output-on-failure` | 2,723 B (~681 tok) | 195 B (92%) | 93 B (**96%**) |

---

## Totals

- **All 2 targets**: Raw 2,779 B (~695 tok) → `tkr` 115 B (~29 tok) (**95.9%**) | `rtk` 251 B (~63 tok) (91.0%)

---

## Full AI Agent Run (Gemini API)

### C/C++ Build & Test (`ninja`, `ctest`, 2 commands) (`cpp_build_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 3,496 (baseline) | 3 | 0 | 1 | 0 | 0.0% | 3/3 |
| `rtk` | 2,057 (**41.2%**) | 3 | 0 | 1 | 0 | 91.0% | 3/3 |
| `tkr` | 1,570 (**55.1%**) | 2 | 0 | 1 | 0 | 87.1% | 3/3 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs against `/tmp/cpp-bench` (25 passing tests, 1 failing test with stdout, repeated GCC warnings).
- All targets use `capture_both: true` so both `stdout` and `stderr` are measured fairly.
- `tkr` collapses passing `ctest` rows and `ninja` build steps while keeping 100% of failures, errors, and grouped compiler warnings.
