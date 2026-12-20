# Cargo (`cargo`) Benchmark Report

**Generated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.1.0`, `rtk 1.3.0`  
**Token estimate:** `~4 bytes/token` (`ceil(bytes / 4)`). Every run is piped (`| cat`) to match how AI agents capture `stdout`.

---

## Results

| Category | Command | Raw (Est. Tok) | `rtk` (Cut) | `tkr` (Cut) |
| :--- | :--- | ---: | ---: | ---: |
| `cargo-test` | `cargo test --locked` | 6,340 B (~1,585 tok) | 51 B (99%) | 204 B (**96%**) |
| `cargo-test` | `cargo test --locked --test router_and_cli_tests` | 1,355 B (~339 tok) | 39 B (97%) | 14 B (**98%**) |
| `cargo-test` | `cargo test --locked --test transformer_text_tests` | 1,741 B (~436 tok) | 39 B (97%) | 14 B (**99%**) |
| `cargo-fmt` | `cargo fmt --all -- --check` | 28,571 B (~7,143 tok) | 28,571 B (0%) | 1,833 B (**93%**) |

---

## Totals

- **All 4 targets**: Raw 38,007 B (~9,502 tok) → `tkr` 2,065 B (~517 tok) (**94.6%**) | `rtk` 28,700 B (~7,175 tok) (24.5%)

---

## Notes

- Runs against the `tokrim` workspace itself (`cargo test`, `check`, `clippy`, `fmt --check`).
- `tkr cargo` compacts both `stdout` (test runner output) and `stderr` (compiler progress and warnings) while preserving 100% of errors, spans, and failing test output.
- `run.py` measures `stdout` bytes; `cargo check`/`clippy` write compiler progress to `stderr`, which `tkr` also compacts live.
