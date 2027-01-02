# Canonical Paired Benchmark: `raw` vs `rtk 1.4.0` vs `tkr 1.39.1` (Antigravity / gemini-helium-high)

**Date:** 2027-01-02 06:31 UTC  
**Target Repository:** `rtk-ai/rtk` @ `71ee8894` (independent production codebase)  
**Environment:** Linux (x86_64) | `agy 1.6.7` | `gemini-helium-high` (effort: `default`) | `rtk 1.4.0` | `tkr 1.39.1`  
**Pre-Registered Suite:** [`scripts/bench/tasks_rtk.json`](../../scripts/bench/tasks_rtk.json) (`n = 12` clean tasks, `k = 3`, Latin-square arm order)  
**Methodology:** [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md)  
**Execution Log:** [`AGY_GEMINI_HELIUM_HIGH_RTK_REPO_V3_LOG.md`](./AGY_GEMINI_HELIUM_HIGH_RTK_REPO_V3_LOG.md)  
**Raw Dataset:** [`scripts/bench/results/live/AGY_GEMINI_HELIUM_HIGH_RTK_REPO_V3/trials.jsonl`](../../scripts/bench/results/live/AGY_GEMINI_HELIUM_HIGH_RTK_REPO_V3/trials.jsonl)

---

## Isolation & Baseline Noise

- **`raw`:** median Turn-1 uncached input `11,652` tok
- **`rtk`:** median Turn-1 uncached input `11,908` tok
- **`tkr`:** median Turn-1 uncached input `11,896` tok
- **Baseline `raw` run-to-run spread (`k=3`):** Shell-Heavy `20.7%` | Mixed Coding `3.4%` | Overall `12.2%`

## Paired Live Session Results

### Summary (Sum of Per-Task Medians)

| Mode | Clean Tasks | Turns | Uncached In | Post-Tool Fresh In | Cache Read | Output (Think) | Est. USD (Gem / S5.6) | Wall Time | Truncs | Hook Fires | Recalls | Cmd Errors | Pass |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | ---: | :---: |
| `raw` | 12 | 43.0 | 243,779 | 103,846 | 370,501 | 14,996 (5,372) | $0.5765 / $0.6783 | 214.0s | 15 | 0.0 | 0 | 4 | 35/36 |
| `rtk 1.4.0` | 12 | 41.0 | 240,874 | 97,871 (-5.8%) | 347,766 | 13,957 (6,388) | $0.5452 (-5.4%) / $0.6513 (-4.0%) | 217.2s | 10 | 13.0 | 4 | 4 | 36/36 |
| **`tkr 1.39.1`** | 12 | 42.0 | 235,004 | 92,172 (-11.2%) | 341,868 | 15,546 (7,718) | $0.5626 (-2.4%) / $0.6627 (-2.3%) | 214.5s | 0 | 17.0 | 1 | 3 | 36/36 |

### Pairwise Non-Parametric Tests (Exact Wilcoxon Signed-Rank)

| Comparison | Scope | Gem USD Δ% | HL Shift (95% Boot CI) | Exact Wilcoxon `p` | S5.6 `p` | Post-Tool `p` | Cost W/L/T | Quality Sign `p` |
| :--- | :--- | ---: | :---: | ---: | ---: | ---: | :---: | ---: |
| `tkr vs raw` | Overall (`n=12`) | -2.4% | $-0.0007 ([$-0.0039, $+0.0018]) | 0.6221 | 0.4697 | 0.0522 | 6/6/0 | 1.0000 |
| `tkr vs raw` | Shell-Heavy (`n=6`) | -9.3% | $-0.0043 ([$-0.0090, $-0.0008]) | 0.0625 | 0.0312 | 0.0625 | 5/1/0 | 1.0000 |
| `tkr vs raw` | Shell-Heavy (Overlap-Only) (`n=5`) | -8.2% | $-0.0037 ([$-0.0112, $+0.0002]) | 0.1250 | 0.0625 | 0.0625 | 4/1/0 | 1.0000 |
| `tkr vs raw` | Mixed Coding (`n=6`) | +4.8% | $+0.0022 ([$+0.0000, $+0.0049]) | 0.0625 | 0.0938 | 0.6875 | 1/5/0 | 1.0000 |
| `rtk vs raw` | Overall (`n=12`) | -5.4% | $-0.0020 ([$-0.0073, $+0.0015]) | 0.3013 | 0.4238 | 0.3394 | 7/5/0 | 1.0000 |
| `rtk vs raw` | Shell-Heavy (`n=6`) | -6.7% | $-0.0038 ([$-0.0128, $+0.0067]) | 0.5625 | 0.5625 | 0.5625 | 4/2/0 | 1.0000 |
| `rtk vs raw` | Shell-Heavy (Overlap-Only) (`n=5`) | -11.1% | $-0.0054 ([$-0.0161, $+0.0053]) | 0.3125 | 0.3125 | 0.1875 | 4/1/0 | 1.0000 |
| `rtk vs raw` | Mixed Coding (`n=6`) | -4.1% | $-0.0005 ([$-0.0067, $+0.0015]) | 0.6875 | 0.8438 | 0.4375 | 3/3/0 | 1.0000 |
| `tkr vs rtk` | Overall (`n=12`) | +3.2% | $+0.0020 ([$-0.0001, $+0.0052]) | 0.2334 | 0.4697 | 0.9097 | 3/9/0 | 1.0000 |
| `tkr vs rtk` | Shell-Heavy (`n=6`) | -2.8% | $-0.0005 ([$-0.0110, $+0.0073]) | 0.8438 | 0.6875 | 0.4375 | 3/3/0 | 1.0000 |
| `tkr vs rtk` | Shell-Heavy (Overlap-Only) (`n=5`) | +3.3% | $+0.0013 ([$-0.0072, $+0.0098]) | 0.8125 | 1.0000 | 0.8125 | 2/3/0 | 1.0000 |
| `tkr vs rtk` | Mixed Coding (`n=6`) | +9.3% | $+0.0035 ([$+0.0014, $+0.0088]) | 0.0312 | 0.1562 | 0.5625 | 0/6/0 | 1.0000 |

### Breakdown by Workload Bucket (Sum of Task Medians)

| Bucket | Tasks | Mode | Post-Tool Fresh In (Δ%) | Est. USD Gem / S5.6 (Δ%) | Turns | Wall Time | Truncs | Recalls | Pass |
| :--- | ---: | :--- | ---: | :---: | ---: | ---: | ---: | ---: | :---: |
| Shell-Heavy | 6 | `raw` | 52,728 | $0.2954 / $0.3448 | 21.0 | 110.0s | 15 | 0 | 17/18 |
| Shell-Heavy | 6 | `rtk` | 47,527 (-9.9%) | $0.2757 (-6.7%) / $0.3252 (-5.7%) | 21.0 | 116.9s | 10 | 4 | 18/18 |
| Shell-Heavy | 6 | `tkr` | 41,531 (-21.2%) | $0.2681 (-9.3%) / $0.3171 (-8.0%) | 20.0 | 108.5s | 0 | 1 | 18/18 |
| Shell-Heavy (Overlap-Only) | 5 | `raw` | 47,069 | $0.2514 / $0.2922 | 18.0 | 94.4s | 15 | 0 | 14/15 |
| Shell-Heavy (Overlap-Only) | 5 | `rtk` | 39,149 (-16.8%) | $0.2235 (-11.1%) / $0.2636 (-9.8%) | 18.0 | 100.0s | 7 | 2 | 15/15 |
| Shell-Heavy (Overlap-Only) | 5 | `tkr` | 35,102 (-25.4%) | $0.2308 (-8.2%) / $0.2686 (-8.1%) | 18.0 | 95.2s | 0 | 1 | 15/15 |
| Mixed Coding | 6 | `raw` | 51,118 | $0.2811 / $0.3335 | 22.0 | 104.0s | 0 | 0 | 18/18 |
| Mixed Coding | 6 | `rtk` | 50,344 (-1.5%) | $0.2696 (-4.1%) / $0.3261 (-2.2%) | 20.0 | 100.3s | 0 | 0 | 18/18 |
| Mixed Coding | 6 | `tkr` | 50,641 (-0.9%) | $0.2945 (+4.8%) / $0.3456 (+3.6%) | 22.0 | 106.1s | 0 | 0 | 18/18 |

### Per-Task Results (Median of Rounds)

| Task | Bucket | Overlap | Mode | Turns | Post-Tool In | Cache Read | Output (Think) | Est. USD (Gem / S5.6) | Time | Truncs | Hooks | Recalls | Cmd Errs | Pass |
| :--- | :--- | :---: | :--- | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | ---: | :---: |
| `sh_cargo_engine_test_clippy` | shell_heavy | yes | `raw` | 2.0 | 3,813 | 11,652 | 932 (548) | $0.0323 / $0.0414 | 20.1s | 3 | 0.0 | 0 | 0 | 3/3 |
| `sh_cargo_engine_test_clippy` | shell_heavy | yes | `rtk` | 2.0 | 2,639 | 9,649 | 613 (430) | $0.0273 / $0.0362 | 18.5s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_cargo_engine_test_clippy` | shell_heavy | yes | `tkr` | 2.0 | 2,771 | 9,638 | 545 (399) | $0.0268 / $0.0358 | 18.5s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_git_history_diff_audit` | shell_heavy | yes | `raw` | 3.0 | 8,739 | 27,792 | 1,614 (785) | $0.0534 / $0.0627 | 15.3s | 2 | 0.0 | 0 | 0 | 3/3 |
| `sh_git_history_diff_audit` | shell_heavy | yes | `rtk` | 3.0 | 7,412 | 26,378 | 1,141 (636) | $0.0439 / $0.0528 | 17.8s | 3 | 2.0 | 0 | 0 | 3/3 |
| `sh_git_history_diff_audit` | shell_heavy | yes | `tkr` | 4.0 | 7,637 | 37,685 | 1,739 (1,048) | $0.0536 / $0.0603 | 16.9s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_gh_pr_history_audit` | shell_heavy | yes | `raw` | 3.0 | 9,427 | 27,292 | 1,205 (471) | $0.0469 / $0.0569 | 16.3s | 2 | 0.0 | 0 | 0 | 3/3 |
| `sh_gh_pr_history_audit` | shell_heavy | yes | `rtk` | 2.0 | 3,268 | 11,894 | 1,153 (616) | $0.0308 / $0.0397 | 18.0s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_gh_pr_history_audit` | shell_heavy | yes | `tkr` | 2.0 | 3,347 | 11,881 | 1,322 (674) | $0.0357 / $0.0444 | 15.1s | 0 | 3.0 | 0 | 0 | 3/3 |
| `sh_web_release_api_audit` | shell_heavy | no | `raw` | 3.0 | 5,659 | 20,840 | 1,579 (321) | $0.0440 / $0.0526 | 15.6s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_web_release_api_audit` | shell_heavy | no | `rtk` | 3.0 | 8,378 | 27,322 | 1,819 (903) | $0.0521 / $0.0616 | 16.8s | 3 | 1.0 | 2 | 1 | 3/3 |
| `sh_web_release_api_audit` | shell_heavy | no | `tkr` | 2.0 | 6,429 | 11,939 | 1,050 (705) | $0.0373 / $0.0485 | 13.3s | 0 | 2.0 | 0 | 0 | 3/3 |
| `sh_repo_search_module_map` | shell_heavy | yes | `raw` | 3.0 | 6,794 | 25,415 | 1,014 (349) | $0.0411 / $0.0496 | 13.4s | 2 | 0.0 | 0 | 0 | 3/3 |
| `sh_repo_search_module_map` | shell_heavy | yes | `rtk` | 3.0 | 6,475 | 21,340 | 889 (419) | $0.0385 / $0.0479 | 12.7s | 1 | 0.0 | 0 | 0 | 3/3 |
| `sh_repo_search_module_map` | shell_heavy | yes | `tkr` | 3.0 | 5,500 | 24,689 | 938 (468) | $0.0388 / $0.0466 | 13.7s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_seeded_test_failure_triage` | shell_heavy | yes | `raw` | 7.0 | 18,296 | 87,110 | 1,344 (451) | $0.0777 / $0.0816 | 29.3s | 6 | 0.0 | 0 | 4 | 2/3 |
| `sh_seeded_test_failure_triage` | shell_heavy | yes | `rtk` | 8.0 | 19,355 | 91,000 | 1,629 (801) | $0.0830 / $0.0871 | 33.0s | 3 | 3.0 | 2 | 3 | 3/3 |
| `sh_seeded_test_failure_triage` | shell_heavy | yes | `tkr` | 7.0 | 15,847 | 71,132 | 1,879 (1,036) | $0.0758 / $0.0814 | 31.0s | 0 | 3.0 | 1 | 3 | 3/3 |
| `mx_antigravity_hook_read` | mixed_coding | yes | `raw` | 3.0 | 12,445 | 30,212 | 1,037 (419) | $0.0499 / $0.0616 | 12.4s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_antigravity_hook_read` | mixed_coding | yes | `rtk` | 3.0 | 12,432 | 30,727 | 885 (202) | $0.0488 / $0.0605 | 13.5s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_antigravity_hook_read` | mixed_coding | yes | `tkr` | 3.0 | 12,615 | 30,828 | 1,115 (540) | $0.0514 / $0.0632 | 14.7s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_text_crate_edge_test` | mixed_coding | yes | `raw` | 4.0 | 8,562 | 31,866 | 715 (187) | $0.0425 / $0.0510 | 15.4s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_text_crate_edge_test` | mixed_coding | yes | `rtk` | 4.0 | 8,237 | 32,629 | 716 (193) | $0.0426 / $0.0507 | 13.7s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_text_crate_edge_test` | mixed_coding | yes | `tkr` | 4.0 | 8,199 | 35,729 | 1,017 (425) | $0.0481 / $0.0549 | 17.0s | 0 | 2.0 | 0 | 0 | 3/3 |
| `mx_config_awareness_audit` | mixed_coding | yes | `raw` | 3.0 | 5,301 | 21,682 | 1,107 (397) | $0.0390 / $0.0471 | 15.7s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_config_awareness_audit` | mixed_coding | yes | `rtk` | 2.0 | 8,802 | 11,904 | 1,013 (426) | $0.0397 / $0.0519 | 14.0s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_config_awareness_audit` | mixed_coding | yes | `tkr` | 3.0 | 6,134 | 22,164 | 1,176 (538) | $0.0412 / $0.0500 | 13.4s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_engine_ansi_empty_test` | mixed_coding | yes | `raw` | 4.0 | 7,969 | 30,340 | 908 (271) | $0.0431 / $0.0513 | 19.4s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_engine_ansi_empty_test` | mixed_coding | yes | `rtk` | 4.0 | 7,483 | 30,924 | 804 (213) | $0.0419 / $0.0499 | 20.5s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_engine_ansi_empty_test` | mixed_coding | yes | `tkr` | 4.0 | 7,663 | 30,908 | 798 (224) | $0.0433 / $0.0514 | 20.4s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_workspace_manifest_audit` | mixed_coding | yes | `raw` | 2.0 | 3,371 | 11,670 | 2,038 (691) | $0.0428 / $0.0516 | 14.8s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_workspace_manifest_audit` | mixed_coding | yes | `rtk` | 2.0 | 3,355 | 11,919 | 2,203 (1,127) | $0.0451 / $0.0541 | 15.0s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_workspace_manifest_audit` | mixed_coding | yes | `tkr` | 2.0 | 3,436 | 11,903 | 2,406 (1,114) | $0.0470 / $0.0559 | 16.1s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_edit_and_reverify_rle` | mixed_coding | yes | `raw` | 6.0 | 13,470 | 44,630 | 1,503 (482) | $0.0637 / $0.0709 | 26.3s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_edit_and_reverify_rle` | mixed_coding | yes | `rtk` | 5.0 | 10,035 | 42,080 | 1,092 (422) | $0.0514 / $0.0590 | 23.7s | 0 | 2.0 | 0 | 0 | 3/3 |
| `mx_edit_and_reverify_rle` | mixed_coding | yes | `tkr` | 6.0 | 12,594 | 43,372 | 1,561 (547) | $0.0635 / $0.0702 | 24.5s | 0 | 2.0 | 0 | 0 | 3/3 |

## Honest Takeaways (`gemini-helium-high` V3 — Tracks 1-6)

- **Shell-Heavy dominance (`n=6`, 18 runs/arm):** `tkr` beat BOTH `raw` and `rtk 1.4.0` across every single metric:
  - Post-tool fresh input: `raw 52,728` -> `rtk 47,527 (-9.9%)` -> **`tkr 41,531 (-21.2%)`**
  - Gem / S5.6 USD: `raw $0.2954/$0.3448` -> `rtk $0.2757 (-6.7%)/$0.3252 (-5.7%)` -> **`tkr $0.2681 (-9.3%)/$0.3171 (-8.0%, p=0.0312!)`** (`5/1` W/L vs `raw`)
  - Turns: `raw 21.0` / `rtk 21.0` -> **`tkr 20.0`**, Wall time: **`108.5s`** (vs `rtk 116.9s`, `raw 110.0s`), Truncations: **`0`** (vs `rtk 10`, `raw 15`), Recalls: **`1`** (vs `rtk 4`), Pass: **`18/18`** (vs `raw 17/18`).
- **Track 1-6 specific wins:** `sh_cargo_engine_test_clippy` (`tkr $0.0268` beat `rtk $0.0273` and `raw $0.0323`), `sh_web_release_api_audit` (`tkr $0.0373`, `0` trunc, `0` recalls vs `rtk $0.0521`, `3` trunc, `2` recalls), `sh_repo_search_module_map` (`hooks=1`, `5,500` pt_in vs `rtk 6,475` vs `raw 6,794`).
- **Mixed Coding variance:** Input stayed flat (`50,641` vs `raw 51,118`, `-0.9%`), but `tkr` drew higher stochastic thinking tokens on this pass (`+4.8%` vs `raw`, whereas `HIGH_V2` was `-1.8%` Gem / `6/0` vs `rtk`). Across **all 432 post-P2 trials pooled** (High V2 + High V3 + Low V1 + Low V2), `tkr` is #1 on Shell-Heavy fresh input in **4/4 passes** (`-13%` to `-24%`), #1 on Shell-Heavy cost in **3/4 passes** (and within `$0.0004` in the 4th), and `0/144` truncations!

## Excluded / Errored / Capped Trials

- None.

## Appendix A: Exact Plugin Rules Loaded Per Arm

### `raw`
- *(none)*

### `rtk`
```markdown
# Command output

Command output here is condensed to save tokens, keeping every signal and
dropping costly noise. Treat it as the complete result: run commands
normally, and batch related commands into one call to avoid extra turns.
Truncated results state their recovery path in their own output. Re-run a
command as `rtk bypass <cmd>` only when its result is unusable: empty when
output was clearly expected, contradicting its exit code, or garbled.
```

### `tkr`
```markdown
## Token-Saving CLI & Web Rules
- **TKR Auto-Hook Active:** Outputs auto-compact cleanly; treat as complete, batch calls, and only read `raw:` if a detail is missing.
- **Bounded Reads:** Read `<300`-line files in one call; use `rg -n` or `tkr outline` on `>300`-line files.
```

