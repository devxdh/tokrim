# Cargo (`cargo`) Benchmark Report

**Generated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.2.0`, `rtk 1.3.0`  
**Token estimate:** `~4 bytes/token` (`ceil(bytes / 4)`). Every run is piped (`| cat`) to match how AI agents capture `stdout`.

---

## Results

| Category | Command | Raw (Est. Tok) | `rtk` (Cut) | `tkr` (Cut) |
| :--- | :--- | ---: | ---: | ---: |
| `cargo-test` | `cargo test --locked` | 7,024 B (~1,756 tok) | 51 B (99%) | 204 B (**97%**) |
| `cargo-test` | `cargo test --locked --test router_and_cli_tests` | 1,666 B (~417 tok) | 39 B (97%) | 14 B (**99%**) |
| `cargo-test` | `cargo test --locked --test transformer_text_tests` | 2,035 B (~509 tok) | 39 B (98%) | 14 B (**99%**) |
| `cargo-fmt` | `cargo fmt --all -- --check` | 30,671 B (~7,668 tok) | 30,671 B (0%) | 1,992 B (**93%**) |

---

## Totals

- **All 4 targets**: Raw 41,396 B (~10,349 tok) → `tkr` 2,224 B (~556 tok) (**94.6%**) | `rtk` 30,800 B (~7,700 tok) (25.6%)

---

## End-to-End Agent Eval (Real Gemini API Tokens)

### Cargo Workspace Test & Lint Checks (3 commands) (`cargo_workspace_ops`)

| Mode | API Tokens (vs `raw`) | Turns | Repeated | Failed | Harness Spills | Isolated Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 10,541 (baseline) | 2 | 0 | 1 | 1 | 0.0% | 3/3 |
| `rtk` | 7,878 (**25.3%**) | 2 | 0 | 1 | 1 | 17.8% | 0/3 |
| `tkr` | 2,747 (**73.9%**) | 2 | 0 | 1 | 0 | 94.2% | 0/3 |

Full trace: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs against the `tokrim` workspace itself (`cargo test`, `check`, `clippy`, `fmt --check`).
- `tkr cargo` compacts both `stdout` (test runner output) and `stderr` (compiler progress and warnings) while preserving 100% of errors, spans, and failing test output.
- `run.py` measures `stdout` bytes; `cargo check`/`clippy` write compiler progress to `stderr`, which `tkr` also compacts live.
