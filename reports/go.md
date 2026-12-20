# Go (`go test`, `go vet`, `go build`) Benchmark Report

**Updated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.5.0`, `rtk 1.3.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `go-test-pass` | `go test -v ./passpkg/...` | 3,220 B (~805 tok) | 33 B (98%) | 24 B (**99%**) |
| `go-test-fail` | `go test -v ./failpkg/...` | 303 B (~76 tok) | 272 B (10%) | 189 B (**37%**) |
| `go-test-all` | `go test ./...` | 658 B (~165 tok) | 515 B (21%) | 447 B (**32%**) |
| `go-vet` | `go vet ./vetpkg/...` | 86 B (~22 tok) | 86 B (0%) | 86 B (**0%**) |
| `go-build-err` | `go build ./builderr/...` | 135 B (~34 tok) | 126 B (6%) | 104 B (**22%**) |

---

## Totals

- **All 5 targets**: Raw 4,402 B (~1,101 tok) → `tkr` 850 B (~213 tok) (**80.7%**) | `rtk` 1,032 B (~258 tok) (76.6%)

---

## Full AI Agent Run (Gemini API)

### Go Tooling (`go test`, `go vet`, `go build`, 5 commands) (`go_suite_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 3,406 (baseline) | 2 | 0 | 4 | 0 | 0.0% | 3/3 |
| `rtk` | 2,087 (**38.7%**) | 2 | 0 | 4 | 0 | 73.7% | 3/3 |
| `tkr` | 2,107 (**38.1%**) | 2 | 0 | 4 | 0 | 88.0% | 3/3 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs against `/tmp/go-bench` (35 passing tests, failing tests with `t.Log`, no-test package, `go vet`, build error).
- All targets use `capture_both: true` so both `stdout` (test output) and `stderr` (build/vet errors) are measured fairly.
- `tkr` drops verbose `=== RUN` / `--- PASS:` / `t.Log` noise on passing tests while keeping 100% of failing test logs, build errors, and `go vet` diagnostics.
