# Docker CLI (`docker`) Benchmark Report

**Updated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.5.0`, `rtk 1.3.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `docker-info` | `docker info` | 1,552 B (~388 tok) | 1,552 B (0%) | 1,535 B (**1%**) |
| `docker-json` | `docker info --format json` | 10,422 B (~2,606 tok) | 10,422 B (0%) | 2,594 B (**75%**) |
| `docker-ps` | `docker ps -a` | 71 B (~18 tok) | 20 B (71%) | 71 B (**0%**) |
| `docker-img` | `docker images` | 544 B (~136 tok) | 114 B (79%) | 520 B (**4%**) |
| `docker-net` | `docker network ls` | 205 B (~52 tok) | 205 B (0%) | 205 B (**0%**) |
| `docker-vol` | `docker volume ls` | 1,658 B (~415 tok) | 1,658 B (0%) | 1,658 B (**0%**) |
| `docker-df` | `docker system df` | 276 B (~69 tok) | 276 B (0%) | 276 B (**0%**) |

---

## Totals

- **All 7 targets**: Raw 14,728 B (~3,682 tok) → `tkr` 6,859 B (~1,715 tok) (**53.4%**) | `rtk` 14,247 B (~3,562 tok) (3.3%)

---

## Full AI Agent Run (Gemini API)

### Docker Daemon & Container Runtime Inspection (6 commands) (`docker_runtime_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,147 (baseline) | 2 | 0 | 0 | 0 | 0.0% | 1/2 |
| `rtk` | 6,099 (**0.8%**) | 2 | 0 | 0 | 0 | 3.7% | 1/2 |
| `tkr` | 3,731 (**39.3%**) | 2 | 0 | 0 | 0 | 60.2% | 1/2 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Skipped automatically when no Docker daemon is reachable.
- `inspect` and `--format json` use `JsonProfile::Docker` to strip `GraphDriver` overlay paths, zero resource limits, and default-false state/config flags while preserving `ExitCode` and `Error`.
- `logs` / `compose logs` use `LogsTransformer` (bypassed on `-f`/`--follow`), `info` uses `DescribeTransformer`, and `ps`/`images`/`network ls`/`system df` use `ListTransformer`.
