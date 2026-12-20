# `tokrim` (`tkr`) Benchmark Report

**Generated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.1.0`, `rtk 1.3.0`  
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
| `gh` | 10 | 292,060 B (~73,015 tok) | 282,522 B (3.3%) | 49,400 B (**83.1%**) | [`reports/gh.md`](./reports/gh.md) |
| `curl_wget` | 7 | 2,159,370 B (~539,843 tok) | 2,159,365 B (0.0%) | 110,478 B (**94.9%**) | [`reports/curl_wget.md`](./reports/curl_wget.md) |
| `kubectl` | 8 | 162,385 B (~40,597 tok) | 161,355 B (0.6%) | 42,679 B (**73.7%**) | [`reports/kubectl.md`](./reports/kubectl.md) |
| `glab` | 7 | 67,457 B (~16,865 tok) | 64,023 B (5.1%) | 38,267 B (**43.3%**) | [`reports/glab.md`](./reports/glab.md) |
| `docker` | 7 | 14,728 B (~3,682 tok) | 14,247 B (3.3%) | 6,859 B (**53.4%**) | [`reports/docker.md`](./reports/docker.md) |
| `git` | 6 | 182,728 B (~45,682 tok) | 113,205 B (38.0%) | 34,689 B (**81.0%**) | [`reports/git.md`](./reports/git.md) |
| `pytest` | 4 | 18,037 B (~4,510 tok) | 860 B (95.2%) | 1,421 B (**92.1%**) | [`reports/pytest.md`](./reports/pytest.md) |
| `cargo` | 4 | 38,007 B (~9,502 tok) | 28,700 B (24.5%) | 2,065 B (**94.6%**) | [`reports/cargo.md`](./reports/cargo.md) |
| `jstest` | 4 | 5,200 B (~1,300 tok) | 3,354 B (35.5%) | 1,730 B (**66.7%**) | [`reports/jstest.md`](./reports/jstest.md) |
| `jsdiag` | 4 | 34,396 B (~8,599 tok) | 34,472 B (-0.2%) | 2,547 B (**92.6%**) | [`reports/jsdiag.md`](./reports/jsdiag.md) |

**Combined (61 targets):** Raw 2,974,368 B (~743,592 tok) → `tkr` 290,135 B (~72,534 tok) (**90.2%**) | `rtk` 2,862,103 B (~715,526 tok) (3.8%)

**Where both `rtk` and `tkr` succeeded (59 targets):** Raw 2,965,479 B (~741,370 tok) → `tkr` 283,282 B (~70,821 tok) (**90.4%**) | `rtk` 2,862,103 B (~715,526 tok) (3.5%)

---

## Per-Tool Reports

- [GitHub CLI (`gh`) Benchmark Report](./reports/gh.md) — 10 targets, **83.1%** saved
- [HTTP (`curl` & `wget`) Benchmark Report](./reports/curl_wget.md) — 7 targets, **94.9%** saved
- [Kubernetes (`kubectl`) Benchmark Report](./reports/kubectl.md) — 8 targets, **73.7%** saved
- [GitLab CLI (`glab`) Benchmark Report](./reports/glab.md) — 7 targets, **43.3%** saved
- [Docker CLI (`docker`) Benchmark Report](./reports/docker.md) — 7 targets, **53.4%** saved
- [Git CLI (`git`) Benchmark Report](./reports/git.md) — 6 targets, **81.0%** saved
- [Pytest (`pytest`) Benchmark Report](./reports/pytest.md) — 4 targets, **92.1%** saved
- [Cargo (`cargo`) Benchmark Report](./reports/cargo.md) — 4 targets, **94.6%** saved
- [JS/TS Test Runners (`bun test` & `node --test`) Benchmark Report](./reports/jstest.md) — 4 targets, **66.7%** saved
- [JS/TS Diagnostics (`tsc`, `eslint`, `biome`, `prettier`) Benchmark Report](./reports/jsdiag.md) — 4 targets, **92.6%** saved
