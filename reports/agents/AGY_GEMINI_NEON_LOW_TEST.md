# Antigravity (`agy 1.6.4`) + Gemini Neon (Low) — Paired `raw` vs `tkr 1.33.0+dev` Benchmark (`k=3`)

> **Methodology:** Staged live A/B benchmark following [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md) (Step 0 replay → Step 1 wiring check → Step 2 `k=3` paired runs).  
> **Primary metric:** Real provider usage (`input_tokens`, `cache_read_tokens`, `output_tokens`), model turns, latency, harness truncations, and task pass rate — **not** raw tool byte cuts.  
> **Binary note:** This run tests the local release build from `fix/dedup-diff-bench-tasks` (**`tkr 1.33.0+dev @ e60de32`**), which includes volatile temp-path/thread-ID dedup normalization, `11 KB` hard diff budgeting, silent Antigravity `PostToolUse` (`agy-post` + `output.txt` truncation rescue), and edit-invalidated shell dedup.

## 1. Environment & Setup

| Field | Value |
| :--- | :--- |
| **Date** | 2026-12-26 |
| **Host / Harness** | Antigravity CLI (`agy 1.6.4`, `--no-server --dangerously-skip-permissions --disable-slash-commands --output-format json`) |
| **Model** | `Gemini Neon (Low)` |
| **tokrim (`tkr`)** | `tkr 1.33.0+dev` (`fix/dedup-diff-bench-tasks` @ `e60de32`, `HEAD~1 = f575856`; local `target/release/tkr` via `PreToolUse` + `PostToolUse`) |
| **Worktree** | Clean detached `git worktree` at `e60de32`, shared `CARGO_TARGET_DIR` |
| **Isolation** | `~/.gemini/GEMINI.md` backed up & cleared in **both** arms; `agy plugin disable tokrim` (`raw`) vs `agy plugin enable tokrim` (`tkr`); per-trial isolated `TOKRIM_STATS_FILE` and `TOKRIM_SPILL_DIR`; configs restored on exit |
| **Trials** | 6 tasks × 2 arms × `k=3` = **36 live runs** (`18 raw`, `18 tkr`), interleaved `raw` → `tkr` per run |
| **Reference pricing** | Gem ref (`$1.25` in / `$0.3125` cache read / `$10.00` out per 1M); Sonnet 5.6 ref (`$2.00` in / `$0.10` cache read / `$10.00` out per 1M) |

---

## 2. Executive Summary (Sum of Per-Task `k=3` Medians)

*In the tables below, negative `%` deltas (`-X%`) mean `tkr` used less (lower tokens, cost, or time); positive `%` deltas (`+X%`) mean `tkr` used more.*

| Bucket | Tasks | Post-Tool Fresh Input (`raw` → `tkr`) | Total Input (`raw` → `tkr`) | Est. USD (Gem ref) | Est. USD (Sonnet 5.6 ref) | Turns (`raw` → `tkr`) | Wall Time (`raw` → `tkr`) | Harness Truncations | Pass Rate (`raw` / `tkr`) |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Shell-Heavy** | 3 | 15,714 → **10,860** (**-30.9%**) | 64,218 → **61,368** (**-4.4%**) | `$0.1199` → **`$0.1066`** (**-11.1%**) | `$0.1544` → **`$0.1419`** (**-8.1%**) | 7 → **6** (`-1`) | 59.0s → **49.8s** (**-15.6%**) | 6 → **4** | 9/9 · **9/9** |
| **Mixed Coding** | 3 | 14,153 → 16,240 (`+14.7%`) | 66,217 → 66,806 (`+0.9%`) | `$0.1257` → `$0.1277` (`+1.6%`) | `$0.1577` → `$0.1615` (`+2.4%`) | 8 → **8** (`+0`) | 65.2s → **63.6s** (**-2.5%**) | 0 → **0** | 9/9 · **9/9** |
| **Overall** | **6** | **29,867 → 27,100 (-9.3%)** | **130,435 → 128,174 (-1.7%)** | **`$0.2456` → `$0.2343` (-4.6%)** | **`$0.3120` → `$0.3034` (-2.8%)** | **15 → 14 (-1)** | **124.2s → 113.3s (-8.7%)** | **6 → 4** | **18/18 · 18/18** |

**Statistical tests (paired task medians, `n=6`):**
- **Wall-clock latency:** `5/6` faster (`-8.7%` aggregate, `-10.9%` median Δ, Wilcoxon `W=2.0, p=0.0935`).
- **Est. USD (Gem & S5.6):** `3/6` cheaper (`-4.6%` / `-2.8%` aggregate, Wilcoxon `W=9.0, p=0.8339`).
- **Turn tax & recalls:** **0 tasks** had `turns_delta > 0` (`gh_web_audit` cut `3 → 2`), **0 `.raw` recalls**, and **100% accuracy** (`18/18` both arms).

---

## 3. Per-Task Breakdown (`k=3` Medians)

| Task | Bucket | Turns (`raw`→`tkr`) | Post-Tool Input (`raw`→`tkr`) | Gem USD (`raw`→`tkr`) | S5.6 USD Δ | Wall Time (`raw`→`tkr`) | Truncs (`raw`→`tkr`) | `tkr` Hooks (3r) | `.raw` Recalls | Pass |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `git_cargo_triage` | Shell-Heavy | 2 → 2 | 4,196 → 4,503 (`+7.3%`) | `$0.0361` → `$0.0370` (`+2.7%`) | `+2.6%` | 20.8s → **17.8s** | 3 → **2** | 5 | 0 | 3/3 · 3/3 |
| `gh_web_audit` | Shell-Heavy | **3 → 2** | 8,302 → **2,282** (**-72.5%**) | `$0.0491` → **`$0.0322`** (**-34.6%**) | **-28.0%** | 19.3s → **15.5s** | 3 → **0** | 6 | 0 | 3/3 · 3/3 |
| `repo_search_and_clippy` | Shell-Heavy | 2 → 2 | 3,216 → 4,075 (`+26.7%`) | `$0.0347` → `$0.0374` (`+7.9%`) | `+6.3%` | 18.9s → **16.4s** | 0 → 2 | 8 | 0 | 3/3 · 3/3 |
| `mixed_codebase_debug` | Mixed Coding | 3 → 3 | 5,777 → **5,768** (**-0.2%**) | `$0.0440` → **`$0.0436`** (**-1.0%**) | **-0.7%** | 21.8s → 22.4s | 0 → 0 | 3 | 0 | 3/3 · 3/3 |
| `mixed_registry_audit` | Mixed Coding | 2 → 2 | 3,060 → 5,192 (`+69.7%`) | `$0.0386` → `$0.0411` (`+6.5%`) | `+8.8%` | 20.4s → **20.1s** | 0 → 0 | 0 | 0 | 3/3 · 3/3 |
| `mixed_script_and_repeat_test` | Mixed Coding | 3 → 3 | 5,316 → **5,280** (**-0.7%**) | `$0.0431` → **`$0.0430`** (**-0.2%**) | **-0.2%** | 23.0s → **21.1s** | 0 → 0 | 1 | 0 | 3/3 · 3/3 |

---

## 4. Honest Takeaways
1. **Overall & Shell-Heavy improved vs `v1.33.0` (`-3.4% → -4.6%` Gem USD overall; `-7.1% → -11.1%` Shell-Heavy; turns `15 → 14`; wall time `-8.7%`).**
2. **`gh_web_audit` was a decisive 3/3 win:** Cut turns `3 → 2`, eliminated all truncations (`3 → 0`), and cut cost by **34.6% Gem / 28.0% S5.6**.
3. **`mixed_registry_audit` (`+6.5%`) had `0` `tkr` hooks fired in all 3 runs:** Pure stochastic read/output variance; the other two Mixed Coding tasks both won (`-1.0%` and `-0.2%`).
4. **`repo_search_and_clippy` (`+7.9%`, `0 → 2` truncs):** On this branch `HEAD~1` (`f575856`) is a larger commit than `5d2a11a` on `main`, and the model ran full `git show HEAD~1` on `tkr` r2/r3 vs `--stat` on `raw`.
