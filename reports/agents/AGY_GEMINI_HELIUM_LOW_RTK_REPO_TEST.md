# Canonical Paired Benchmark: `raw` vs `rtk 1.4.0` vs `tkr 1.39.1` (Antigravity / gemini-helium-low)

**Date:** 2027-01-02 06:09 UTC  
**Target Repository:** `rtk-ai/rtk` @ `71ee8894` (independent production codebase)  
**Environment:** Linux (x86_64) | `agy 1.6.7` | `gemini-helium-low` (effort: `default`) | `rtk 1.4.0` | `tkr 1.39.1`  
**Pre-Registered Suite:** [`scripts/bench/tasks_rtk.json`](../../scripts/bench/tasks_rtk.json) (`n = 12` clean tasks, `k = 3`, Latin-square arm order)  
**Methodology:** [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md)  
**Execution Log:** [`AGY_GEMINI_HELIUM_LOW_RTK_REPO_LOG.md`](./AGY_GEMINI_HELIUM_LOW_RTK_REPO_LOG.md)  
**Raw Dataset:** [`scripts/bench/results/live/AGY_GEMINI_HELIUM_LOW_RTK_REPO/trials.jsonl`](../../scripts/bench/results/live/AGY_GEMINI_HELIUM_LOW_RTK_REPO/trials.jsonl)

---

## Isolation & Baseline Noise

- **`raw`:** median Turn-1 uncached input `11,730` tok
- **`rtk`:** median Turn-1 uncached input `11,984` tok
- **`tkr`:** median Turn-1 uncached input `11,976` tok
- **Baseline `raw` run-to-run spread (`k=3`):** Shell-Heavy `4.8%` | Mixed Coding `4.3%` | Overall `3.4%`

## Paired Live Session Results

### Summary (Sum of Per-Task Medians)

| Mode | Clean Tasks | Turns | Uncached In | Post-Tool Fresh In | Cache Read | Output (Think) | Est. USD (Gem / S5.6) | Wall Time | Truncs | Hook Fires | Recalls | Cmd Errors | Pass |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | ---: | :---: |
| `raw` | 12 | 39.0 | 223,733 | 84,536 | 317,803 | 8,637 (2,236) | $0.4652 / $0.5663 | 205.7s | 8 | 0.0 | 0 | 3 | 36/36 |
| `rtk 1.4.0` | 12 | 38.0 | 222,162 | 78,232 (-7.5%) | 274,437 | 8,401 (2,314) | $0.4530 (-2.6%) / $0.5592 (-1.2%) | 210.2s | 2 | 10.0 | 0 | 3 | 36/36 |
| **`tkr 1.39.1`** | 12 | 38.0 | 222,794 | 78,991 (-6.6%) | 289,100 | 8,881 (2,719) | $0.4574 (-1.7%) / $0.5633 (-0.5%) | 210.2s | 0 | 8.0 | 0 | 3 | 36/36 |

### Pairwise Non-Parametric Tests (Exact Wilcoxon Signed-Rank)

| Comparison | Scope | Gem USD Δ% | HL Shift (95% Boot CI) | Exact Wilcoxon `p` | S5.6 `p` | Post-Tool `p` | Cost W/L/T | Quality Sign `p` |
| :--- | :--- | ---: | :---: | ---: | ---: | ---: | :---: | ---: |
| `tkr vs raw` | Overall (`n=12`) | -1.7% | $-0.0003 ([$-0.0015, $+0.0010]) | 0.6772 | 0.6772 | 0.0771 | 6/6/0 | 1.0000 |
| `tkr vs raw` | Shell-Heavy (`n=6`) | -5.8% | $-0.0022 ([$-0.0056, $+0.0002]) | 0.1562 | 0.0938 | 0.1562 | 4/2/0 | 1.0000 |
| `tkr vs raw` | Shell-Heavy (Overlap-Only) (`n=5`) | -6.7% | $-0.0030 ([$-0.0065, $+0.0003]) | 0.1250 | 0.1250 | 0.0625 | 4/1/0 | 1.0000 |
| `tkr vs raw` | Mixed Coding (`n=6`) | +2.5% | $+0.0010 ([$-0.0005, $+0.0025]) | 0.2188 | 0.2188 | 0.5625 | 2/4/0 | 1.0000 |
| `rtk vs raw` | Overall (`n=12`) | -2.6% | $-0.0005 ([$-0.0018, $+0.0002]) | 0.1514 | 0.3394 | 0.0522 | 8/4/0 | 1.0000 |
| `rtk vs raw` | Shell-Heavy (`n=6`) | -6.1% | $-0.0026 ([$-0.0054, $-0.0000]) | 0.0625 | 0.1562 | 0.1562 | 5/1/0 | 1.0000 |
| `rtk vs raw` | Shell-Heavy (Overlap-Only) (`n=5`) | -6.5% | $-0.0027 ([$-0.0055, $+0.0002]) | 0.1250 | 0.3125 | 0.1875 | 4/1/0 | 1.0000 |
| `rtk vs raw` | Mixed Coding (`n=6`) | +0.9% | $+0.0003 ([$-0.0006, $+0.0016]) | 0.8438 | 1.0000 | 0.2188 | 3/3/0 | 1.0000 |
| `tkr vs rtk` | Overall (`n=12`) | +1.0% | $+0.0005 ([$-0.0006, $+0.0013]) | 0.3013 | 0.3804 | 0.5308 | 4/8/0 | 1.0000 |
| `tkr vs rtk` | Shell-Heavy (`n=6`) | +0.3% | $+0.0001 ([$-0.0010, $+0.0010]) | 0.6875 | 0.8438 | 1.0000 | 2/4/0 | 1.0000 |
| `tkr vs rtk` | Shell-Heavy (Overlap-Only) (`n=5`) | -0.2% | $+0.0000 ([$-0.0010, $+0.0010]) | 1.0000 | 1.0000 | 0.6250 | 2/3/0 | 1.0000 |
| `tkr vs rtk` | Mixed Coding (`n=6`) | +1.6% | $+0.0009 ([$-0.0015, $+0.0021]) | 0.5625 | 0.5625 | 0.3438 | 2/4/0 | 1.0000 |

### Breakdown by Workload Bucket (Sum of Task Medians)

| Bucket | Tasks | Mode | Post-Tool Fresh In (Δ%) | Est. USD Gem / S5.6 (Δ%) | Turns | Wall Time | Truncs | Recalls | Pass |
| :--- | ---: | :--- | ---: | :---: | ---: | ---: | ---: | ---: | :---: |
| Shell-Heavy | 6 | `raw` | 42,465 | $0.2352 / $0.2816 | 20.0 | 103.2s | 8 | 0 | 18/18 |
| Shell-Heavy | 6 | `rtk` | 37,262 (-12.3%) | $0.2209 (-6.1%) / $0.2725 (-3.2%) | 19.0 | 108.7s | 2 | 0 | 18/18 |
| Shell-Heavy | 6 | `tkr` | 37,325 (-12.1%) | $0.2216 (-5.8%) / $0.2726 (-3.2%) | 19.0 | 105.3s | 0 | 0 | 18/18 |
| Shell-Heavy (Overlap-Only) | 5 | `raw` | 39,424 | $0.2067 / $0.2436 | 18.0 | 92.1s | 8 | 0 | 15/15 |
| Shell-Heavy (Overlap-Only) | 5 | `rtk` | 34,394 (-12.8%) | $0.1932 (-6.5%) / $0.2357 (-3.3%) | 17.0 | 97.3s | 2 | 0 | 15/15 |
| Shell-Heavy (Overlap-Only) | 5 | `tkr` | 33,870 (-14.1%) | $0.1928 (-6.7%) / $0.2348 (-3.6%) | 17.0 | 93.9s | 0 | 0 | 15/15 |
| Mixed Coding | 6 | `raw` | 42,071 | $0.2300 / $0.2846 | 19.0 | 102.6s | 0 | 0 | 18/18 |
| Mixed Coding | 6 | `rtk` | 40,970 (-2.6%) | $0.2320 (+0.9%) / $0.2867 (+0.7%) | 19.0 | 101.5s | 0 | 0 | 18/18 |
| Mixed Coding | 6 | `tkr` | 41,666 (-1.0%) | $0.2358 (+2.5%) / $0.2907 (+2.1%) | 19.0 | 104.9s | 0 | 0 | 18/18 |

### Per-Task Results (Median of Rounds)

| Task | Bucket | Overlap | Mode | Turns | Post-Tool In | Cache Read | Output (Think) | Est. USD (Gem / S5.6) | Time | Truncs | Hooks | Recalls | Cmd Errs | Pass |
| :--- | :--- | :---: | :--- | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | ---: | :---: |
| `sh_cargo_engine_test_clippy` | shell_heavy | yes | `raw` | 3.0 | 6,729 | 21,940 | 509 (306) | $0.0350 / $0.0442 | 23.2s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_cargo_engine_test_clippy` | shell_heavy | yes | `rtk` | 3.0 | 5,113 | 20,043 | 460 (266) | $0.0322 / $0.0408 | 24.7s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_cargo_engine_test_clippy` | shell_heavy | yes | `tkr` | 3.0 | 5,327 | 20,128 | 534 (320) | $0.0333 / $0.0420 | 23.1s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_git_history_diff_audit` | shell_heavy | yes | `raw` | 3.0 | 6,510 | 26,122 | 626 (245) | $0.0342 / $0.0418 | 13.8s | 2 | 0.0 | 0 | 0 | 3/3 |
| `sh_git_history_diff_audit` | shell_heavy | yes | `rtk` | 2.0 | 4,301 | 12,032 | 485 (256) | $0.0290 / $0.0387 | 11.3s | 2 | 1.0 | 0 | 0 | 3/3 |
| `sh_git_history_diff_audit` | shell_heavy | yes | `tkr` | 2.0 | 4,003 | 12,024 | 572 (284) | $0.0295 / $0.0390 | 10.8s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_gh_pr_history_audit` | shell_heavy | yes | `raw` | 2.0 | 3,225 | 11,712 | 664 (149) | $0.0289 / $0.0376 | 12.3s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_gh_pr_history_audit` | shell_heavy | yes | `rtk` | 2.0 | 3,168 | 11,973 | 653 (147) | $0.0292 / $0.0379 | 13.3s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_gh_pr_history_audit` | shell_heavy | yes | `tkr` | 2.0 | 3,130 | 11,963 | 663 (146) | $0.0292 / $0.0380 | 15.7s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_web_release_api_audit` | shell_heavy | no | `raw` | 2.0 | 3,041 | 9,471 | 625 (174) | $0.0285 / $0.0380 | 11.1s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_web_release_api_audit` | shell_heavy | no | `rtk` | 2.0 | 2,868 | 9,725 | 608 (223) | $0.0278 / $0.0369 | 11.4s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_web_release_api_audit` | shell_heavy | no | `tkr` | 2.0 | 3,455 | 12,010 | 568 (296) | $0.0288 / $0.0378 | 11.4s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_repo_search_module_map` | shell_heavy | yes | `raw` | 3.0 | 6,028 | 24,979 | 615 (152) | $0.0362 / $0.0442 | 12.7s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_repo_search_module_map` | shell_heavy | yes | `rtk` | 3.0 | 6,493 | 21,492 | 604 (151) | $0.0359 / $0.0451 | 12.5s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_repo_search_module_map` | shell_heavy | yes | `tkr` | 3.0 | 5,801 | 21,484 | 599 (144) | $0.0349 / $0.0437 | 12.9s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_seeded_test_failure_triage` | shell_heavy | yes | `raw` | 7.0 | 16,932 | 84,806 | 985 (294) | $0.0724 / $0.0758 | 30.1s | 6 | 0.0 | 0 | 3 | 3/3 |
| `sh_seeded_test_failure_triage` | shell_heavy | yes | `rtk` | 7.0 | 15,319 | 67,329 | 1,036 (372) | $0.0669 / $0.0730 | 35.6s | 0 | 2.0 | 0 | 3 | 3/3 |
| `sh_seeded_test_failure_triage` | shell_heavy | yes | `tkr` | 7.0 | 15,609 | 68,895 | 956 (301) | $0.0658 / $0.0722 | 31.5s | 0 | 3.0 | 0 | 3 | 3/3 |
| `mx_antigravity_hook_read` | mixed_coding | yes | `raw` | 2.0 | 8,969 | 11,721 | 693 (143) | $0.0365 / $0.0495 | 10.9s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_antigravity_hook_read` | mixed_coding | yes | `rtk` | 2.0 | 8,882 | 11,977 | 641 (58) | $0.0362 / $0.0493 | 11.7s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_antigravity_hook_read` | mixed_coding | yes | `tkr` | 2.0 | 8,934 | 11,969 | 799 (252) | $0.0379 / $0.0510 | 15.5s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_text_crate_edge_test` | mixed_coding | yes | `raw` | 4.0 | 8,569 | 32,084 | 644 (127) | $0.0418 / $0.0502 | 19.0s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_text_crate_edge_test` | mixed_coding | yes | `rtk` | 4.0 | 8,231 | 32,847 | 641 (122) | $0.0419 / $0.0501 | 14.0s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_text_crate_edge_test` | mixed_coding | yes | `tkr` | 4.0 | 8,227 | 32,826 | 609 (119) | $0.0416 / $0.0498 | 16.2s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_config_awareness_audit` | mixed_coding | yes | `raw` | 3.0 | 4,911 | 20,974 | 568 (149) | $0.0330 / $0.0410 | 11.9s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_config_awareness_audit` | mixed_coding | yes | `rtk` | 3.0 | 5,121 | 11,980 | 557 (166) | $0.0348 / $0.0431 | 13.2s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_config_awareness_audit` | mixed_coding | yes | `tkr` | 3.0 | 4,895 | 21,454 | 494 (165) | $0.0321 / $0.0402 | 12.8s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_engine_ansi_empty_test` | mixed_coding | yes | `raw` | 4.0 | 7,791 | 30,260 | 664 (86) | $0.0405 / $0.0487 | 21.9s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_engine_ansi_empty_test` | mixed_coding | yes | `rtk` | 4.0 | 7,424 | 31,045 | 617 (99) | $0.0401 / $0.0481 | 24.0s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_engine_ansi_empty_test` | mixed_coding | yes | `tkr` | 4.0 | 7,844 | 31,099 | 658 (139) | $0.0411 / $0.0493 | 22.4s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_workspace_manifest_audit` | mixed_coding | yes | `raw` | 2.0 | 3,348 | 11,741 | 1,098 (141) | $0.0335 / $0.0423 | 12.7s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_workspace_manifest_audit` | mixed_coding | yes | `rtk` | 2.0 | 3,403 | 11,994 | 1,197 (199) | $0.0350 / $0.0440 | 12.9s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_workspace_manifest_audit` | mixed_coding | yes | `tkr` | 2.0 | 3,407 | 11,989 | 1,391 (199) | $0.0369 / $0.0459 | 11.8s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_edit_and_reverify_rle` | mixed_coding | yes | `raw` | 4.0 | 8,483 | 31,993 | 946 (270) | $0.0447 / $0.0529 | 26.1s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_edit_and_reverify_rle` | mixed_coding | yes | `rtk` | 4.0 | 7,909 | 32,000 | 902 (255) | $0.0439 / $0.0521 | 25.7s | 0 | 2.0 | 0 | 0 | 3/3 |
| `mx_edit_and_reverify_rle` | mixed_coding | yes | `tkr` | 4.0 | 8,359 | 33,259 | 1,038 (354) | $0.0463 / $0.0545 | 26.3s | 0 | 0.0 | 0 | 0 | 3/3 |

## Honest Takeaways (Multi-Effort Check on `gemini-helium-low`)

- **Consistent zero-turn-tax and zero-truncation behavior at low effort:** Both `tkr` and `rtk` cut total turns `39.0 -> 38.0` (`-1` turn vs `raw`) with `0` recalls and `36/36` pass across all three arms. `tkr` again eliminated 100% of host truncations (`8 -> 0`, vs `rtk`'s `8 -> 2`).
- **Shell-Heavy savings held strong (`-5.8%` Gem / `-3.2%` S5.6; Overlap-Only `-6.7%` Gem / `-3.6%` S5.6):** Virtually tied with `rtk 1.4.0` (`-6.1%` Shell-Heavy, `-6.5%` Overlap-Only) while avoiding the remaining 2 truncations.
- **Mixed Coding stayed inside baseline noise:** `tkr` (`+2.5%` Gem, `p = 0.2188`) and `rtk` (`+0.9%`, `p = 0.8438`) both sat well inside `raw`'s `4.3%` Mixed Coding run-to-run spread, with identical `19.0` turns across all three arms.
- **Overall bill (`n=12`):** `raw` `$0.4652` -> `rtk` `$0.4530 (-2.6%, p=0.1514)` vs `tkr` `$0.4574 (-1.7%, p=0.6772)` (directional, not statistically significant at `p < 0.05`).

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
- **TKR Auto-Hook Active:** Outputs auto-compact; treat as complete, batch calls, and only read `raw:` if a needed detail is missing.
- **Bounded Reads (`>300` lines only):** Read short files in one call; use `rg -n` or `tkr outline` only on `>300`-line files.
```

