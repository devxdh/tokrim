# Cargo (`cargo`) Benchmark Report

**Updated:** 2026-12-25  
**Environment:** Linux (x86_64), `tkr 1.27.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `cargo-test` | `cargo test --locked` | 14,664 B (~3,666 tok) | 53 B (99%) | 136 B (**99%**) |
| `cargo-test` | `cargo test --locked --test router_and_cli_tests` | 1,782 B (~446 tok) | 39 B (97%) | 24 B (**98%**) |
| `cargo-test` | `cargo test --locked --test transformer_text_tests` | 2,013 B (~504 tok) | 39 B (98%) | 24 B (**98%**) |
| `cargo-fmt` | `cargo fmt --all -- --check` | 73,863 B (~18,466 tok) | 73,863 B (0%) | 4,205 B (**94%**) |

---

## Totals

- **All 4 targets**: Raw 92,322 B (~23,081 tok) → `tkr` 4,389 B (~1,098 tok) (**95.2%**) | `rtk` 73,994 B (~18,499 tok) (19.9%)

---

## Full AI Agent Run (Gemini API)

### Cargo Workspace Test & Lint Checks (3 commands) (`cargo_workspace_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 13,588 (baseline) | 2 | 0 | 1 | 1 | 0.0% | 3/3 |
| `rtk` | 8,027 (**40.9%**) | 2 | 0 | 1 | 1 | 18.6% | 3/3 |
| `tkr` | 3,874 (**71.5%**) | 2 | 0 | 1 | 0 | 95.0% | 3/3 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs against the `tokrim` workspace itself (`cargo test`, `check`, `clippy`, `fmt --check`).
- `tkr cargo` compacts both `stdout` (test runner output) and `stderr` (compiler progress and warnings) while preserving 100% of errors, spans, and failing test output.
- `run.py` measures `stdout` bytes; `cargo check`/`clippy` write compiler progress to `stderr`, which `tkr` also compacts live.
