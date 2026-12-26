# Antigravity (`agy 1.6.4`) + Gemini Neon (Low) — Paired `raw` vs `tkr 1.33.0` Benchmark (`k=3`)

> **Methodology:** Staged live A/B benchmark following [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md) (Step 0 replay → Step 1 wiring check → Step 2 `k=3` paired runs).  
> **Primary metric:** Real provider usage (`input_tokens`, `cache_read_tokens`, `output_tokens`), model turns, latency, harness truncations, and task pass rate — **not** raw tool byte cuts.  
> **Binary note:** This run tests the released **`tkr 1.33.0`** binary (`/home/dev/.cargo/bin/tkr`, `main` @ `90cd0cb`), which includes silent Antigravity `PostToolUse` (`agy-post` + `output.txt` truncation rescue), edit-invalidated shell dedup (`agy-post-invalidate`), hard JSON string/diff budgeting, and `is_tiny_antigravity_noop` skips.

## 1. Environment & Setup

| Field | Value |
| :--- | :--- |
| **Date** | 2026-12-26 |
| **Host / Harness** | Antigravity CLI (`agy 1.6.4`, `--no-server --dangerously-skip-permissions --disable-slash-commands --output-format json`) |
| **Model** | `Gemini Neon (Low)` |
| **tokrim (`tkr`)** | `tkr 1.33.0` (`main` @ `90cd0cb`, `HEAD~1 = 5d2a11a`; `PreToolUse` + `PostToolUse` hooks enabled via `tkr init --agy --hook --upgrade-existing`) |
| **Worktree** | Clean detached `git worktree` at `90cd0cb`, shared `CARGO_TARGET_DIR` |
| **Isolation** | `~/.gemini/GEMINI.md` backed up & cleared in **both** arms; `agy plugin disable tokrim` (`raw`) vs `agy plugin enable tokrim` (`tkr`); per-trial isolated `TOKRIM_STATS_FILE` and `TOKRIM_SPILL_DIR`; configs restored on exit |
| **Trials** | 6 tasks × 2 arms × `k=3` = **36 live runs** (`18 raw`, `18 tkr`), interleaved `raw` → `tkr` per run |
| **Reference pricing** | Gem ref (`$1.25` in / `$0.3125` cache read / `$10.00` out per 1M); Sonnet 5.6 ref (`$2.00` in / `$0.10` cache read / `$10.00` out per 1M) |

---

## 2. Executive Summary (Sum of Per-Task `k=3` Medians)

*In the tables below, negative `%` deltas (`-X%`) mean `tkr` used less (lower tokens, cost, or time); positive `%` deltas (`+X%`) mean `tkr` used more.*

| Bucket | Tasks | Post-Tool Fresh Input (`raw` → `tkr`) | Total Input (`raw` → `tkr`) | Est. USD (Gem ref) | Est. USD (Sonnet 5.6 ref) | Turns (`raw` → `tkr`) | Wall Time (`raw` → `tkr`) | Harness Truncations | Pass Rate (`raw` / `tkr`) |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Shell-Heavy** | 3 | 13,636 → **8,998** (**-34.0%**) | 63,849 → **59,458** (**-6.9%**) | `$0.1098` → **`$0.1019`** (**-7.1%**) | `$0.1474` → **`$0.1368`** (**-7.2%**) | 6 → **6** (`+0`) | 56.1s → **51.2s** (**-8.6%**) | 7 → **1** | 9/9 · **9/9** |
| **Mixed Coding** | 3 | 15,907 → **15,707** (**-1.3%**) | 66,217 → 66,256 (`+0.1%`) | `$0.1262` → **`$0.1260`** (**-0.2%**) | `$0.1598` → **`$0.1594`** (**-0.3%**) | 8 → **8** (`+0`) | 62.2s → 63.5s (`+2.1%`) | 0 → **0** | 9/9 · **9/9** |
| **Overall** | **6** | **29,543 → 24,705 (-16.4%)** | **130,066 → 125,714 (-3.3%)** | **`$0.2360` → `$0.2279` (-3.4%)** | **`$0.3072` → `$0.2961` (-3.6%)** | **14 → 14 (+0)** | **118.3s → 114.7s (-3.0%)** | **7 → 1** | **18/18 · 18/18** |

- **Step 0 (`tkr discover --replay`):** `1,330` local session files, `16,421` replayed results (`1,027` touched), `4%` delivered and resend-weighted savings, **`Outputs grown: 0`**, `2,219` truncations in logs.
- **Step 1 wiring (`mixed_codebase_debug`, `k=1`):** `raw` (`09d1da7a`, 3 turns, 0 hooks, 3/3 facts, `34.61s`) vs `tkr 1.33.0` (`000a777b`, 3 turns, 1 hook fire, 1 stats row, 3/3 facts, `23.68s`).
- **Turn tax & recalls:** **0 tasks** had `turns_delta > 0`, **0 `.raw` recalls** needed, and **100% accuracy** (`18/18` both arms).

---

## 3. Per-Task Breakdown (`k=3` Medians)

| Task | Bucket | Turns (`raw`→`tkr`) | Post-Tool Input (`raw`→`tkr`) | Gem USD (`raw`→`tkr`) | S5.6 USD Δ | Wall Time (`raw`→`tkr`) | Truncs (`raw`→`tkr`) | `tkr` Hooks (3r) | `.raw` Recalls | Pass |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `git_cargo_triage` | Shell-Heavy | 2 → 2 | 4,740 → **3,499** (**-26.2%**) | `$0.0370` → **`$0.0344`** (**-7.0%**) | **-6.0%** | 17.9s → **15.3s** | 4 → **1** | 6 | 0 | 3/3 · 3/3 |
| `gh_web_audit` | Shell-Heavy | 2 → 2 | 5,737 → **2,286** (**-60.2%**) | `$0.0379` → **`$0.0323`** (**-14.7%**) | **-15.9%** | 21.1s → **18.4s** | 3 → **0** | 6 | 0 | 3/3 · 3/3 |
| `repo_search_and_clippy` | Shell-Heavy | 2 → 2 | 3,159 → 3,213 (`+1.7%`) | `$0.0349` → `$0.0352` (`+0.9%`) | `+0.9%` | 17.0s → 17.5s | 0 → **0** | 6 | 0 | 3/3 · 3/3 |
| `mixed_codebase_debug` | Mixed Coding | 3 → 3 | 5,635 → **5,616** (**-0.3%**) | `$0.0426` → `$0.0427` (`+0.2%`) | `+0.3%` | 23.4s → 23.9s | 0 → 0 | 3 | 0 | 3/3 · 3/3 |
| `mixed_registry_audit` | Mixed Coding | 2 → 2 | 4,946 → **4,720** (**-4.6%**) | `$0.0403` → **`$0.0392`** (**-2.7%**) | **-2.6%** | 17.8s → **17.1s** | 0 → 0 | 0 | 0 | 3/3 · 3/3 |
| `mixed_script_and_repeat_test` | Mixed Coding | 3 → 3 | 5,326 → 5,371 (`+0.8%`) | `$0.0433` → `$0.0440` (`+1.7%`) | `+1.5%` | 21.0s → 22.4s | 0 → 0 | 0 | 0 | 3/3 · 3/3 |

---

## 4. What Improved vs `tkr 1.31.2+dev (8935fc2)` & Honest Notes

1. **Mixed Coding flipped to neutral/slightly cheaper (`+1.3% → -0.2%` Gem / `-0.3%` S5.6):** No net Mixed Coding cost increase on `tkr 1.33.0`.
2. **Truncations dropped further (`7 → 1`, 86% fewer):** `gh_web_audit` stayed at **`0`** truncations (vs `3` in `raw`), `repo_search_and_clippy` dropped from `1 → 0`, and `git_cargo_triage` dropped `4 → 1`.
3. **`repo_search_and_clippy` tightened (`+2.4% → +0.9%`)** with `0` truncations.
4. **Why overall USD delta (`-3.4%`) stays modest on Neon Low:** Gemini Neon Low finishes all 3 Shell-Heavy tasks in 2 turns on `raw` (leaving no turn reduction on task medians, except `gh_web_audit` r2 `3 → 2`), so the ~16.7k fixed system prompt dominates total session cost.
