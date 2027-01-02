---
name: agent-benchmark
description: >-
  Publication-grade workflow and report template for running honest, paired
  3-way A/B/C benchmarks (`raw` vs `rtk` vs `tkr`) inside real AI coding agents
  (Antigravity, Claude Code, Codex, Cursor, OpenCode) or via API evals. Outputs
  `reports/agents/<HOST>_<MODEL>_TEST.md`, `reports/agents/<HOST>_<MODEL>_LOG.md`,
  and raw JSONL datasets under `scripts/bench/results/live/`.
---

# Canonical Agent Benchmark (`raw` vs `rtk` vs `tkr`)

Use this skill whenever benchmarking `tokrim` (`tkr`) against stock bare commands
(`raw`) and `rtk` inside a real coding agent (Antigravity, Claude Code, Codex,
Cursor, OpenCode) or via the API eval scripts.

**Core principle:** Never conflate three separate numbers:
1. **Raw CLI byte cuts** (command `stdout + stderr` before host caps).
2. **Delivered tokens** (what actually enters model context after host truncation
   caps, e.g. `~10 KB` on Antigravity `run_command`, `~24 KB` on Claude Code).
3. **Cache-adjusted session cost, turns, and task accuracy** (what the user
   actually pays after prompt-cache discounts, thinking tokens, and retries).

A tool's byte cut is only a claim about its own filter. Only paired live sessions
with real provider usage, turn counts, and objective pass/fail graders prove
whether a compactor saves money or adds a turn tax.

---

## Three Benchmark Modes (Keep Them Separate)

- **Mode A: Canonical Live Harness Paired Benchmark (primary, this guide).**
  Runs identical pre-registered coding tasks on an **independent production
  repository** (not `tokrim` itself) across stock CLI (`raw`), `rtk` as shipped,
  and `tkr` as shipped. Records real provider usage (`input`, `post_tool_fresh`,
  `cache_read`, `cache_write`, `output`, `thinking`), billed or dual-reference
  USD, turn count, wall time, host truncations, hook fires, recalls, command
  exit-code mismatches, and objective programmatic pass/fail.
  Driver: `scripts/bench/live_harness_bench.py` + `scripts/bench/tasks_rtk.json`.
- **Mode B: Automated API Evals (`scripts/bench/`).**
  - `prompt_baseline_eval.py`: unconstrained `raw` vs steelmanned `prompt_only`
    vs `tkr` (12 tasks, `--task`, `--resume`, `--out-dir`).
  - `agent_eval.py`: 3-way `raw` vs `rtk` vs `tkr` (requires `rtk` installed).
  - `nap_eval.py`: CoACT Next-Action Preservation gate (`temperature=0.0`).
- **Mode C: Single-Command Byte-Cut Matrix (diagnostic appendix only).**
  Runs identical shell commands across `raw`, `rtk`, and `tkr`, measuring
  combined `stdout + stderr` bytes and fact recall. Never present `bytes / 4`
  as provider billing tokens, and never count an `exit != 0` failure (`0 B`
  output) as a 100% reduction.

---

## The Staged Ladder (Follow in Order)

Do not jump straight into a large paid run. Catch wiring bugs, host quirks, and
contamination cheaply first:

1. **Step 0: Free transcript replay ($0).**
   Run `tkr discover --replay` on existing local transcripts to establish the
   honest ceiling (share of built-in `Read`/`Edit`/`Grep` calls vs shell hooks)
   and verify `Outputs grown: 0`.
2. **Step 1: Zero-cost preflight (`--preflight-only`).**
   Verify pinned repo commit SHA, exact binary versions (`agy`/`claude`/`codex`,
   `rtk`, `tkr`), clean detached worktree creation, shared `CARGO_TARGET_DIR`
   warm-up, clean 3-arm plugin staging/restoration, and zero workspace rule
   contamination (`CLAUDE.md`, `.claude/`, `.agents/`, `GEMINI.md`).
3. **Step 2: 1-task live wiring check (`--step1-only`).**
   Run one Shell-Heavy task across all selected arms (`raw`, `rtk`, `tkr`) to
   confirm:
   - `raw` fired `0` compactor hooks and had `0` compactor rules loaded.
   - `rtk` fired `>= 1` native hook and logged into its isolated `RTK_DB_PATH`.
   - `tkr` fired `>= 1` native hook and logged into its isolated `TOKRIM_STATS_FILE`.
   - `transcript.jsonl` parsed cleanly (turns, tokens, thinking, truncations).
4. **Step 3: Canonical paired run (`n >= 12` tasks, `k = 3` rounds).**
   Run at least **6 Shell-Heavy + 6 Mixed Coding** pre-registered tasks at
   **`k = 3`** rounds per arm (`108` trials for 3 arms) using Latin-square arm
   rotation. With `n = 6` per bucket, exact Wilcoxon signed-rank can reach
   `p = 0.03125 < 0.05`; with `n < 6`, label all cost deltas explicitly as
   **directional / underpowered**.
5. **Step 4: Second reasoning effort level (recommended for publication).**
   Repeat at a second reasoning effort (e.g., `high` and `low`), because
   turn-tax and retry behavior can diverge across effort levels (as observed in
   JetBrains Part 2).

---

## Non-Negotiable Standards (Citable Benchmark Rules)

1. **Eliminate self-benchmarking bias:** Run live benchmarks against an
   independent, real-world production codebase pinned to a specific commit SHA
   (e.g., `rtk-ai/rtk` @ `71ee8894`), never only against `tokrim` itself.
2. **Pre-register tasks and objective graders before running:** Commit the task
   manifest (prompts, buckets, coverage tags, seeded patches, and deterministic
   graders) before launching live runs. Every task must be graded objectively by
   code (structured grounded-fact regexes and/or `cargo test` + `git diff`
   scope checks), never by subjective impression.
3. **As-shipped 3-way fairness and strict arm isolation:**
   - `raw`: stock harness with zero compactor plugins and personal global rules
     (`~/.gemini/GEMINI.md`, etc.) backed up and cleared.
   - `rtk`: stock official plugin (`rtk init -g --agent antigravity` or target
     host equivalent) with isolated `RTK_DB_PATH` per trial.
   - `tkr`: stock default plugin (`tkr init --agy --hook`, default slim rules,
     **without** opt-in `--code-mode`) with isolated `TOKRIM_STATS_FILE` and
     `TOKRIM_SPILL_DIR` per trial.
   - Disclose the exact `rules/AGENTS.md` text and Turn-1 token delta of every
     arm in Appendix A.
   - Check the target repo for embedded agent configs (`CLAUDE.md`, `.claude/`,
     `AGENTS.md`, `GEMINI.md`, `.agents/`, `.rtk/`). Document whether the host
     loads any of them; neutralize or remove any file that would inject one
     compactor's instructions into another arm.
4. **Latin-square arm rotation and pre-warmed build caches:**
   - Pre-warm shared `CARGO_TARGET_DIR` (or language equivalent) before Trial 1
     so no arm pays cold-compile overhead.
   - Rotate arm order across the `k = 3` rounds (`r1: raw, rtk, tkr`;
     `r2: rtk, tkr, raw`; `r3: tkr, raw, rtk`) inside clean detached git
     worktrees so order, OS page-cache, and rate-limit drift cancel out.
5. **Prove adoption per trial:** Record concrete evidence per trial (hook
   rewrite notices in `transcript.jsonl`, plus isolated `TOKRIM_STATS_FILE` /
   `RTK_DB_PATH` rows) so you never confuse "saved nothing" with "never fired".
   - **Codex note:** repo-local `.codex/hooks.json` is skipped unless trusted or
     `--dangerously-bypass-hook-trust` is set.
6. **Separate workload buckets and tool-coverage overlap:**
   - Tag every task as **Shell-Heavy** or **Mixed Coding**. Never extrapolate
     Shell-Heavy savings to a whole coding session.
   - Also tag whether every command used is in the **overlapping tool set**
     (`git`, `cargo`, `rg`, `find`, `gh`) or includes **single-tool-only
     coverage** (e.g., `curl`, `PostToolUse` on uncovered scripts), and report
     both overall Shell-Heavy and overlap-only subsets.
7. **Full cache-aware, turn-tax, and thinking-token accounting:**
   - Record `turns`, `input_tokens` (uncached), `post_tool_fresh_input` (Turn 2+
     uncached input excluding fixed system prompt), `cache_read_tokens`,
     `cache_write_tokens` (or note explicitly if the host folds cache writes
     into `input_tokens`), `output_tokens`, and `thinking_tokens`.
   - Report billed USD when emitted by the host, and dual cache-aware
     reference rate cards (`Gem ref`: `$1.25/$0.3125/$10`; `Sonnet 5.6 ref`:
     `$2.00/$0.10/$10` per 1M tokens) when the host omits billing.
   - Flag any task with `turns_delta > 0` as a regression to diagnose.
8. **Track truncations, recalls, and broken rewrites:**
   - Count host-truncated outputs (`truncations`), recovery reads (`.raw` reads,
     `tkr recall`, `rtk bypass`, `tee` reads), and **command exit-code
     mismatches** (commands that succeeded under `raw` but exited non-zero under
     a compactor). Never treat a failed command's empty output as savings.
9. **Outlier-resistant non-parametric statistics and noise calibration:**
   - Aggregate by **per-task `k=3` medians** (never raw summed single runs).
   - Report **exact Wilcoxon signed-rank `p`** (`exact=True` in `stats_math.py`
     for `n <= 16`), **Hodges-Lehmann median paired difference**, **bootstrap
     95% CI**, **IQR**, and **exact two-tailed sign test `p`** for pass/fail
     non-ties and cost win/loss directionality.
   - Report `raw`'s own run-to-run spread (`baseline_spread_pct`) per bucket so
     small Mixed Coding deltas are judged honestly against baseline noise.
10. **Fail-closed error handling and full raw data archival:**
    - Exclude any task pair/triplet where any arm crashed, timed out, hit rate
      limits, or hit `--max-budget-usd` from paired medians, **and** disclose
      every excluded trial in `Excluded / Errored / Capped Trials`.
    - Commit raw machine-readable JSONL trial records under
      `scripts/bench/results/live/` so any reader can verify every statistic.
11. **Turn findings into fixes:** Always include a **Shortcomings & Actionable
    Fixes** section covering losses, ties, extra turns, truncations, and broken
    rewrites.

---

## Output Locations

Save artifacts using `<HOST>_<MODEL>` naming (for example
`AGY_GEMINI_NEON_HIGH_RTK_REPO`):

- **Report:** `reports/agents/<HOST>_<MODEL>_TEST.md`
- **Chronological Log:** `reports/agents/<HOST>_<MODEL>_LOG.md`
- **Raw Dataset:** `scripts/bench/results/live/<HOST>_<MODEL>/trials.jsonl` and
  `summary.json`

---

## Report Template (`reports/agents/<HOST>_<MODEL>_TEST.md`)

```markdown
# Canonical Paired Benchmark: `raw` vs `rtk <ver>` vs `tkr <ver>` (<Host> / <Model>)

**Date:** YYYY-MM-DD
**Target Repository:** `<owner/repo>` @ `<pinned-sha>` (independent production codebase)
**Environment:** OS / arch | `<host cli version>` | `<model ID>` | `<effort>` | `rtk <ver>` | `tkr <ver>`
**Pre-Registered Suite:** [`scripts/bench/tasks_rtk.json`](../../scripts/bench/tasks_rtk.json) (`n = 12`, `k = 3`, Latin-square arm order)
**Methodology:** [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md)
**Execution Log:** [`<HOST>_<MODEL>_LOG.md`](./<HOST>_<MODEL>_LOG.md)
**Raw Dataset:** [`scripts/bench/results/live/<RUN_ID>/trials.jsonl`](../../scripts/bench/results/live/<RUN_ID>/trials.jsonl)

---

## Step 0: Transcript Replay & Isolation Summary

- **Replay ceiling (`tkr discover --replay`):** ...
- **Arm isolation & Turn-1 rule delta:**
  - `raw`: 0 hooks, 0 compactor rules, personal global rules cleared (`Turn-1 in: ~X tok`)
  - `rtk <ver>`: stock `rtk init -g --agent <host>` (`Turn-1 in: ~X tok`, `Δ +X tok`)
  - `tkr <ver>`: stock `tkr init --<host> --hook` without `--code-mode` (`Turn-1 in: ~X tok`, `Δ +X tok`)
- **Workspace contamination check:** ...
- **Baseline noise (`raw` run-to-run spread across `k=3` rounds):** Shell-Heavy `X%` | Mixed Coding `X%` | Overall `X%`

---

## Paired Live Session Results (`n=12` tasks x `k=3` rounds x `3` arms = `108` trials)

### Summary (Sum of Per-Task `k=3` Medians)

| Mode | Clean Tasks | Turns (med sum) | Uncached In | Post-Tool Fresh In | Cache Read | Output (Think) | Est. USD (Gem / S5.6) | Wall Time | Truncs (all runs) | Hook Fires (med sum) | Recalls | Cmd Errors | Pass |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | ---: | :---: |
| `raw` | 12 | ... | ... | ... | ... | ... | ... | ... | ... | 0 | 0 | ... | ... |
| `rtk <ver>` | 12 | ... | ... | ... | ... | ... | ... | ... | ... | ... | ... | ... | ... |
| **`tkr <ver>`** | **12** | ... | ... | ... | ... | ... | ... | ... | ... | ... | ... | ... | ... |

### Pairwise Non-Parametric Tests (Per-Task `k=3` Medians, Exact Wilcoxon)

| Comparison | Scope | Gem USD Δ (HL shift, 95% Boot CI) | Exact Wilcoxon `p` | S5.6 USD `p` | Post-Tool Fresh `p` | Cost Wins / Losses / Ties | Quality Sign Test `p` |
| :--- | :--- | :---: | ---: | ---: | ---: | :---: | ---: |
| `tkr` vs `raw` | Overall (12) | ... | ... | ... | ... | ... | ... |
| `tkr` vs `raw` | Shell-Heavy (6) | ... | ... | ... | ... | ... | ... |
| `tkr` vs `raw` | Shell-Heavy Overlap-Only (5) | ... | ... | ... | ... | ... | ... |
| `tkr` vs `raw` | Mixed Coding (6) | ... | ... | ... | ... | ... | ... |
| `rtk` vs `raw` | Overall (12) | ... | ... | ... | ... | ... | ... |
| `rtk` vs `raw` | Shell-Heavy (6) | ... | ... | ... | ... | ... | ... |
| `rtk` vs `raw` | Shell-Heavy Overlap-Only (5) | ... | ... | ... | ... | ... | ... |
| `rtk` vs `raw` | Mixed Coding (6) | ... | ... | ... | ... | ... | ... |
| `tkr` vs `rtk` | Overall (12) | ... | ... | ... | ... | ... | ... |
| `tkr` vs `rtk` | Shell-Heavy (6) | ... | ... | ... | ... | ... | ... |

### Breakdown by Workload Bucket

| Bucket | Tasks | Mode | Post-Tool Fresh In (Δ%) | Est. USD Gem / S5.6 (Δ%) | Turns | Wall Time | Truncs | Recalls | Pass |
| :--- | ---: | :--- | ---: | :---: | ---: | ---: | ---: | ---: | :---: |
| Shell-Heavy | 6 | `raw` / `rtk` / `tkr` | ... | ... | ... | ... | ... | ... | ... |
| Shell-Heavy (Overlap) | 5 | `raw` / `rtk` / `tkr` | ... | ... | ... | ... | ... | ... | ... |
| Mixed Coding | 6 | `raw` / `rtk` / `tkr` | ... | ... | ... | ... | ... | ... | ... |

### Per-Task Results (Median of `k=3` Rounds)

| Task | Bucket | Overlap | Mode | Turns | Post-Tool In | Cache Read | Output (Think) | Est. USD (Gem / S5.6) | Time | Truncs | Hooks | Recalls | Cmd Errs | Pass |
| :--- | :--- | :--- | :--- | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | ---: | :---: |
| ... | ... | ... | ... | ... | ... | ... | ... | ... | ... | ... | ... | ... | ... | ... |

---

## Honest Takeaways

### Where `tkr` Helped
- ...

### Where `rtk` Helped or Beat `tkr`
- ...

### Where `raw` Tied or Won (and Noise Calibration)
- ...

### Shortcomings & Actionable Fixes for `tkr`
1. ...

---

## Excluded / Errored / Capped Trials
- List every excluded trial with exact reason (timeout, rate limit, setup error, budget cap), or state `None`.

---

## Appendix A: Exact Plugin Rules & Pricing Cards
- Exact `rules/AGENTS.md` text loaded in `rtk` and `tkr` arms.
- Reference rate cards and host cache-write telemetry caveats.
```
