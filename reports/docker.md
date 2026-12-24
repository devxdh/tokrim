# Docker CLI (`docker`) Benchmark Report

**Updated:** 2026-12-24  
**Environment:** Linux (x86_64), `tkr 1.24.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `docker-info` | `docker info` | 1,553 B (~389 tok) | 1,553 B (0%) | 1,063 B (**31%**) |
| `docker-json` | `docker info --format json` | 10,423 B (~2,606 tok) | 10,423 B (0%) | 2,595 B (**75%**) |
| `docker-ps` | `docker ps -a` | 71 B (~18 tok) | 20 B (71%) | 13 B (**81%**) |
| `docker-img` | `docker images` | 680 B (~170 tok) | 143 B (78%) | 166 B (**75%**) |
| `docker-net` | `docker network ls` | 205 B (~52 tok) | 205 B (0%) | 181 B (**11%**) |
| `docker-vol` | `docker volume ls` | 1,658 B (~415 tok) | 1,658 B (0%) | 103 B (**93%**) |
| `docker-df` | `docker system df` | 282 B (~71 tok) | 282 B (0%) | 203 B (**28%**) |

---

## Totals

- **All 7 targets**: Raw 14,872 B (~3,718 tok) → `tkr` 4,324 B (~1,081 tok) (**70.9%**) | `rtk` 14,284 B (~3,571 tok) (4.0%)



---

## Notes

- Skipped automatically when no Docker daemon is reachable.
- `inspect` and `--format json` use `JsonProfile::Docker` to strip `GraphDriver` overlay paths, zero resource limits, and default-false state/config flags while preserving `ExitCode` and `Error`.
- `logs` / `compose logs` use `LogsTransformer` (bypassed on `-f`/`--follow`), `info` uses `DescribeTransformer`, and `ps`/`images`/`network ls`/`system df` use `ListTransformer`.
