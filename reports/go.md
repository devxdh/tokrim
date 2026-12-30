# Go (`go test`, `go vet`, `go build`) Benchmark Report

**Updated:** 2026-12-27  
**Environment:** Linux (x86_64), `tkr 1.33.3`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `go-test-pass` | `go test -v ./passpkg/...` | 3,056 B (~764 tok) | 33 B (98%) | 24 B (**99%**) |
| `go-test-fail` | `go test -v ./failpkg/...` | 253 B (~64 tok) | 221 B (12%) | 253 B (**0%**) |
| `go-test-all` | `go test ./...` | 535 B (~134 tok) | 403 B (24%) | 404 B (**24%**) |
| `go-vet` | `go vet ./vetpkg/...` | 85 B (~22 tok) | 85 B (0%) | 85 B (**0%**) |
| `go-build-err` | `go build ./builderr/...` | 75 B (~19 tok) | 66 B (12%) | 75 B (**0%**) |

---

## Totals

- **All 5 targets**: Raw 4,004 B (~1,001 tok) → `tkr` 841 B (~211 tok) (**79.0%**) | `rtk` 808 B (~202 tok) (79.8%)



---

## Notes

- Runs against `/tmp/go-bench` (35 passing tests, failing tests with `t.Log`, no-test package, `go vet`, build error).
- All targets use `capture_both: true` so both `stdout` (test output) and `stderr` (build/vet errors) are measured fairly.
- `tkr` drops verbose `=== RUN` / `--- PASS:` / `t.Log` noise on passing tests while keeping 100% of failing test logs, build errors, and `go vet` diagnostics.
