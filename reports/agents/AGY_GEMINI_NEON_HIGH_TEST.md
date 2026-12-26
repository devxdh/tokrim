# Paired Benchmark: `raw` vs `tkr 1.32.1` (Antigravity `1.6.4` / Gemini Neon High)

**Date:** 2026-12-26 15:24 IST  
**Environment:** Linux (x86_64) · `agy 1.6.4` · `gemini-4-neon-high` (High effort) · `tkr 1.32.1` · repo `main` (`5d2a11a`, `HEAD~1 = 979ef28`)  
**Methodology:** [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md)  
**Execution log:** [`AGY_GEMINI_NEON_HIGH_LOG.md`](./AGY_GEMINI_NEON_HIGH_LOG.md)

> **Isolation & billing notes:**
> - Every trial ran in a clean detached `git worktree` at `5d2a11a` (sharing `CARGO_TARGET_DIR`) via `agy --model gemini-4-neon-high --no-server --dangerously-skip-permissions --disable-slash-commands --output-format json`.
> - `~/.gemini/GEMINI.md` was backed up and cleared during **both** arms so personal rules never leaked into either side. `raw` = stock `agy 1.6.4` (`tokrim` plugin disabled, 0 hook fires across all 18 trials). `tkr` = `tkr init --agy --hook` as shipped (`tokrim 1.32.1` plugin, slim 1-line rule + `PreToolUse` hook, isolated `TOKRIM_STATS_FILE` and `TOKRIM_SPILL_DIR`).
> - Arms were interleaved per `(task, run)` (`raw` then `tkr`) across `k=3` runs (36 live trials total, 0 errors).
> - `agy --output-format json` reports exact `input_tokens` (uncached), `cache_read_tokens`, `output_tokens`, and `thinking_tokens` (it does not separate `cache_write_tokens` or emit billed USD). Est. USD uses two cache-aware reference rate cards: **Gem ref** (`$1.25/M` uncached in, `$0.3125/M` cache read, `$10/M` out) and **Sonnet 5.6 ref** (`$2.00/M` uncached in, `$0.10/M` cache read, `$10/M` out).
> - *In table delta columns below, negative `%` (`-X%`) means `tkr` used less (tokens, cost, or time); positive `%` (`+X%`) means `tkr` used more.*

---

## Step 0: Transcript Replay (`tkr discover --replay`)

- **Scope:** 664 local session files (last 7 days), `12,781` total tool calls (`4,542` shell commands + `8,239` built-in file tools).
- **Surface ceiling:** **23.2%** of tool calls (`2,964` covered shell calls: `2,346` already wrapped + `618` missed; `1,578` uncovered/skipped shell calls; **`8,239` built-in `Read`/`Edit`/`Grep` calls = `64.5%`** outside shell hooks).
- **Offline replay (24 KB harness cap, $0 cost):** `13,530` tool results replayed (`679` touched by `tkr 1.32.1`), delivered chars `26,041,731 → 24,873,074` (**4% saved**), resend-weighted chars **4% saved**, **`Outputs grown: 0`**, `1,530` outputs already truncated in logs, `133` large reads (`>= 12 KB`).

## Step 1: Wiring Check (`mixed_codebase_debug`, `k=1`)

- `raw` (`2e43a442`): 3 model turns, `22,620` uncached in, `31,827` cache read, `890` out, `$0.0471` Gem ref, **0 hook fires**, `0` stats rows, 3/3 facts, `35.24s`.
- `tkr 1.32.1` (`89f3cf11`): 3 model turns, `22,792` uncached in, `31,985` cache read, `943` out, `$0.0479` Gem ref, **1 hook fire** (`rg` wrapped; narrow single-test `cargo test` skipped by `is_tiny_antigravity_noop`), `1` stats row, 3/3 facts, `24.31s`.

---

## Paired Live Session Results (`k=3` per task, 6 tasks = 36 trials)

### Summary (Sum of Per-Task `k=3` Medians)

| Mode | Clean Pairs | Turns (median Δ) | Uncached Input | Post-Tool Fresh Input | Cache Read | Output (Think) | Est. USD (Gem / Sonnet 5.6) | Wall Time | Truncations (18 runs) | Hook Fires (med sum) | Pass / Fail |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | :---: |
| `raw` | 6 (18 runs) | 16 | 146,016 | 45,543 | 177,180 | 5,503 (3,527) | $0.2929 / $0.3646 | 138.96s | 5 | 0 | 6/6 (18/18) |
| **`tkr 1.32.1`** | **6 (18 runs)** | **14 (+0.0)** | **132,697 (-9.1%)** | **31,731 (-30.3%)** | **133,936 (-24.4%)** | **4,685 (2,994) (-14.9%)** | **$0.2539 (-13.3%) / $0.3251 (-10.9%)** | **117.31s (-15.6%)** | **0** | **10** | **6/6 (18/18)** |

- **Per-task paired median deltas:** **-4.6%** Gem USD (`5/6` wins) · **-3.7%** Sonnet 5.6 USD (`5/6` wins) · **-5.3%** post-tool fresh input (`4/6` wins) · **-15.5%** wall time (`6/6` wins).
- **Wilcoxon signed-rank (`n=6` task medians):** Wall time **`W=0, p=0.0360`** (significant, `6/6` faster) · Gem USD `W=1.0, p=0.0592` · Sonnet 5.6 USD `W=1.0, p=0.0592` · Post-tool fresh input `W=3.0, p=0.1422`.
- **Quality (exact two-tailed sign test):** `0` better / `0` worse / `6` tied (`18/18` pass in both arms, `p=1.0000`).
- **Turn tax & recalls:** **0 tasks** had `turns_delta > 0` across all 6 paired medians (`tkr` saved 1 turn on both `git_cargo_triage` and `gh_web_audit`), **0 `.raw` recalls** needed, and **0 harness truncations** across all 18 `tkr` runs (vs `5` in `raw`).

### Breakdown by Workload Bucket (Sum of Task Medians)

| Bucket | Tasks | `raw` Post-Tool In | **`tkr` Post-Tool In (Δ%)** | `raw` USD (Gem / S5.6) | **`tkr` USD (Gem / S5.6)** | Turns (`raw` → `tkr`) | Wall Time (`raw` → `tkr`) | Truncations (9 runs) | Pass (`raw` → `tkr`) |
| :--- | ---: | ---: | ---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Shell-Heavy** | 3 | 23,061 | **9,269 (-59.8%)** | $0.1454 / $0.1802 | **$0.1088 (-25.1%) / $0.1429 (-20.7%)** | 8 → **6** | 72.09s → **56.62s (-21.5%)** | 5 → **0** | 3/3 → 3/3 |
| **Mixed Coding** | 3 | 22,482 | 22,462 (-0.1%) | $0.1475 / $0.1844 | $0.1451 (-1.6%) / $0.1822 (-1.2%) | 8 → **8** | 66.87s → **60.69s (-9.2%)** | 0 → **0** | 3/3 → 3/3 |

### Per-Task Results (Median of `k=3` Runs)

| Task | Bucket | Mode | Turns | Uncached In | Post-Tool In | Cache Read | Output | Est. USD (Gem / S5.6) | Time | Trunc (3r) | Hook Fires (med) | `.raw` Recalls | Pass (3r) |
| :--- | :--- | :--- | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | :---: |
| `git_cargo_triage` | Shell-Heavy | `raw` | 3 | 25,049 | 8,333 | 37,966 | 971 | $0.0529 / $0.0636 | 29.71s | 2 | 0 | 0 | 3/3 |
| `git_cargo_triage` | Shell-Heavy | **`tkr`** | **2** | **20,623** | **3,822 (-54.1%)** | **16,808** | **742** | **$0.0384 (-27.3%) / $0.0503 (-20.8%)** | **21.19s** | **0** | **4** | **0** | **3/3** |
| `gh_web_audit` | Shell-Heavy | `raw` | 3 | 28,085 | 11,356 | 39,264 | 606 | $0.0534 / $0.0662 | 20.94s | 3 | 0 | 0 | 3/3 |
| `gh_web_audit` | Shell-Heavy | **`tkr`** | **2** | **19,189** | **2,381 (-79.0%)** | **16,806** | **435** | **$0.0336 (-37.1%) / $0.0444 (-32.9%)** | **17.03s** | **0** | **2** | **0** | **3/3** |
| `repo_search_and_clippy` | Shell-Heavy | `raw` | 2 | 20,114 | 3,372 | 16,741 | 872 | $0.0391 / $0.0505 | 21.44s | 0 | 0 | 0 | 3/3 |
| `repo_search_and_clippy` | Shell-Heavy | **`tkr`** | **2** | **19,892** | **3,066 (-9.1%)** | **16,826** | **672** | **$0.0368 (-5.8%) / $0.0481 (-4.6%)** | **18.40s** | **0** | **3** | **0** | **3/3** |
| `mixed_codebase_debug` | Mixed Coding | `raw` | 3 | 22,679 | 5,927 | 31,843 | 884 | $0.0471 / $0.0574 | 22.23s | 0 | 0 | 0 | 3/3 |
| `mixed_codebase_debug` | Mixed Coding | **`tkr`** | **3** | 22,776 | 5,943 (+0.3%) | 31,996 | 875 | $0.0472 (+0.2%) / $0.0575 (+0.2%) | **21.04s** | 0 | 1 | 0 | 3/3 |
| `mixed_registry_audit` | Mixed Coding | `raw` | 2 | 27,578 | 10,811 | 16,762 | 1,082 | $0.0505 / $0.0677 | 19.23s | 0 | 0 | 0 | 3/3 |
| `mixed_registry_audit` | Mixed Coding | **`tkr`** | **2** | 27,708 | 10,860 (+0.5%) | 16,850 | 1,036 | $0.0497 (-1.6%) / $0.0669 (-1.1%) | **18.50s** | 0 | 0* | 0 | 3/3 |
| `mixed_script_and_repeat_test` | Mixed Coding | `raw` | 3 | 22,511 | 5,744 | 34,604 | 1,088 | $0.0498 / $0.0594 | 25.41s | 0 | 0 | 0 | 3/3 |
| `mixed_script_and_repeat_test` | Mixed Coding | **`tkr`** | **3** | 22,509 | 5,659 (-1.5%) | 34,650 | 925 | $0.0482 (-3.3%) / $0.0577 (-2.7%) | **21.15s** | 0 | 0* | 0 | 3/3 |

*\*`hooks_med = 0` on `mixed_registry_audit` and `mixed_script_and_repeat_test` because `tkr 1.32.1`'s `is_tiny_antigravity_noop` intentionally skipped narrow single-test `cargo test` commands while the remaining work used built-in `read_file`. Their slight negative USD deltas reflect ordinary stochastic output-token variance, not hook compaction.*

---

## Improvement vs Previous `tkr 1.31.2` Run

| Metric (Overall, 6 tasks) | `tkr 1.31.2` (`6cf18e7`) | **`tkr 1.32.1` (`5d2a11a`)** | Change |
| :--- | :---: | :---: | :--- |
| **Shell-Heavy Post-Tool In** | -56.5% | **-59.8%** | +3.3 pp more cut |
| **Shell-Heavy Est. USD (Gem / S5.6)** | -24.3% / -20.2% | **-25.1% / -20.7%** | Improved both |
| **Overall Est. USD (Gem / S5.6)** | -12.5% / -10.2% | **-13.3% / -10.9%** | Improved both (`p=0.059` both) |
| **Per-task median USD Δ (Gem / S5.6)** | -3.0% / -2.5% | **-4.6% / -3.7%** | Improved both (`5/6` wins) |
| **Harness Truncations (`raw` → `tkr`)** | 8 → 3 | **5 → 0** | **100% eliminated** |
| **Turns (`raw` → `tkr`)** | 16 → 14 | **16 → 14** | Zero turn tax maintained |

---

## Honest Takeaways

### Where `tkr 1.32.1` Helped
- **`gh_web_audit` (Shell-Heavy — decisive 3/3 win):** Eliminated all 3 host truncations (`3 → 0`), cut median turns `3 → 2`, cut post-tool fresh input by **79.0%** (`11,356 → 2,381`), and cut estimated cost by **37.1% (Gem) / 32.9% (Sonnet 5.6)**.
- **`git_cargo_triage` (Shell-Heavy — decisive 3/3 win):** With the `16 KB` cap and per-file diff hunk budgeting introduced in `v1.32.0`, truncations dropped to **`0`** (`2 → 0`, down from `3` in `tkr 1.31.2`), median turns dropped `3 → 2`, post-tool fresh input dropped by **54.1%** (`8,333 → 3,822`), and estimated cost dropped by **27.3% (Gem) / 20.8% (Sonnet 5.6)**.
- **`repo_search_and_clippy` (Shell-Heavy — clean 3/3 win):** Both arms took 2 turns with 0 truncations; `tkr` cut post-tool fresh input by **9.1%** and estimated cost by **5.8% (Gem) / 4.6% (Sonnet 5.6)** while running faster (`21.44s → 18.40s`).
- **Wall-clock latency (`6/6` faster, `p = 0.0360`):** Faster on every single task (`138.96s → 117.31s`, **15.6%** faster overall; **21.5%** faster on Shell-Heavy).

### Where `raw` and `tkr` Tied (Mixed Coding Reality)
- **Built-in `read_file` dominates Mixed Coding:** As Step 0 replay predicted (`64.5%` built-in file tools), shell hooks touch little on `read_file`-heavy tasks. `mixed_codebase_debug` was flat (`+0.2%`, `hooks = 1`), and `mixed_registry_audit` / `mixed_script_and_repeat_test` stayed untouched (`hooks = 0`) because `is_tiny_antigravity_noop` correctly skipped narrow single-test `cargo test` commands so no hook-notice tax was paid.

### Shortcomings & Actionable Notes
1. **Small sample size (`n = 6` tasks):** Wilcoxon `p = 0.0592` on Gem and Sonnet 5.6 USD is right on the `0.05` boundary (`5/6` wins, with the only non-win being a `+0.2%` tie on `mixed_codebase_debug`). Cross-harness `n >= 20` replication on Claude Code and Codex (issue `#117`) remains the primary open evidence gap.
2. **Built-in `read_file` remains untouched by design:** Shell compaction stays neutral (~0%) on pure file-reading sessions — which is the intended no-harm behavior rather than a bug.

---

## Excluded / Errored / Capped Trials
- **None.** All 36 live trials (`18 raw`, `18 tkr`) completed cleanly with `exit_code = 0`, valid JSON output, and 100% factual pass rate (`18/18` both arms).
