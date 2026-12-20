# `tokrim` (`tkr`) Benchmark Report

**Generated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.1.0`, `rtk 1.3.0`  
**Generator:** [`scripts/bench/run.py`](./scripts/bench/run.py) (from [`scripts/bench/targets.json`](./scripts/bench/targets.json) and [`scripts/bench/template.md`](./scripts/bench/template.md))  
**Token estimate:** `~4 bytes/token` (`ceil(bytes / 4)`). Every run is piped (`| cat`) to match how AI agents capture `stdout`.

---

## Summary by Tool

| Tool | Targets | Raw (Est. Tok) | `rtk` (Cut) | `tkr` (Cut) | Detailed Report |
| :--- | ---: | ---: | ---: | ---: | :--- |
| `gh` | 10 | 292,060 B (~73,015 tok) | 282,522 B (3.3%) | 49,742 B (**83.0%**) | [`reports/gh.md`](./reports/gh.md) |
| `curl_wget` | 7 | 2,159,370 B (~539,843 tok) | 2,159,365 B (0.0%) | 110,478 B (**94.9%**) | [`reports/curl_wget.md`](./reports/curl_wget.md) |
| `kubectl` | 8 | 162,385 B (~40,597 tok) | 161,355 B (0.6%) | 42,679 B (**73.7%**) | [`reports/kubectl.md`](./reports/kubectl.md) |
| `glab` | 7 | 67,457 B (~16,865 tok) | 64,023 B (5.1%) | 38,267 B (**43.3%**) | [`reports/glab.md`](./reports/glab.md) |
| `docker` | 7 | 14,728 B (~3,682 tok) | 14,247 B (3.3%) | 6,859 B (**53.4%**) | [`reports/docker.md`](./reports/docker.md) |
| `git` | 6 | 182,728 B (~45,682 tok) | 113,205 B (38.0%) | 34,689 B (**81.0%**) | [`reports/git.md`](./reports/git.md) |
| `pytest` | 4 | 18,037 B (~4,510 tok) | 860 B (95.2%) | 1,421 B (**92.1%**) | [`reports/pytest.md`](./reports/pytest.md) |
| `cargo` | 4 | 38,007 B (~9,502 tok) | 28,700 B (24.5%) | 2,065 B (**94.6%**) | [`reports/cargo.md`](./reports/cargo.md) |

**Combined (53 targets):** Raw 2,934,772 B (~733,693 tok) → `tkr` 286,200 B (~71,550 tok) (**90.2%**) | `rtk` 2,824,277 B (~706,070 tok) (3.8%)

**Where both `rtk` and `tkr` succeeded (51 targets):** Raw 2,925,883 B (~731,471 tok) → `tkr` 279,347 B (~69,837 tok) (**90.5%**) | `rtk` 2,824,277 B (~706,070 tok) (3.5%)

---

## Per-Tool Reports

- [GitHub CLI (`gh`) Benchmark Report](./reports/gh.md) — 10 targets, **83.0%** saved
- [HTTP (`curl` & `wget`) Benchmark Report](./reports/curl_wget.md) — 7 targets, **94.9%** saved
- [Kubernetes (`kubectl`) Benchmark Report](./reports/kubectl.md) — 8 targets, **73.7%** saved
- [GitLab CLI (`glab`) Benchmark Report](./reports/glab.md) — 7 targets, **43.3%** saved
- [Docker CLI (`docker`) Benchmark Report](./reports/docker.md) — 7 targets, **53.4%** saved
- [Git CLI (`git`) Benchmark Report](./reports/git.md) — 6 targets, **81.0%** saved
- [Pytest (`pytest`) Benchmark Report](./reports/pytest.md) — 4 targets, **92.1%** saved
- [Cargo (`cargo`) Benchmark Report](./reports/cargo.md) — 4 targets, **94.6%** saved
