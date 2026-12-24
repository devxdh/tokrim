# Cargo (`cargo`) Benchmark Report

**Updated:** 2026-12-24  
**Environment:** Linux (x86_64), `tkr 1.19.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `cargo-test` | `cargo test --locked` | 12,093 B (~3,024 tok) | 53 B (99%) | 249 B (**97%**) |
| `cargo-test` | `cargo test --locked --test router_and_cli_tests` | 1,718 B (~430 tok) | 39 B (97%) | 14 B (**99%**) |
| `cargo-test` | `cargo test --locked --test transformer_text_tests` | 2,013 B (~504 tok) | 39 B (98%) | 14 B (**99%**) |
| `cargo-fmt` | `cargo fmt --all -- --check` | 67,670 B (~16,918 tok) | 67,670 B (0%) | 3,633 B (**94%**) |

---

## Totals

- **All 4 targets**: Raw 83,494 B (~20,874 tok) → `tkr` 3,910 B (~978 tok) (**95.3%**) | `rtk` 67,801 B (~16,951 tok) (18.8%)

---

## Full AI Agent Run (Gemini API)

### Cargo Workspace Test & Lint Checks (3 commands) (`cargo_workspace_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 11,696 (baseline) | 2 | 0 | 1 | 1 | 0.0% | 3/3 |
| `rtk` | 7,873 (**32.7%**) | 2 | 0 | 1 | 1 | 20.7% | 3/3 |
| `tkr` | 3,338 (**71.5%**) | 2 | 0 | 1 | 0 | 93.9% | 3/3 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs against the `tokrim` workspace itself (`cargo test`, `check`, `clippy`, `fmt --check`).
- `tkr cargo` compacts both `stdout` (test runner output) and `stderr` (compiler progress and warnings) while preserving 100% of errors, spans, and failing test output.
- `run.py` measures `stdout` bytes; `cargo check`/`clippy` write compiler progress to `stderr`, which `tkr` also compacts live.
