# Cargo (`cargo`) Benchmark Report

**Updated:** 2026-12-27  
**Environment:** Linux (x86_64), `tkr 1.33.1`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `cargo-test` | `cargo test --locked` | 20,566 B (~5,142 tok) | 52 B (99%) | 561 B (**97%**) |
| `cargo-test` | `cargo test --locked --test offline cli::router_and_cli` | 2,351 B (~588 tok) | 57 B (97%) | 24 B (**98%**) |
| `cargo-test` | `cargo test --locked --test offline transformers::text` | 3,303 B (~826 tok) | 57 B (98%) | 24 B (**99%**) |
| `cargo-fmt` | `cargo fmt --all -- --check` | 88,950 B (~22,238 tok) | 88,950 B (0%) | 4,582 B (**94%**) |

---

## Totals

- **All 4 targets**: Raw 115,170 B (~28,793 tok) → `tkr` 5,191 B (~1,298 tok) (**95.5%**) | `rtk` 89,116 B (~22,279 tok) (22.6%)

---

## Full AI Agent Run (Gemini API)

### Cargo Workspace Test & Lint Checks (3 commands) (`cargo_workspace_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 15,957 (baseline) | 2 | 0 | 2 | 1 | 0.0% | 3/3 |
| `rtk` | 9,166 (**42.6%**) | 2 | 0 | 2 | 1 | 18.9% | 3/3 |
| `tkr` | 5,471 (**65.7%**) | 2 | 0 | 2 | 0 | 91.7% | 3/3 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs against the `tokrim` workspace itself (`cargo test`, `check`, `clippy`, `fmt --check`).
- `tkr cargo` compacts both `stdout` (test runner output) and `stderr` (compiler progress and warnings) while preserving 100% of errors, spans, and failing test output.
- `run.py` measures `stdout` bytes; `cargo check`/`clippy` write compiler progress to `stderr`, which `tkr` also compacts live.
