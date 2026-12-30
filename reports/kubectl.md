# Kubernetes (`kubectl`) Benchmark Report

**Updated:** 2026-12-27  
**Environment:** Linux (x86_64), `tkr 1.33.3`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `k8s-table` | `kubectl get pods -A` | 1,058 B (~265 tok) | 10 B (99%) | 32 B (**96%**) |
| `k8s-wide` | `kubectl get pods -A -o wide` | 1,719 B (~430 tok) | 1,719 B (0%) | 32 B (**98%**) |
| `k8s-all` | `kubectl get all -A` | 2,411 B (~603 tok) | 2,411 B (0%) | 1,012 B (**58%**) |
| `k8s-json` | `kubectl get pods -A -o json` | 118,158 B (~29,540 tok) | 118,158 B (0%) | 4,020 B (**96%**) |
| `k8s-json` | `kubectl get deployments -A -o json` | 17,943 B (~4,486 tok) | 17,943 B (0%) | 5,477 B (**69%**) |
| `k8s-desc` | `kubectl describe node` | 5,007 B (~1,252 tok) | 5,007 B (0%) | 2,956 B (**40%**) |
| `k8s-events` | `kubectl events -A` | 8,981 B (~2,246 tok) | 8,981 B (0%) | 4,590 B (**48%**) |
| `k8s-meta` | `kubectl api-resources` | 7,554 B (~1,889 tok) | 7,554 B (0%) | 1,487 B (**80%**) |

---

## Totals

- **All 8 targets**: Raw 162,831 B (~40,708 tok) → `tkr` 19,606 B (~4,902 tok) (**88.0%**) | `rtk` 161,783 B (~40,446 tok) (0.6%)



---

## Notes

- Skipped automatically when no Kubernetes cluster is reachable.
- `-o json` uses `JsonProfile::Kubernetes` to strip `managedFields`, `last-applied-configuration`, `uid`, `resourceVersion`, and empty fields while keeping `stdout` valid JSON.
- `describe` collapses `Key:   Value` padding, omits `<none>`/`<unset>` leaf fields and `last-applied-configuration`, and compacts `Conditions:`/`Events:` tables.
- Space-padded tables (`get`, `events`, `top`, `api-resources`) collapse multi-space padding into ` | ` while keeping single spaces inside cells.
