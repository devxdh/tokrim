# Cargo (`cargo`) Benchmark Report

**Updated:** 2026-12-22  
**Environment:** Linux (x86_64), `tkr 1.13.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `cargo-test` | `cargo test --locked` | 9,934 B (~2,484 tok) | 53 B (99%) | 323 B (**96%**) |
| `cargo-test` | `cargo test --locked --test router_and_cli_tests` | 1,718 B (~430 tok) | 39 B (97%) | 14 B (**99%**) |
| `cargo-test` | `cargo test --locked --test transformer_text_tests` | 1,846 B (~462 tok) | 39 B (97%) | 14 B (**99%**) |
| `cargo-fmt` | `cargo fmt --all -- --check` | 43,979 B (~10,995 tok) | 43,979 B (0%) | 2,897 B (**93%**) |

---

## Totals

- **All 4 targets**: Raw 57,477 B (~14,370 tok) → `tkr` 3,248 B (~812 tok) (**94.3%**) | `rtk` 44,110 B (~11,028 tok) (23.3%)



---

## Notes

- Runs against the `tokrim` workspace itself (`cargo test`, `check`, `clippy`, `fmt --check`).
- `tkr cargo` compacts both `stdout` (test runner output) and `stderr` (compiler progress and warnings) while preserving 100% of errors, spans, and failing test output.
- `run.py` measures `stdout` bytes; `cargo check`/`clippy` write compiler progress to `stderr`, which `tkr` also compacts live.
