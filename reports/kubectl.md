# Kubernetes (`kubectl`) Benchmark Report

**Updated:** 2026-12-21  
**Environment:** Linux (x86_64), `tkr 1.5.0`, `rtk 1.3.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `k8s-table` | `kubectl get pods -A` | 1,286 B (~322 tok) | 76 B (94%) | 772 B (**39%**) |
| `k8s-wide` | `kubectl get pods -A -o wide` | 2,044 B (~511 tok) | 2,044 B (0%) | 1,415 B (**30%**) |
| `k8s-all` | `kubectl get all -A` | 2,939 B (~735 tok) | 2,939 B (0%) | 1,904 B (**35%**) |
| `k8s-json` | `kubectl get pods -A -o json` | 126,183 B (~31,546 tok) | 126,183 B (0%) | 7,740 B (**93%**) |
| `k8s-json` | `kubectl get deployments -A -o json` | 21,226 B (~5,307 tok) | 21,226 B (0%) | 6,815 B (**67%**) |
| `k8s-desc` | `kubectl describe node` | 5,188 B (~1,297 tok) | 5,188 B (0%) | 4,028 B (**22%**) |
| `k8s-events` | `kubectl events -A` | 13,006 B (~3,252 tok) | 13,006 B (0%) | 9,384 B (**27%**) |
| `k8s-meta` | `kubectl api-resources` | 7,554 B (~1,889 tok) | 7,554 B (0%) | 4,337 B (**42%**) |

---

## Totals

- **All 8 targets**: Raw 179,426 B (~44,857 tok) → `tkr` 36,395 B (~9,099 tok) (**79.7%**) | `rtk` 178,216 B (~44,554 tok) (0.7%)

---

## Full AI Agent Run (Gemini API)

### Kubernetes Cluster Inspection (`kubectl`) (`kubectl_cluster_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 12,417 (baseline) | 2 | 0 | 0 | 0 | 0.0% | — |
| `rtk` | 12,396 (**0.2%**) | 2 | 0 | 0 | 0 | 2.4% | — |
| `tkr` | 10,858 (**12.6%**) | 2 | 0 | 0 | 0 | 46.6% | — |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Skipped automatically when no Kubernetes cluster is reachable.
- `-o json` uses `JsonProfile::Kubernetes` to strip `managedFields`, `last-applied-configuration`, `uid`, `resourceVersion`, and empty fields while keeping `stdout` valid JSON.
- `describe` collapses `Key:   Value` padding, omits `<none>`/`<unset>` leaf fields and `last-applied-configuration`, and compacts `Conditions:`/`Events:` tables.
- Space-padded tables (`get`, `events`, `top`, `api-resources`) collapse multi-space padding into ` | ` while keeping single spaces inside cells.
