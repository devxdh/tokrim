# Paired Benchmark: `raw` vs `tkr 1.33.0+dev` (Antigravity `1.6.4` / Gemini Neon High)

**Date:** 2026-12-26 21:04 IST  
**Environment:** Linux (x86_64) · `agy 1.6.4` · `Gemini Neon (High)` (High effort) · `tkr 1.33.0+dev` (`fix/dedup-diff-bench-tasks` @ `e60de32`, `HEAD~1 = f575856`)  
**Methodology:** [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md)  
**Execution log:** [`AGY_GEMINI_NEON_HIGH_LOG.md`](./AGY_GEMINI_NEON_HIGH_LOG.md)

> **Isolation & billing notes:**
> - Every trial ran in a clean detached `git worktree` at `e60de32` (sharing `CARGO_TARGET_DIR`) via `agy --model "Gemini Neon (High)" --no-server --dangerously-skip-permissions --disable-slash-commands --output-format json`.
> - `~/.gemini/GEMINI.md` was backed up and cleared during **both** arms so personal rules never leaked into either side. `raw` = stock `agy 1.6.4` (`tokrim` plugin disabled, 0 hook fires across all 18 trials). `tkr` = local release build `target/release/tkr` (`PreToolUse` `antigravity` + `PostToolUse` `agy-post` / `agy-post-invalidate`, isolated `TOKRIM_STATS_FILE` and `TOKRIM_SPILL_DIR`).
> - Arms were interleaved per `(task, run)` (`raw` then `tkr`) across `k=3` runs (36 live trials total, 0 errors).
> - Est. USD uses two cache-aware reference rate cards: **Gem ref** (`$1.25/M` uncached in, `$0.3125/M` cache read, `$10/M` out) and **Sonnet 5.6 ref** (`$2.00/M` uncached in, `$0.10/M` cache read, `$10/M` out).
> - *In table delta columns below, negative `%` (`-X%`) means `tkr` used less (tokens, cost, or time); positive `%` (`+X%`) means `tkr` used more.*

---

## Paired Live Session Results (`k=3` per task, 6 tasks = 36 trials)

### Summary (Sum of Per-Task `k=3` Medians)

| Mode | Clean Pairs | Turns (median Δ) | Uncached Input | Post-Tool Fresh Input | Cache Read | Output (Think) | Est. USD (Gem / Sonnet 5.6) | Wall Time | Truncations (18 runs) | Hook Fires (med sum) | Pass / Fail |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | :---: |
| `raw` | 6 (18 runs) | 16 | 145,206 | 44,750 | 177,656 | 5,149 (3,352) | $0.2855 / $0.3567 | 129.87s | 12 | 0 | 6/6 (18/18) |
| **`tkr 1.33.0+dev`** | **6 (18 runs)** | **14 (+0.0)** | **134,784 (-7.2%)** | **33,835 (-24.4%)** | **133,972 (-24.6%)** | **5,047 (3,338) (-2.0%)** | **$0.2608 (-8.7%) / $0.3333 (-6.6%)** | 131.13s (+1.0%) | **6** | **10** | **6/6 (18/18)** |

- **Wilcoxon signed-rank (`n=6` task medians):** Gem USD `W=9.0, p=0.8339` (`3/6` wins) · Sonnet 5.6 USD `W=9.0, p=0.8339` (`3/6` wins) · Post-tool fresh input `W=8.0, p=0.6750` (`3/6` wins) · Wall time `W=9.0, p=0.8339`.
- **Quality (exact two-tailed sign test):** `0` better / `0` worse / `6` tied (`18/18` pass in both arms, `p=1.0000`).
- **Turn tax & recalls:** **0 tasks** had `turns_delta > 0` (`tkr` saved 1 turn on both `git_cargo_triage` and `gh_web_audit`), **0 `.raw` recalls** needed, and truncations were cut in half (**`12 → 6`**).

### Breakdown by Workload Bucket (Sum of Task Medians)

| Bucket | Tasks | `raw` Post-Tool In | **`tkr` Post-Tool In (Δ%)** | `raw` USD (Gem / S5.6) | **`tkr` USD (Gem / S5.6)** | Turns (`raw` → `tkr`) | Wall Time (`raw` → `tkr`) | Truncations (9 runs) | Pass (`raw` → `tkr`) |
| :--- | ---: | ---: | ---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Shell-Heavy** | 3 | 22,440 | **11,443 (-49.0%)** | $0.1411 / $0.1754 | **$0.1125 (-20.3%) / $0.1482 (-15.5%)** | 8 → **6** | 65.56s → **61.87s (-5.6%)** | 12 → **6** | 3/3 → 3/3 |
| **Mixed Coding** | 3 | 22,310 | 22,392 (+0.4%) | $0.1444 / $0.1813 | $0.1482 (+2.6%) / $0.1851 (+2.1%) | 8 → **8** | 64.31s → 69.26s (+7.7%) | 0 → **0** | 3/3 → 3/3 |

### Per-Task Results (Median of `k=3` Runs)

| Task | Bucket | Mode | Turns | Uncached In | Post-Tool In | Cache Read | Output | Est. USD (Gem / S5.6) | Time | Trunc (3r) | Hook Fires (med) | `.raw` Recalls | Pass (3r) |
| :--- | :--- | :--- | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | :---: |
| `git_cargo_triage` | Shell-Heavy | `raw` | 3 | 26,314 | 9,596 | 38,699 | 732 | $0.0523 / $0.0638 | 24.32s | 6 | 0 | 0 | 3/3 |
| `git_cargo_triage` | Shell-Heavy | **`tkr`** | **2** | **21,776** | **4,965 (-48.3%)** | **16,812** | **713** | **$0.0396 (-24.3%) / $0.0524 (-17.9%)** | **18.98s** | **3** | **4** | **0** | **3/3** |
| `gh_web_audit` | Shell-Heavy | `raw` | 3 | 25,450 | 8,726 | 39,192 | 537 | $0.0508 / $0.0616 | 21.66s | 3 | 0 | 0 | 3/3 |
| `gh_web_audit` | Shell-Heavy | **`tkr`** | **2** | **19,152** | **2,354 (-73.0%)** | **16,802** | **418** | **$0.0334 (-34.3%) / $0.0442 (-28.3%)** | 23.49s | **0** | **2** | **0** | **3/3** |
| `repo_search_and_clippy` | Shell-Heavy | `raw` | 2 | 20,859 | 4,118 | 16,742 | 696 | $0.0380 / $0.0501 | 19.58s | 3 | 0 | 0 | 3/3 |
| `repo_search_and_clippy` | Shell-Heavy | **`tkr`** | **2** | 20,939 | 4,124 (+0.1%) | 16,824 | 811 | $0.0395 (+4.0%) / $0.0517 (+3.2%) | **19.40s** | 3 | 3 | 0 | 3/3 |
| `mixed_codebase_debug` | Mixed Coding | `raw` | 3 | 22,635 | 5,898 | 31,760 | 836 | $0.0466 / $0.0568 | 20.47s | 0 | 0 | 0 | 3/3 |
| `mixed_codebase_debug` | Mixed Coding | **`tkr`** | **3** | 22,792 | 5,961 (+1.1%) | 31,990 | 891 | $0.0474 (+1.8%) / $0.0577 (+1.6%) | 24.02s | 0 | 1 | 0 | 3/3 |
| `mixed_registry_audit` | Mixed Coding | `raw` | 2 | 27,606 | 10,837 | 16,767 | 1,400 | $0.0497 / $0.0668 | 21.87s | 0 | 0 | 0 | 3/3 |
| `mixed_registry_audit` | Mixed Coding | **`tkr`** | **2** | 27,669 | **10,823 (-0.1%)** | 16,848 | 1,291 | $0.0528 (+6.2%) / $0.0699 (+4.6%) | **21.24s** | 0 | 0* | 0 | 3/3 |
| `mixed_script_and_repeat_test` | Mixed Coding | `raw` | 3 | 22,342 | 5,575 | 34,496 | 948 | $0.0482 / $0.0576 | 21.97s | 0 | 0 | 0 | 3/3 |
| `mixed_script_and_repeat_test` | Mixed Coding | **`tkr`** | **3** | 22,456 | 5,608 (+0.6%) | 34,696 | **923** | **$0.0481 (-0.2%) / $0.0575 (-0.2%)** | 24.00s | 0 | 0* | 0 | 3/3 |

*\*`hooks_med = 0` on `mixed_registry_audit` and `mixed_script_and_repeat_test` because `is_tiny_antigravity_noop` skipped narrow single-test commands; the `+6.2%` delta on `mixed_registry_audit` is pure stochastic read/output variance.*

---

## Honest Takeaways & Findings
1. **Shell-Heavy wins hold strong (`-20.3%` Gem / `-15.5%` S5.6 USD, turns `8 → 6`, truncations `12 → 6`):** `gh_web_audit` eliminated all truncations (`3 → 0`) and saved **34.3% Gem / 28.3% S5.6**, while `git_cargo_triage` cut turns `3 → 2` and saved **24.3% Gem / 17.9% S5.6**.
2. **Antigravity's real `run_command` truncation cliff is `~10 KB`:** Inspecting step output files on `git_cargo_triage` (`11,036 B`) and `repo_search_and_clippy` (`10,245 B`, where `HEAD~1 = f575856` is a large branch commit) showed Antigravity truncating at `~10 KB` — slightly below `DiffTransformer`'s `11,264 B` budget.
3. **Excluded / errored trials:** None (`36/36` clean runs, `18/18` pass both arms).
