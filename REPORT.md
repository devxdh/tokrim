# tokrim (`tkr`) Benchmark Report

This page is generated directly from the saved JSON results in [`scripts/bench/results/`](./scripts/bench/results) by [`scripts/bench/sync_reports.py`](./scripts/bench/sync_reports.py).

- **Est. cost & tokens:** Full multi-turn AI runs, including prompt caching, 5× output pricing, retries, and extra turns.
- **Same-action check:** Whether the model chooses the exact same next step after reading `tkr` output instead of raw output.
- **Single-command cuts:** How much raw terminal text `tkr` removes before the model reads it (not total API bill savings).
- **Live harness runs:** Real sessions run inside developer CLIs (like Antigravity with Gemini Neon High) matching everyday workflows ([`reports/agents/`](./reports/agents/README.md)).

---

## Summary

<!-- BEGIN:TKR_REPORT_OVERVIEW -->
| Test | Scope | `tkr` Result | Accuracy | Details |
| :--- | :--- | :--- | :--- | :--- |
| **Prompting vs. `tkr`** | 12 tasks (3 runs each) | **61.3% cheaper** vs `raw`, **46.5% cheaper** vs `prompt_only` | **32/33** (28/33 `raw`) | [`prompt_vs_tkr.md`](./reports/prompt_vs_tkr.md) |
| **`raw` vs. `rtk` vs. `tkr`** | 14 tasks (Gemini API) | **40.7% saved** vs `raw`, **60.2% less** than `rtk` | **33/35** (0 cut-offs) | [`agent_eval.md`](./reports/agent_eval.md) |
| **Same-action check** | 20 outputs (`temp=0.0`) | **55.8%** fewer prompt tokens | **20/20 (100%)** | [`nap_eval.md`](./reports/nap_eval.md) |
| **Single-command cuts** | 83 commands (15 tools) | **90.9%** smaller output (4.8% `rtk`) | Per-tool reports | [Below](#command-output-cuts) |
| **Live harness runs** | Real CLI sessions (Antigravity + Gemini Neon High, Claude Opus 5.5) | **82.3%** output cut vs 53.8% `rtk` (latest `agy 1.6.4`) | **56/58** facts (no growth) | [`reports/agents/`](./reports/agents/README.md) |
<!-- END:TKR_REPORT_OVERVIEW -->

---

<!-- BEGIN:TKR_PROMPT_EVAL_SUMMARY -->
## Prompting the agent vs. `tkr` (12 tasks, 3 runs each)

Compares bare commands (`raw`), telling the agent to filter output itself with `jq`/`grep`/`head` (`prompt_only`), and `tkr` with no extra prompt instructions. Updated `2026-12-25 13:43 UTC` on `gemini-3.1-flash-lite-preview`; cost uses cache-aware Claude Sonnet 4 pricing (5× output weight).

`tkr` used **80.4% fewer tokens** and was **61.3% cheaper** than `raw`, and used **68.1% fewer tokens** and was **46.5% cheaper** than `prompt_only` (10 wins, 2 ties, 0 losses; Wilcoxon `n=10`, `p=0.0059`).

| Mode | Total Tokens | Output Tokens (5×) | Est. Cost | Median / Task | Turns | Failed Commands | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 318,373 | 3,080 | $0.3201 | $0.0148 | 62 | 7 | 28/33 |
| `prompt_only` | 195,504 (38.6% saved) | 3,456 | $0.2319 (27.6% cheaper) | $0.0100 | 62 | 4 | 33/33 |
| **`tkr`** | **62,416 (80.4% saved)** | **2,953** | **$0.1240 (61.3% cheaper)** | **$0.0083** | **58** | **3** | **32/33** |

[Per-task results and command logs (`reports/prompt_vs_tkr.md`)](./reports/prompt_vs_tkr.md)
<!-- END:TKR_PROMPT_EVAL_SUMMARY -->

---

<!-- BEGIN:TKR_AGENT_EVAL_TABLE -->
## Multi-turn coding tasks: `raw` vs. `rtk` vs. `tkr` (14 tasks)

`tkr` used **40.7% fewer total API tokens than `raw`** (128,683 vs 217,054) and **60.2% fewer than `rtk`** (323,661), with **87.2%** smaller command output, 1 repeated call, and 0 cut-off outputs.

| Mode | Total Tokens | Output Cut | Turns | Commands | Repeated | Failed | Cut-offs | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 217,054 | 0.0% | 44 | 56 | 1 | 1 | 13 | 31/35 |
| `rtk` | 323,661 (49.1% more) | 12.3% (1,615,510 B) | 57 | 56 | 2 | 4 | 12 | 32/35 |
| **`tkr`** | **128,683 (40.7% saved)** | **87.2% (235,439 B)** | **43** | **54** | **1** | **1** | **0** | **33/35** |

[Full run logs (`reports/agent_eval.md`)](./reports/agent_eval.md) · [Back to `README.md`](./README.md)
<!-- END:TKR_AGENT_EVAL_TABLE -->

---

<!-- BEGIN:TKR_NAP_SUMMARY -->
## Same-action accuracy check (20 scenarios)

Checks whether the model picks the exact same next step after reading `tkr` output instead of raw output (`gemini-3.1-flash-lite-preview`, `temperature=0.0`, updated `2026-12-25`).

| Scenarios | Exact Match | Raw Size | `tkr` Size (Cut) | Prompt Tokens (Cut) | Full Report |
| ---: | ---: | ---: | ---: | ---: | :--- |
| 20 | **20/20 (100.0%)** | 39,572 B | 20,337 B (**48.6%**) | 18,729 → 8,269 (**55.8%**) | [`reports/nap_eval.md`](./reports/nap_eval.md) |
<!-- END:TKR_NAP_SUMMARY -->

---

## Command Output Cuts

Every command is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

<!-- BEGIN:TKR_BENCH_TABLE -->
| Tool | Commands | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** | Report |
| :--- | ---: | ---: | ---: | ---: | :--- |
| `gh` | 10 | 292,027 B (~73,007 tok) | 282,502 B (3.3%) | 46,649 B (**84.0%**) | [`reports/gh.md`](./reports/gh.md) |
| `curl_wget` | 7 | 2,204,862 B (~551,216 tok) | 2,204,856 B (0.0%) | 108,569 B (**95.1%**) | [`reports/curl_wget.md`](./reports/curl_wget.md) |
| `kubectl` | 8 | 179,426 B (~44,857 tok) | 178,216 B (0.7%) | 36,395 B (**79.7%**) | [`reports/kubectl.md`](./reports/kubectl.md) |
| `glab` | 7 | 63,431 B (~15,858 tok) | 59,943 B (5.5%) | 37,444 B (**41.0%**) | [`reports/glab.md`](./reports/glab.md) |
| `docker` | 7 | 14,872 B (~3,718 tok) | 14,284 B (4.0%) | 4,485 B (**69.8%**) | [`reports/docker.md`](./reports/docker.md) |
| `git` | 6 | 228,875 B (~57,219 tok) | 151,149 B (34.0%) | 36,033 B (**84.3%**) | [`reports/git.md`](./reports/git.md) |
| `pytest` | 4 | 1,288 B (~322 tok) | 596 B (53.7%) | 88 B (**93.2%**) | [`reports/pytest.md`](./reports/pytest.md) |
| `cargo` | 4 | 92,322 B (~23,081 tok) | 73,994 B (19.9%) | 4,389 B (**95.2%**) | [`reports/cargo.md`](./reports/cargo.md) |
| `jstest` | 4 | 5,071 B (~1,268 tok) | 3,352 B (33.9%) | 1,730 B (**65.9%**) | [`reports/jstest.md`](./reports/jstest.md) |
| `jsdiag` | 4 | 34,396 B (~8,599 tok) | 34,472 B (0.2% larger) | 2,547 B (**92.6%**) | [`reports/jsdiag.md`](./reports/jsdiag.md) |
| `jspkg` | 5 | 2,727 B (~682 tok) | 2,693 B (1.2%) | 1,311 B (**51.9%**) | [`reports/jspkg.md`](./reports/jspkg.md) |
| `go` | 5 | 4,402 B (~1,101 tok) | 1,032 B (76.6%) | 850 B (**80.7%**) | [`reports/go.md`](./reports/go.md) |
| `pytool` | 5 | 8,088 B (~2,022 tok) | 4,047 B (50.0%) | 2,511 B (**69.0%**) | [`reports/pytool.md`](./reports/pytool.md) |
| `cpp` | 2 | 2,779 B (~695 tok) | 251 B (91.0%) | 115 B (**95.9%**) | [`reports/cpp.md`](./reports/cpp.md) |
| `fs` | 5 | 35,674 B (~8,919 tok) | 8,039 B (77.5%) | 6,184 B (**82.7%**) | [`reports/fs.md`](./reports/fs.md) |

**Combined (83 targets):** Raw 3,170,240 B (~792,560 tok) → `tkr` 289,300 B (~72,325 tok) (**90.9%**) | `rtk` 3,019,426 B (~754,857 tok) (4.8%)

**Where both `rtk` and `tkr` succeeded (81 targets):** Raw 3,161,235 B (~790,309 tok) → `tkr` 282,334 B (~70,584 tok) (**91.1%**) | `rtk` 3,019,426 B (~754,857 tok) (4.5%)
<!-- END:TKR_BENCH_TABLE -->

---

## Browse by Tool

<!-- BEGIN:TKR_TOOL_LINKS -->
- [GitHub CLI (`gh`) Benchmark Report](./reports/gh.md) — 10 targets, **84.0%** saved
- [HTTP (`curl` & `wget`) Benchmark Report](./reports/curl_wget.md) — 7 targets, **95.1%** saved
- [Kubernetes (`kubectl`) Benchmark Report](./reports/kubectl.md) — 8 targets, **79.7%** saved
- [GitLab CLI (`glab`) Benchmark Report](./reports/glab.md) — 7 targets, **41.0%** saved
- [Docker CLI (`docker`) Benchmark Report](./reports/docker.md) — 7 targets, **69.8%** saved
- [Git CLI (`git`) Benchmark Report](./reports/git.md) — 6 targets, **84.3%** saved
- [Pytest (`pytest`) Benchmark Report](./reports/pytest.md) — 4 targets, **93.2%** saved
- [Cargo (`cargo`) Benchmark Report](./reports/cargo.md) — 4 targets, **95.2%** saved
- [JS/TS Test Runners (`bun test` & `node --test`) Benchmark Report](./reports/jstest.md) — 4 targets, **65.9%** saved
- [JS/TS Diagnostics (`tsc`, `eslint`, `biome`, `prettier`) Benchmark Report](./reports/jsdiag.md) — 4 targets, **92.6%** saved
- [JS/TS Runners, Package Ops & Bundlers Benchmark Report](./reports/jspkg.md) — 5 targets, **51.9%** saved
- [Go (`go test`, `go vet`, `go build`) Benchmark Report](./reports/go.md) — 5 targets, **80.7%** saved
- [Python Lint & Env (`ruff`, `mypy`, `pip`, `uv`) Benchmark Report](./reports/pytool.md) — 5 targets, **69.0%** saved
- [C/C++ Build & Test (`ninja`, `ctest`) Benchmark Report](./reports/cpp.md) — 2 targets, **95.9%** saved
- [Search & Filesystem Utilities (`rg`, `grep`, `find`, `ls`, `tree`) Benchmark Report](./reports/fs.md) — 5 targets, **82.7%** saved
<!-- END:TKR_TOOL_LINKS -->

## Live Agent Harness Reports (`reports/agents/`)

- [Antigravity (`agy 1.6.4` · Gemini Neon High, `rtk 1.4.0` vs `tkr 1.30.2`, 38 commands + 4 live sessions)](./reports/agents/AGY_GEMINI_NEON_HIGH_TEST.md) — **82.3%** vs **53.8%**, **56/58** facts · [log](./reports/agents/AGY_GEMINI_NEON_HIGH_LOG.md)
- [Antigravity (Claude Opus 5.5, `rtk 1.4.0` vs `tkr 1.22.0`, 37 commands)](./reports/agents/AGY_CLAUDE_OPUS_TEST.md) — **87.8%** vs **58.5%** · [log](./reports/agents/AGY_CLAUDE_OPUS_LOG.md)
- [All agent reports](./reports/agents/README.md) · run your own with [`.agents/skills/agent-benchmark/SKILL.md`](./.agents/skills/agent-benchmark/SKILL.md)
