# Paired Benchmark: `raw` vs `tkr 1.31.2` (Antigravity `1.6.4` / Gemini Neon High)

**Date:** 2026-12-26 11:16 IST  
**Environment:** Linux (x86_64) · `agy 1.6.4` · `gemini-4-neon-high` (High effort) · `tkr 1.31.2` · repo `main` (`6cf18e7`)  
**Methodology:** [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md)  
**Execution log:** [`AGY_GEMINI_NEON_HIGH_LOG.md`](./AGY_GEMINI_NEON_HIGH_LOG.md)

> **Isolation & billing notes:**
> - Every trial ran in a clean detached `git worktree` at `6cf18e7` (sharing `CARGO_TARGET_DIR` so builds stay fast and `git status` stays clean) via `agy --model gemini-4-neon-high --no-server --dangerously-skip-permissions --disable-slash-commands --output-format json`.
> - `~/.gemini/GEMINI.md` was cleared during **both** arms so manual user rules never leaked into either side. `raw` = stock `agy 1.6.4` (`tokrim` plugin disabled, 0 hook fires across all 18 trials). `tkr` = `tkr init --agy --hook` as shipped (slim 1-line plugin rule + `PreToolUse` hook, 1–4 hook fires verified in every single trial).
> - Arms were interleaved per `(task, run)` (`raw` then `tkr`) across `k=3` runs (36 live trials total, 0 errors).
> - `agy --output-format json` reports exact `input_tokens` (uncached), `cache_read_tokens`, `output_tokens`, and `thinking_tokens` (it does not separate `cache_write_tokens` or emit billed USD). Est. USD uses two transparent cache-aware reference rate cards: **Gem ref** (`$1.25/M` uncached in, `$0.3125/M` cache read, `$10/M` out) and **Sonnet 5.6 ref** (`$2.00/M` uncached in, `$0.10/M` cache read, `$10/M` out).

---

## Step 0: Transcript Replay (`tkr discover --replay`)

- **Scope:** 331 local session files (last 7 days), 10,803 total tool calls.
- **Surface ceiling:** **19%** of tool calls (`2,142` covered shell calls; `1,308` uncovered/skipped shell calls; **`7,353` built-in `Read`/`Edit`/`Grep` calls** outside CLI hooks).
- **Offline replay (24 KB harness cap, $0 cost):** 11,584 tool results replayed (`381` compacted by `tkr`), delivered chars `21,162,104 → 20,571,553` (**2% saved**), resend-weighted chars **3% saved**, **`Outputs grown: 0`**, `1,207` outputs already truncated in logs, `106` large reads (`>= 12 KB`).

## Step 1: Wiring Check (`mixed_codebase_debug`, `k=1`)

- `raw` (`82a12d46`): 3 model turns, `23,164` uncached in, `31,833` cache read, `922` out, `$0.0481` Gem ref, **0 hook fires**, 3/3 facts.
- `tkr` (`a5dbdcab`): 3 model turns, `22,612` uncached in, `31,818` cache read, `810` out, `$0.0463` Gem ref, **2 hook fires**, 3/3 facts.

---

## Paired Live Session Results (`k=3` per task, 6 tasks = 36 trials)

### Summary (Sum of Per-Task `k=3` Medians)

| Mode | Clean Pairs | Turns (median Δ) | Uncached Input | Post-Tool Fresh Input | Cache Read | Output (Think) | Est. USD (Gem / Sonnet 5.6) | Truncations (18 runs) | Hook Fires (med sum) | Pass / Fail |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: | :---: |
| `raw` | 6 (18 runs) | 16 | 146,587 | 46,116 | 174,951 | 5,507 (3,626) | $0.2925 / $0.3659 | 8 | 0 | 6/6 (18/18) |
| **`tkr 1.31.2`** | **6 (18 runs)** | **14 (+0.0)** | **133,393 (-9.0%)** | **32,441 (-29.7%)** | **127,122 (-27.3%)** | **4,944 (3,218)** | **$0.2560 (-12.5%) / $0.3288 (-10.2%)** | **3** | **13** | **6/6 (18/18)** |

- **Per-task paired median USD delta:** **-3.0%** (Gem ref) · **-2.5%** (Sonnet 5.6 ref).
- **Wilcoxon signed-rank (`n=6` task medians):** Post-tool fresh input **`p=0.0360`** (significant) · Gem ref USD `p=0.0592` · Sonnet 5.6 ref USD `p=0.1422`.
- **Quality (exact two-tailed sign test):** `0` better / `0` worse / `6` tied (`18/18` pass in both arms, `p=1.0000`). *(Note: our initial regex `0\s+failed` flagged markdown backticks around `0` in `git_cargo_triage` r1/r3 in both arms; manual verification confirmed all 36 responses answered every fact accurately.)*
- **Turn tax:** **0 tasks** had `turns_delta > 0` across all 6 paired medians (and `tkr` saved `-1` turn on both `git_cargo_triage` and `gh_web_audit`).

### Breakdown by Workload Bucket (Sum of Task Medians)

| Bucket | Tasks | `raw` Post-Tool In | **`tkr` Post-Tool In (Δ%)** | `raw` USD (Gem / S5.6) | **`tkr` USD (Gem / S5.6)** | Turns (`raw` → `tkr`) | Truncations (9 runs) | Pass (`raw` → `tkr`) |
| :--- | ---: | ---: | ---: | :---: | :---: | :---: | :---: | :---: |
| **Shell-Heavy** | 3 | 23,744 | **10,327 (-56.5%)** | $0.1455 / $0.1821 | **$0.1101 (-24.3%) / $0.1454 (-20.2%)** | 8 → 6 | 8 → 3 | 3/3 → 3/3 |
| **Mixed Coding** | 3 | 22,372 | **22,114 (-1.2%)** | $0.1470 / $0.1838 | **$0.1459 (-0.7%) / $0.1834 (-0.2%)** | 8 → 8 | 0 → 0 | 3/3 → 3/3 |

### Per-Task Results (Median of `k=3` Runs)

| Task | Bucket | Mode | Turns | Uncached In | Post-Tool In | Cache Read | Output | Est. USD (Gem / S5.6) | Trunc (3r) | Hook Fires (med) | `.raw` Recalls | Pass (3r) |
| :--- | :--- | :--- | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | :---: |
| `git_cargo_triage` | Shell-Heavy | `raw` | 3 | 25,118 | 8,393 | 38,112 | 962 | $0.0525 / $0.0640 | 5 | 0 | 0 | 3/3 |
| `git_cargo_triage` | Shell-Heavy | **`tkr`** | **2** | **21,250** | **4,449 (-47.0%)** | **16,810** | **848** | **$0.0403 (-23.3%) / $0.0527 (-17.7%)** | **3** | **4** | **0** | **3/3** |
| `gh_web_audit` | Shell-Heavy | `raw` | 3 | 28,121 | 11,397 | 39,250 | 699 | $0.0544 / $0.0672 | 3 | 0 | 0 | 3/3 |
| `gh_web_audit` | Shell-Heavy | **`tkr`** | **2** | **19,078** | **2,275 (-80.0%)** | **16,810** | **374** | **$0.0328 (-39.7%) / $0.0436 (-35.1%)** | **0** | **2** | **0** | **3/3** |
| `repo_search_and_clippy` | Shell-Heavy | `raw` | 2 | 20,698 | 3,954 | 14,457 | 825 | $0.0385 / $0.0510 | 0 | 0 | 0 | 3/3 |
| `repo_search_and_clippy` | Shell-Heavy | **`tkr`** | **2** | **20,423** | **3,603 (-8.9%)** | **14,535** | **697** | **$0.0370 (-4.1%) / $0.0492 (-3.6%)** | **0** | **2** | **0** | **3/3** |
| `mixed_codebase_debug` | Mixed Coding | `raw` | 3 | 22,598 | 5,854 | 31,734 | 825 | $0.0464 / $0.0566 | 0 | 0 | 0 | 3/3 |
| `mixed_codebase_debug` | Mixed Coding | **`tkr`** | **3** | **22,644** | **5,813 (-0.7%)** | **31,837** | **825** | **$0.0466 (+0.3%) / $0.0568 (+0.4%)** | **0** | **2** | **0** | **3/3** |
| `mixed_registry_audit` | Mixed Coding | `raw` | 2 | 27,624 | 10,864 | 16,761 | 1,195 | $0.0517 / $0.0689 | 0 | 0 | 0 | 3/3 |
| `mixed_registry_audit` | Mixed Coding | **`tkr`** | **2** | **27,648** | **10,803 (-0.6%)** | **16,846** | **1,101** | **$0.0508 (-1.8%) / $0.0679 (-1.4%)** | **0** | **1** | **0** | **3/3** |
| `mixed_script_and_repeat_test` | Mixed Coding | `raw` | 3 | 22,428 | 5,654 | 34,637 | 1,001 | $0.0489 / $0.0583 | 0 | 0 | 0 | 3/3 |
| `mixed_script_and_repeat_test` | Mixed Coding | **`tkr`** | **3** | **22,350** | **5,498 (-2.8%)** | **30,284** | **1,099** | **$0.0486 (-0.5%) / $0.0587 (+0.7%)** | **0** | **2** | **0** | **3/3** |

---

## Honest Takeaways

### Where `tkr` Helped
- **`gh_web_audit` (Shell-Heavy — decisive 3/3 win):** In every `raw` run, `curl -sL https://docs.rs/serde/latest/serde/` overflowed Antigravity's output limit and forced an extra `read_file` turn on the truncated output file (3 turns). `tkr` compacted `gh api` JSON and converted `docs.rs` HTML to clean Markdown, eliminating all 3 truncations, cutting turns `3 → 2`, cutting post-tool fresh input by **-80.0%** (`11,397 → 2,275`), cache reads by **-57.2%**, and est. cost by **-39.7% (Gem) / -35.1% (Sonnet 5.6)**.
- **`git_cargo_triage` (Shell-Heavy — decisive 3/3 win):** Compacted `cargo test --locked --test offline` (`ok: 210 passed, 0 failed`), cutting median turns `3 → 2`, post-tool fresh input by **-47.0%** (`8,393 → 4,449`), cache reads by **-55.9%**, and est. cost by **-23.3% (Gem) / -17.7% (Sonnet 5.6)**.
- **`repo_search_and_clippy` (Shell-Heavy — modest clean win):** Both arms took 2 turns with 0 truncations; `tkr` cut post-tool fresh input **-8.9%** and est. cost **-4.1% (Gem) / -3.6% (Sonnet 5.6)**.
- **Zero turn tax & zero quality loss:** Across all 18 paired runs, `tkr` never added a turn over `raw` on any task median (`16 → 14` total turns), never triggered a `.raw` recall, and matched `18/18` task pass.

### Where `raw` Tied or Won
- **Mixed Coding bucket (`-0.7%` Gem / `-0.2%` Sonnet 5.6 overall):** When a task is dominated by built-in `read_file` and small targeted `cargo test` commands, `tkr` is essentially neutral — confirming Step 0's `19%` shell-surface ceiling. Do not extrapolate Shell-Heavy (`-24.3%`) savings to file-read-heavy coding sessions.
- **`mixed_codebase_debug` (`+0.3%` Gem / `+0.4%` Sonnet 5.6 slight loss):** `raw` `$0.0464` vs `tkr` `$0.0466` (Gem). `tkr`'s slim 1-line plugin rule (~85 tokens on Turn 1) plus 2 Antigravity `A pre-tool hook changed the arguments` notices (~18 tokens each) slightly outweighed the tiny byte trim on a 1-test `cargo test` run and a 3-line `rg` search.
- **`mixed_script_and_repeat_test` (`-0.5%` Gem / `+0.7%` Sonnet 5.6 tie):** Both arms took 3 turns; `tkr` cut post-tool fresh input by `-2.8%` and cache reads by `-12.6%`, while stochastic output/thinking tokens (`1,001 → 1,099`) kept total USD virtually flat.

### Shortcomings & Actionable Fixes for `tkr`
1. **Antigravity tiny-command rewrite tax (`src/hook.rs::is_tiny_antigravity_noop`):** On Antigravity, every rewritten `run_command` injects an ~18-token harness notice (`A pre-tool hook changed the arguments...`). Right now `is_tiny_antigravity_noop` only skips `git branch`, `git status -s`, and bare `ls` — it still rewrites narrow single-test commands (`cargo test --locked --test offline <single_test>`) whose raw output is <500 B, adding ~18 tokens of notice for ~0 bytes saved. Expanding `is_tiny_antigravity_noop` to skip targeted single-test invocations would eliminate the `+0.3%` micro-tax on `mixed_codebase_debug`.
2. **Large multi-file `git diff` still truncated in `git_cargo_triage` (`src/transformer/diff.rs`):** Across all 3 `tkr` runs of `git_cargo_triage`, `git diff HEAD~2..HEAD` still exceeded Antigravity's truncation cap (`trunc=3/3` in `tkr` vs `5/3` in `raw`) because the diff contained >24 KB of non-lockfile source/doc hunks. Adding a tighter per-hunk / per-file budget for multi-commit `git diff` ranges (keeping the diff index + changed headers + bounded hunks inside ~16–20 KB) would eliminate those remaining truncations.
3. **Per-trial `stats.tsv` visibility under `agy --no-server`:** Passing `XDG_DATA_HOME` to `agy` did not propagate into the hook child environment (`stats_rows=0` in isolated dirs), so adoption proof relied on Antigravity's `A pre-tool hook changed the arguments` notices and `[tkr: ...]` pointers in `transcript.jsonl`. Exposing a lightweight `tkr stats --since 5m --json` filter would make automated hook-audit checks easier.

---

## Excluded / Errored / Capped Trials

- **None.** All 36 live trials (`6 tasks × 2 arms × k=3`) exited `0` with valid JSON and complete transcripts.
