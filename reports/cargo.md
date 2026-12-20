# Cargo (`cargo`) Benchmark Report

**Updated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.5.0`, `rtk 1.3.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `cargo-test` | `cargo test --locked` | 7,775 B (~1,944 tok) | 52 B (99%) | 226 B (**97%**) |
| `cargo-test` | `cargo test --locked --test router_and_cli_tests` | 1,382 B (~346 tok) | 39 B (97%) | 14 B (**98%**) |
| `cargo-test` | `cargo test --locked --test transformer_text_tests` | 1,528 B (~382 tok) | 39 B (97%) | 14 B (**99%**) |
| `cargo-fmt` | `cargo fmt --all -- --check` | 32,177 B (~8,045 tok) | 32,177 B (0%) | 2,260 B (**92%**) |

---

## Totals

- **All 4 targets**: Raw 42,862 B (~10,716 tok) → `tkr` 2,514 B (~629 tok) (**94.1%**) | `rtk` 32,307 B (~8,077 tok) (24.6%)

---

## Full AI Agent Run (Gemini API)

### Cargo Workspace Test & Lint Checks (3 commands) (`cargo_workspace_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 10,962 (baseline) | 2 | 0 | 1 | 1 | 0.0% | 2/3 |
| `rtk` | 7,888 (**28.0%**) | 2 | 0 | 1 | 1 | 19.3% | 0/3 |
| `tkr` | 2,933 (**73.2%**) | 2 | 0 | 1 | 0 | 93.8% | 0/3 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs against the `tokrim` workspace itself (`cargo test`, `check`, `clippy`, `fmt --check`).
- `tkr cargo` compacts both `stdout` (test runner output) and `stderr` (compiler progress and warnings) while preserving 100% of errors, spans, and failing test output.
- `run.py` measures `stdout` bytes; `cargo check`/`clippy` write compiler progress to `stderr`, which `tkr` also compacts live.
