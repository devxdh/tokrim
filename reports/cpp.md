# C/C++ Build & Test (`ninja`, `ctest`) Benchmark Report

**Updated:** 2026-12-27  
**Environment:** Linux (x86_64), `tkr 1.33.3`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `ninja` | `ninja -C build` | 56 B (~14 tok) | 56 B (0%) | 56 B (**0%**) |
| `ctest` | `ctest --test-dir build --output-on-failure` | 2,713 B (~679 tok) | 185 B (93%) | 110 B (**95%**) |
| `make` | `make -C build -n` | 156 B (~39 tok) | 156 B (0%) | 156 B (**0%**) |

---

## Totals

- **All 3 targets**: Raw 2,925 B (~732 tok) → `tkr` 322 B (~81 tok) (**89.0%**) | `rtk` 397 B (~100 tok) (86.4%)



---

## Notes

- Runs against `/tmp/cpp-bench` (25 passing tests, 1 failing test with stdout, repeated GCC warnings).
- All targets use `capture_both: true` so both `stdout` and `stderr` are measured fairly.
- `tkr` collapses passing `ctest` rows and `ninja` build steps while keeping 100% of failures, errors, and grouped compiler warnings.
