# Antigravity (`agy 1.6.4`) + Gemini Neon (Low) — Paired `raw` vs `tkr` Benchmark (`k=3`)

> **Methodology:** Staged live A/B benchmark following [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md) (Step 0 replay → Step 1 wiring check → Step 2 `k=3` paired runs).  
> **Primary metric:** Real provider usage (`input_tokens`, `cache_read_tokens`, `output_tokens`), model turns, latency, harness truncations, and task pass rate — **not** raw tool byte cuts.  
> **Binary note:** This run tests the local release build from branch `feat/deep-compaction-optimizations` (**`tkr 1.31.2+dev (8935fc2)`**), which includes the expanded `is_tiny_antigravity_noop` filter, `16 KB` default spill cap, per-file diff hunk budgeting, and `TOKRIM_STATS_FILE` isolation.

## 1. Environment & Setup

| Field | Value |
| :--- | :--- |
| **Date** | 2026-12-26 |
| **Host / Harness** | Antigravity CLI (`agy 1.6.4`, `--no-server --dangerously-skip-permissions --disable-slash-commands --output-format json`) |
| **Model** | `gemini-4-neon-low` (Gemini Neon Low) |
| **tokrim (`tkr`)** | `tkr 1.31.2+dev (8935fc2)` (local `target/release/tkr`, `PreToolUse` hook enabled via `agy plugin enable tokrim`) |
| **Worktree** | Clean detached `git worktree` at `8935fc2` (`HEAD~1 = 481e69f`), shared `CARGO_TARGET_DIR` |
| **Isolation** | `~/.gemini/GEMINI.md` backed up & cleared in **both** arms; `agy plugin disable tokrim` (`raw`) vs `agy plugin enable tokrim` (`tkr`); per-trial isolated `TOKRIM_STATS_FILE` and `TOKRIM_SPILL_DIR`; configs restored on exit |
| **Trials** | 6 tasks × 2 arms × `k=3` = **36 live runs** (`18 raw`, `18 tkr`), interleaved `raw` → `tkr` per run |
| **Reference pricing** | Gem ref (`$1.25` in / `$0.3125` cache read / `$10.00` out per 1M); Sonnet 5.6 ref (`$2.00` in / `$0.10` cache read / `$10.00` out per 1M) |

---

## 2. Executive Summary (Median of `k=3` per Task)

*In the tables below, negative `%` deltas (`-X%`) mean `tkr` used less (lower tokens, cost, or time); positive `%` deltas (`+X%`) mean `tkr` used more.*

| Bucket | Tasks | Post-Tool Fresh Input (`raw` → `tkr`) | Total Input (`raw` → `tkr`) | Est. USD (Gem ref) | Est. USD (Sonnet 5.6 ref) | Turns (`raw` → `tkr`) | Wall Time (`raw` → `tkr`) | Harness Truncations | Pass Rate (`raw` / `tkr`) |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Shell-Heavy** | 3 | 17,030 → **8,828** (**-48.2%**) | 67,212 → **59,241** (**-11.9%**) | `$0.1134` → **`$0.1023`** (**-9.8%**) | `$0.1537` → **`$0.1370`** (**-10.8%**) | 6 → **6** (`+0`) | 59.7s → **46.7s** (**-21.8%**) | 8 → **2** | 9/9 · **9/9** |
| **Mixed Coding** | 3 | 16,035 → 16,180 (`+0.9%`) | 66,315 → 66,706 (`+0.6%`) | `$0.1259` → `$0.1275` (`+1.3%`) | `$0.1594` → `$0.1613` (`+1.2%`) | 8 → **8** (`+0`) | 62.5s → **59.2s** (**-5.3%**) | 0 → **0** | 9/9 · **9/9** |
| **Overall** | **6** | **33,065 → 25,008 (-24.4%)** | **133,527 → 125,947 (-5.7%)** | **`$0.2393` → `$0.2299` (-4.0%)** | **`$0.3131` → `$0.2983` (-4.7%)** | **14 → 14 (+0)** | **122.2s → 105.9s (-13.3%)** | **8 → 2** | **18/18 · 18/18** |

**Statistical tests (paired task medians, `n=6`):**
- **Wall-clock latency:** `5/6` faster (`-13.3%`, Wilcoxon `W=1.0, p=0.059`).
- **Est. USD (Gem & S5.6):** `4/6` cheaper (`-4.0%` / `-4.7%`, Wilcoxon `W=7.0, p=0.529`, sign `p=0.754`).
- **Post-tool fresh input:** `3/6` lower (`-24.4%` aggregate, Wilcoxon `W=9.0, p=0.834`).

---

## 3. Per-Task Breakdown (`k=3` Medians)

| Task | Bucket | Turns (`raw`→`tkr`) | Post-Tool Input (`raw`→`tkr`) | Gem USD (`raw`→`tkr`) | S5.6 USD Δ | Wall Time (`raw`→`tkr`) | Truncs (`raw`→`tkr`) | `tkr` Hooks | `.raw` Recalls | Pass |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `git_cargo_triage` | Shell-Heavy | 2 → 2 | 8,169 → **3,238** (**-60.4%**) | `$0.0410` → **`$0.0339`** (**-17.2%**) | **-18.3%** | 19.6s → **16.2s** | 5 → **1** | 6 | 0 | 3/3 · 3/3 |
| `gh_web_audit` | Shell-Heavy | 2 → 2 | 5,681 → **2,289** (**-59.7%**) | `$0.0372` → **`$0.0323`** (**-13.1%**) | **-14.6%** | 19.6s → **15.6s** | 3 → **0** | 6 | 0 | 3/3 · 3/3 |
| `repo_search_and_clippy` | Shell-Heavy | 2 → 2 | 3,180 → 3,301 (`+3.8%`) | `$0.0353` → `$0.0361` (`+2.4%`) | `+2.0%` | 20.5s → **14.9s** | 0 → 1 | 7 | 0 | 3/3 · 3/3 |
| `mixed_codebase_debug` | Mixed Coding | 3 → 3 | 5,577 → 5,709 (`+2.4%`) | `$0.0423` → **`$0.0420`** (**-0.7%**) | **-0.3%** | 20.2s → **19.1s** | 0 → 0 | 3 | 0 | 3/3 · 3/3 |
| `mixed_registry_audit` | Mixed Coding | 2 → 2 | 5,133 → 5,192 (`+1.1%`) | `$0.0404` → `$0.0426` (`+5.6%`) | `+4.4%` | 19.4s → 19.8s | 0 → 0 | 0 | 0 | 3/3 · 3/3 |
| `mixed_script_and_repeat_test` | Mixed Coding | 3 → 3 | 5,325 → **5,279** (**-0.9%**) | `$0.0432` → **`$0.0429`** (**-0.7%**) | **-0.5%** | 22.9s → **20.3s** | 0 → 0 | 1 | 0 | 3/3 · 3/3 |

---

## 4. What Improved vs `tkr 1.31.2` (`main`) & Remaining Shortcomings

### Verified Improvements on `feat/deep-compaction-optimizations` (`8935fc2`)
1. **`git_cargo_triage` truncations cut from 5 → 1 (80% fewer):** Lowering `TOKRIM_MAX_BYTES` from `20 KB` to `16 KB` and adding per-file hunk budgeting in `src/transformer/diff.rs` eliminated truncations on 2 of 3 `tkr` runs (whereas `raw` truncated 5 times across 3 runs) and cut post-tool fresh input by **60.4%**.
2. **`mixed_codebase_debug` flipped from `+0.3%` micro-loss to `0.7%` savings:** Expanding `is_tiny_antigravity_noop` in `src/hook.rs` to skip narrow single-test `cargo test` commands prevented Antigravity's ~18-token rewrite notice on the tiny test run (`hooks=1` per run instead of `2`).
3. **`gh_web_audit` eliminated all truncations (3 → 0)** with **59.7%** lower post-tool fresh input and **13.1% (Gem) / 14.6% (Sonnet 5.6)** USD savings.
4. **Zero turn tax & faster wall time:** `14 → 14` turns across all 6 tasks, `0` `.raw` recalls needed, `18/18` accuracy in both arms, and **13.3%** faster overall (**21.8%** faster on Shell-Heavy).

### Honest Shortcomings Observed
1. **`mixed_registry_audit` (`+5.6%` Gem / `+4.4%` S5.6):** `hooks=0` in all 3 `tkr` runs (pure `read_file` + narrow single-test `cargo test` skipped by `is_tiny_antigravity_noop`). The `+5.6%` delta is pure LLM output/prompt-cache variance (e.g., `r3 tkr` had `in=27,720` vs `r2 tkr` `22,006`).
2. **`repo_search_and_clippy` (`+2.4%` Gem / `+2.0%` S5.6):** `rg` + `cargo clippy` (0 warnings) produce tiny outputs, while `git show HEAD~1` (`481e69f`, a large multi-file commit) still triggered 1 truncation on `r2 tkr` when the model ran an extra command (`hooks=3`).
3. **Why overall USD delta (`-4.0%`) is smaller than Neon High (`-12.5%`):** Gemini Neon Low already completed `git_cargo_triage` and `gh_web_audit` in 2 turns on `raw` (vs 3 turns on Neon High), so there was no turn-reduction bonus on `raw → tkr` (`14 → 14` turns vs `16 → 14` on Neon High), leaving the ~16.5k fixed system-prompt tokens as a larger share of total session cost.
