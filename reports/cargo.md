# Cargo (`cargo`) Benchmark Report

**Updated:** 2026-12-24  
**Environment:** Linux (x86_64), `tkr 1.24.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `cargo-test` | `cargo test --locked` | 13,647 B (~3,412 tok) | 53 B (99%) | 159 B (**98%**) |
| `cargo-test` | `cargo test --locked --test router_and_cli_tests` | 1,718 B (~430 tok) | 39 B (97%) | 24 B (**98%**) |
| `cargo-test` | `cargo test --locked --test transformer_text_tests` | 2,013 B (~504 tok) | 39 B (98%) | 24 B (**98%**) |
| `cargo-fmt` | `cargo fmt --all -- --check` | 68,650 B (~17,163 tok) | 68,650 B (0%) | 4,039 B (**94%**) |

---

## Totals

- **All 4 targets**: Raw 86,028 B (~21,507 tok) → `tkr` 4,246 B (~1,062 tok) (**95.1%**) | `rtk` 68,781 B (~17,196 tok) (20.0%)



---

## Notes

- Runs against the `tokrim` workspace itself (`cargo test`, `check`, `clippy`, `fmt --check`).
- `tkr cargo` compacts both `stdout` (test runner output) and `stderr` (compiler progress and warnings) while preserving 100% of errors, spans, and failing test output.
- `run.py` measures `stdout` bytes; `cargo check`/`clippy` write compiler progress to `stderr`, which `tkr` also compacts live.
