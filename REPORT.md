# `tokrim` (`tkr`) Benchmark Report

**Generated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.2.0`, `rtk 1.3.0`  
**Generator:** [`scripts/bench/run.py`](./scripts/bench/run.py) (from [`scripts/bench/results/*.json`](./scripts/bench/results) and `target/agent_eval_results.json`)

> **Why we publish two numbers:** Isolated byte cuts measure how much CLI noise `tkr` strips before it enters context. End-to-end Gemini API tokens measure the *actual* total bill including system prompts, tool schemas, retries, and recovery reads.

---

## Real End-to-End Agentic API Tokens (12 tasks, Gemini API)

**`tkr` saved 28.4% total API tokens vs `raw`** (121,499 vs 169,727) and **66.3% fewer than `rtk`** (360,647) — **0 repeated calls, 0 harness spills**.

| Mode | Total API Tokens (vs `raw`) | Turns | Shell Calls | Repeated | Failed | Harness Spills | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 169,727 (baseline) | 26 | 55 | 0 | 8 | 13 | 26/30 |
| `rtk` | 360,647 (**-112.5%**) | 51 | 71 | 9 | 24 | 12 | 20/30 |
| `tkr` | 121,499 (**28.4%**) | 26 | 55 | 0 | 8 | 0 | 23/30 |

Full command-by-command audit log: [`reports/agent_eval.md`](./reports/agent_eval.md).

---


## Deterministic CLI Output Cuts (Isolated `stdout` / `stderr`)

Token estimate: `~4 bytes/token` (`ceil(bytes / 4)`). Every command runs piped (`| cat`) to match how AI agents capture output.

| Tool | Targets | Raw (Est. Tok) | `rtk` (Cut) | **`tkr` (Cut)** | Detailed Report |
| :--- | ---: | ---: | ---: | ---: | :--- |
| `gh` | 10 | 292,041 B (~73,011 tok) | 282,506 B (3.3%) | 49,381 B (**83.1%**) | [`reports/gh.md`](./reports/gh.md) |
| `curl_wget` | 7 | 2,159,373 B (~539,844 tok) | 2,159,366 B (0.0%) | 110,478 B (**94.9%**) | [`reports/curl_wget.md`](./reports/curl_wget.md) |
| `kubectl` | 8 | 162,385 B (~40,597 tok) | 161,355 B (0.6%) | 42,679 B (**73.7%**) | [`reports/kubectl.md`](./reports/kubectl.md) |
| `glab` | 7 | 67,455 B (~16,864 tok) | 64,023 B (5.1%) | 38,265 B (**43.3%**) | [`reports/glab.md`](./reports/glab.md) |
| `docker` | 7 | 14,728 B (~3,682 tok) | 14,247 B (3.3%) | 6,858 B (**53.4%**) | [`reports/docker.md`](./reports/docker.md) |
| `git` | 6 | 252,207 B (~63,052 tok) | 193,641 B (23.2%) | 65,848 B (**73.9%**) | [`reports/git.md`](./reports/git.md) |
| `pytest` | 4 | 18,037 B (~4,510 tok) | 860 B (95.2%) | 1,421 B (**92.1%**) | [`reports/pytest.md`](./reports/pytest.md) |
| `cargo` | 4 | 41,396 B (~10,349 tok) | 30,800 B (25.6%) | 2,224 B (**94.6%**) | [`reports/cargo.md`](./reports/cargo.md) |
| `jstest` | 4 | 5,145 B (~1,287 tok) | 3,351 B (34.9%) | 1,729 B (**66.4%**) | [`reports/jstest.md`](./reports/jstest.md) |
| `jsdiag` | 4 | 34,396 B (~8,599 tok) | 34,472 B (-0.2%) | 2,547 B (**92.6%**) | [`reports/jsdiag.md`](./reports/jsdiag.md) |

**Combined (61 targets):** Raw 3,047,163 B (~761,791 tok) → `tkr` 321,430 B (~80,358 tok) (**89.5%**) | `rtk` 2,944,621 B (~736,156 tok) (3.4%)

**Where both `rtk` and `tkr` succeeded (59 targets):** Raw 3,038,276 B (~759,569 tok) → `tkr` 314,579 B (~78,645 tok) (**89.6%**) | `rtk` 2,944,621 B (~736,156 tok) (3.1%)

---

## Per-Tool Reports

- [GitHub CLI (`gh`) Benchmark Report](./reports/gh.md) — 10 targets, **83.1%** saved
- [HTTP (`curl` & `wget`) Benchmark Report](./reports/curl_wget.md) — 7 targets, **94.9%** saved
- [Kubernetes (`kubectl`) Benchmark Report](./reports/kubectl.md) — 8 targets, **73.7%** saved
- [GitLab CLI (`glab`) Benchmark Report](./reports/glab.md) — 7 targets, **43.3%** saved
- [Docker CLI (`docker`) Benchmark Report](./reports/docker.md) — 7 targets, **53.4%** saved
- [Git CLI (`git`) Benchmark Report](./reports/git.md) — 6 targets, **73.9%** saved
- [Pytest (`pytest`) Benchmark Report](./reports/pytest.md) — 4 targets, **92.1%** saved
- [Cargo (`cargo`) Benchmark Report](./reports/cargo.md) — 4 targets, **94.6%** saved
- [JS/TS Test Runners (`bun test` & `node --test`) Benchmark Report](./reports/jstest.md) — 4 targets, **66.4%** saved
- [JS/TS Diagnostics (`tsc`, `eslint`, `biome`, `prettier`) Benchmark Report](./reports/jsdiag.md) — 4 targets, **92.6%** saved
