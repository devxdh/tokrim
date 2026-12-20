# Kubernetes (`kubectl`) Benchmark Report

**Generated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.1.0`, `rtk 1.3.0`  
**Token estimate:** `~4 bytes/token` (`ceil(bytes / 4)`). Every run is piped (`| cat`) to match how AI agents capture `stdout`.

---

## Results

| Category | Command | Raw (Est. Tok) | `rtk` (Cut) | `tkr` (Cut) |
| :--- | :--- | ---: | ---: | ---: |
| `k8s-table` | `kubectl get pods -A` | 1,040 B (~260 tok) | 10 B (99%) | 694 B (**33%**) |
| `k8s-wide` | `kubectl get pods -A -o wide` | 1,699 B (~425 tok) | 1,699 B (0%) | 1,254 B (**26%**) |
| `k8s-all` | `kubectl get all -A` | 2,377 B (~595 tok) | 2,377 B (0%) | 1,643 B (**30%**) |
| `k8s-json` | `kubectl get pods -A -o json` | 118,159 B (~29,540 tok) | 118,159 B (0%) | 18,893 B (**84%**) |
| `k8s-json` | `kubectl get deployments -A -o json` | 17,943 B (~4,486 tok) | 17,943 B (0%) | 5,477 B (**69%**) |
| `k8s-desc` | `kubectl describe node` | 4,985 B (~1,247 tok) | 4,985 B (0%) | 3,917 B (**21%**) |
| `k8s-events` | `kubectl events -A` | 8,628 B (~2,157 tok) | 8,628 B (0%) | 6,464 B (**25%**) |
| `k8s-meta` | `kubectl api-resources` | 7,554 B (~1,889 tok) | 7,554 B (0%) | 4,337 B (**42%**) |

---

## Totals

- **All 8 targets**: Raw 162,385 B (~40,597 tok) → `tkr` 42,679 B (~10,670 tok) (**73.7%**) | `rtk` 161,355 B (~40,339 tok) (0.6%)

---

## End-to-End Agent Eval (Real Gemini API Tokens)

### Kubernetes Cluster Inspection (`kubectl`) (`kubectl_cluster_ops`)

| Mode | API Tokens (vs `raw`) | Turns | Repeated | Failed | Harness Spills | Isolated Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 10,708 (baseline) | 2 | 0 | 0 | 0 | 0.0% | — |
| `rtk` | 10,445 (**2.5%**) | 2 | 0 | 0 | 0 | 2.6% | — |
| `tkr` | 9,249 (**13.6%**) | 2 | 0 | 0 | 0 | 47.5% | — |

Full trace: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Skipped automatically when no Kubernetes cluster is reachable.
- `-o json` uses `JsonProfile::Kubernetes` to strip `managedFields`, `last-applied-configuration`, `uid`, `resourceVersion`, and empty fields while keeping `stdout` valid JSON.
- `describe` collapses `Key:   Value` padding, omits `<none>`/`<unset>` leaf fields and `last-applied-configuration`, and compacts `Conditions:`/`Events:` tables.
- Space-padded tables (`get`, `events`, `top`, `api-resources`) collapse multi-space padding into ` | ` while keeping single spaces inside cells.
