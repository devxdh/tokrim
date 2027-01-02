# Canonical Paired Benchmark: `raw` vs `rtk 1.4.0` vs `tkr 1.39.1` (Antigravity / gemini-helium-high)

**Date:** 2027-01-02 05:57 UTC  
**Target Repository:** `rtk-ai/rtk` @ `71ee8894` (independent production codebase)  
**Environment:** Linux (x86_64) | `agy 1.6.7` | `gemini-helium-high` (effort: `default`) | `rtk 1.4.0` | `tkr 1.39.1`  
**Pre-Registered Suite:** [`scripts/bench/tasks_rtk.json`](../../scripts/bench/tasks_rtk.json) (`n = 12` clean tasks, `k = 3`, Latin-square arm order)  
**Methodology:** [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md)  
**Execution Log:** [`AGY_GEMINI_HELIUM_HIGH_RTK_REPO_V2_LOG.md`](./AGY_GEMINI_HELIUM_HIGH_RTK_REPO_V2_LOG.md)  
**Raw Dataset:** [`scripts/bench/results/live/AGY_GEMINI_HELIUM_HIGH_RTK_REPO_V2/trials.jsonl`](../../scripts/bench/results/live/AGY_GEMINI_HELIUM_HIGH_RTK_REPO_V2/trials.jsonl)

---

## Isolation & Baseline Noise

- **`raw`:** median Turn-1 uncached input `11,728` tok
- **`rtk`:** median Turn-1 uncached input `11,982` tok
- **`tkr`:** median Turn-1 uncached input `11,968` tok
- **Baseline `raw` run-to-run spread (`k=3`):** Shell-Heavy `6.8%` | Mixed Coding `5.6%` | Overall `4.8%`

## Paired Live Session Results

### Summary (Sum of Per-Task Medians)

| Mode | Clean Tasks | Turns | Uncached In | Post-Tool Fresh In | Cache Read | Output (Think) | Est. USD (Gem / S5.6) | Wall Time | Truncs | Hook Fires | Recalls | Cmd Errors | Pass |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | ---: | :---: |
| `raw` | 12 | 41.0 | 237,475 | 96,629 | 352,306 | 14,939 (6,113) | $0.5552 / $0.6591 | 242.6s | 13 | 0.0 | 0 | 5 | 36/36 |
| `rtk 1.4.0` | 12 | 43.0 | 238,236 | 94,355 (-2.4%) | 366,465 | 16,522 (7,744) | $0.5799 (+4.4%) / $0.6818 (+3.4%) | 248.6s | 6 | 16.0 | 2 | 4 | 36/36 |
| **`tkr 1.39.1`** | 12 | 41.0 | 236,214 | 92,450 (-4.3%) | 337,973 | 14,034 (6,639) | $0.5428 (-2.2%) / $0.6474 (-1.8%) | 230.5s | 0 | 12.0 | 0 | 4 | 36/36 |

### Pairwise Non-Parametric Tests (Exact Wilcoxon Signed-Rank)

| Comparison | Scope | Gem USD Δ% | HL Shift (95% Boot CI) | Exact Wilcoxon `p` | S5.6 `p` | Post-Tool `p` | Cost W/L/T | Quality Sign `p` |
| :--- | :--- | ---: | :---: | ---: | ---: | ---: | :---: | ---: |
| `tkr vs raw` | Overall (`n=12`) | -2.2% | $-0.0011 ([$-0.0023, $-0.0001]) | 0.0522 | 0.1514 | 0.1763 | 9/3/0 | 1.0000 |
| `tkr vs raw` | Shell-Heavy (`n=6`) | -2.6% | $-0.0015 ([$-0.0033, $+0.0011]) | 0.3125 | 0.5625 | 0.3125 | 4/2/0 | 1.0000 |
| `tkr vs raw` | Shell-Heavy (Overlap-Only) (`n=5`) | -2.2% | $-0.0009 ([$-0.0033, $+0.0022]) | 0.4375 | 0.3125 | 0.0625 | 3/2/0 | 1.0000 |
| `tkr vs raw` | Mixed Coding (`n=6`) | -1.8% | $-0.0009 ([$-0.0020, $+0.0002]) | 0.1562 | 0.1562 | 0.6875 | 5/1/0 | 1.0000 |
| `rtk vs raw` | Overall (`n=12`) | +4.4% | $+0.0018 ([$-0.0010, $+0.0061]) | 0.2334 | 0.2661 | 0.3394 | 3/9/0 | 1.0000 |
| `rtk vs raw` | Shell-Heavy (`n=6`) | +0.6% | $-0.0002 ([$-0.0067, $+0.0061]) | 1.0000 | 1.0000 | 0.4375 | 3/3/0 | 1.0000 |
| `rtk vs raw` | Shell-Heavy (Overlap-Only) (`n=5`) | -2.1% | $-0.0009 ([$-0.0072, $+0.0055]) | 0.6250 | 0.4375 | 0.0625 | 3/2/0 | 1.0000 |
| `rtk vs raw` | Mixed Coding (`n=6`) | +8.4% | $+0.0047 ([$+0.0006, $+0.0096]) | 0.0312 | 0.0625 | 1.0000 | 0/6/0 | 1.0000 |
| `tkr vs rtk` | Overall (`n=12`) | -6.4% | $-0.0032 ([$-0.0074, $+0.0009]) | 0.0640 | 0.0425 | 0.6221 | 9/3/0 | 1.0000 |
| `tkr vs rtk` | Shell-Heavy (`n=6`) | -3.2% | $-0.0015 ([$-0.0074, $+0.0034]) | 0.5625 | 0.4375 | 0.4375 | 3/3/0 | 1.0000 |
| `tkr vs rtk` | Shell-Heavy (Overlap-Only) (`n=5`) | -0.1% | $-0.0002 ([$-0.0059, $+0.0038]) | 1.0000 | 0.8125 | 0.6250 | 2/3/0 | 1.0000 |
| `tkr vs rtk` | Mixed Coding (`n=6`) | -9.5% | $-0.0049 ([$-0.0099, $-0.0008]) | 0.0312 | 0.0312 | 0.6875 | 6/0/0 | 1.0000 |

### Breakdown by Workload Bucket (Sum of Task Medians)

| Bucket | Tasks | Mode | Post-Tool Fresh In (Δ%) | Est. USD Gem / S5.6 (Δ%) | Turns | Wall Time | Truncs | Recalls | Pass |
| :--- | ---: | :--- | ---: | :---: | ---: | ---: | ---: | ---: | :---: |
| Shell-Heavy | 6 | `raw` | 47,595 | $0.2824 / $0.3315 | 20.0 | 127.1s | 13 | 0 | 18/18 |
| Shell-Heavy | 6 | `rtk` | 45,249 (-4.9%) | $0.2841 (+0.6%) / $0.3310 (-0.1%) | 22.0 | 131.2s | 6 | 2 | 18/18 |
| Shell-Heavy | 6 | `tkr` | 44,843 (-5.8%) | $0.2750 (-2.6%) / $0.3267 (-1.5%) | 20.0 | 119.1s | 0 | 0 | 18/18 |
| Shell-Heavy (Overlap-Only) | 5 | `raw` | 42,004 | $0.2412 / $0.2817 | 17.0 | 109.5s | 13 | 0 | 15/15 |
| Shell-Heavy (Overlap-Only) | 5 | `rtk` | 37,236 (-11.4%) | $0.2361 (-2.1%) / $0.2738 (-2.8%) | 19.0 | 115.1s | 3 | 2 | 15/15 |
| Shell-Heavy (Overlap-Only) | 5 | `tkr` | 36,780 (-12.4%) | $0.2359 (-2.2%) / $0.2750 (-2.4%) | 18.0 | 105.5s | 0 | 0 | 15/15 |
| Mixed Coding | 6 | `raw` | 49,034 | $0.2728 / $0.3276 | 21.0 | 115.5s | 0 | 0 | 18/18 |
| Mixed Coding | 6 | `rtk` | 49,106 (+0.1%) | $0.2958 (+8.4%) / $0.3507 (+7.1%) | 21.0 | 117.4s | 0 | 0 | 18/18 |
| Mixed Coding | 6 | `tkr` | 47,607 (-2.9%) | $0.2678 (-1.8%) / $0.3207 (-2.1%) | 21.0 | 111.4s | 0 | 0 | 18/18 |

### Per-Task Results (Median of Rounds)

| Task | Bucket | Overlap | Mode | Turns | Post-Tool In | Cache Read | Output (Think) | Est. USD (Gem / S5.6) | Time | Truncs | Hooks | Recalls | Cmd Errs | Pass |
| :--- | :--- | :---: | :--- | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | ---: | :---: |
| `sh_cargo_engine_test_clippy` | shell_heavy | yes | `raw` | 3.0 | 6,751 | 22,071 | 788 (513) | $0.0386 / $0.0478 | 24.2s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_cargo_engine_test_clippy` | shell_heavy | yes | `rtk` | 3.0 | 5,138 | 20,072 | 724 (517) | $0.0324 / $0.0410 | 22.2s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_cargo_engine_test_clippy` | shell_heavy | yes | `tkr` | 3.0 | 5,390 | 20,141 | 737 (542) | $0.0354 / $0.0441 | 23.3s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_git_history_diff_audit` | shell_heavy | yes | `raw` | 3.0 | 8,250 | 27,827 | 1,668 (776) | $0.0485 / $0.0570 | 17.8s | 3 | 0.0 | 0 | 0 | 3/3 |
| `sh_git_history_diff_audit` | shell_heavy | yes | `rtk` | 4.0 | 7,871 | 37,302 | 1,633 (992) | $0.0535 / $0.0601 | 20.9s | 2 | 3.0 | 0 | 0 | 3/3 |
| `sh_git_history_diff_audit` | shell_heavy | yes | `tkr` | 3.0 | 4,962 | 24,419 | 1,610 (981) | $0.0476 / $0.0551 | 16.5s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_gh_pr_history_audit` | shell_heavy | yes | `raw` | 2.0 | 3,795 | 11,716 | 1,584 (912) | $0.0389 / $0.0480 | 17.9s | 1 | 0.0 | 0 | 0 | 3/3 |
| `sh_gh_pr_history_audit` | shell_heavy | yes | `rtk` | 2.0 | 3,299 | 11,963 | 891 (341) | $0.0317 / $0.0406 | 15.0s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_gh_pr_history_audit` | shell_heavy | yes | `tkr` | 2.0 | 3,710 | 11,953 | 1,261 (632) | $0.0355 / $0.0445 | 14.3s | 0 | 3.0 | 0 | 0 | 3/3 |
| `sh_web_release_api_audit` | shell_heavy | no | `raw` | 3.0 | 5,591 | 20,988 | 1,294 (282) | $0.0412 / $0.0498 | 17.6s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_web_release_api_audit` | shell_heavy | no | `rtk` | 3.0 | 8,013 | 27,405 | 1,441 (668) | $0.0480 / $0.0572 | 16.1s | 3 | 2.0 | 0 | 0 | 3/3 |
| `sh_web_release_api_audit` | shell_heavy | no | `tkr` | 2.0 | 8,063 | 12,015 | 1,031 (728) | $0.0392 / $0.0517 | 13.6s | 0 | 2.0 | 0 | 0 | 3/3 |
| `sh_repo_search_module_map` | shell_heavy | yes | `raw` | 3.0 | 6,758 | 25,551 | 1,181 (486) | $0.0432 / $0.0516 | 15.6s | 3 | 0.0 | 0 | 0 | 3/3 |
| `sh_repo_search_module_map` | shell_heavy | yes | `rtk` | 3.0 | 4,775 | 24,077 | 1,122 (531) | $0.0410 / $0.0484 | 15.1s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_repo_search_module_map` | shell_heavy | yes | `tkr` | 3.0 | 6,352 | 24,703 | 1,239 (668) | $0.0432 / $0.0515 | 15.7s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_seeded_test_failure_triage` | shell_heavy | yes | `raw` | 6.0 | 16,450 | 74,109 | 1,358 (570) | $0.0720 / $0.0773 | 33.9s | 6 | 0.0 | 0 | 5 | 3/3 |
| `sh_seeded_test_failure_triage` | shell_heavy | yes | `rtk` | 7.0 | 16,153 | 69,949 | 2,039 (958) | $0.0774 / $0.0837 | 41.8s | 1 | 3.0 | 2 | 4 | 3/3 |
| `sh_seeded_test_failure_triage` | shell_heavy | yes | `tkr` | 7.0 | 16,366 | 71,666 | 1,710 (799) | $0.0742 / $0.0797 | 35.8s | 0 | 3.0 | 0 | 4 | 3/3 |
| `mx_antigravity_hook_read` | mixed_coding | yes | `raw` | 3.0 | 12,452 | 30,365 | 981 (393) | $0.0497 / $0.0615 | 14.4s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_antigravity_hook_read` | mixed_coding | yes | `rtk` | 3.0 | 12,449 | 30,865 | 1,881 (1,129) | $0.0590 / $0.0708 | 16.4s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_antigravity_hook_read` | mixed_coding | yes | `tkr` | 3.0 | 12,432 | 30,856 | 847 (340) | $0.0486 / $0.0603 | 14.7s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_text_crate_edge_test` | mixed_coding | yes | `raw` | 4.0 | 8,466 | 32,476 | 744 (229) | $0.0428 / $0.0513 | 17.3s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_text_crate_edge_test` | mixed_coding | yes | `rtk` | 4.0 | 8,053 | 33,250 | 759 (234) | $0.0430 / $0.0510 | 15.6s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_text_crate_edge_test` | mixed_coding | yes | `tkr` | 4.0 | 8,283 | 32,814 | 705 (175) | $0.0426 / $0.0508 | 16.6s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_config_awareness_audit` | mixed_coding | yes | `raw` | 3.0 | 6,653 | 21,772 | 1,049 (363) | $0.0399 / $0.0501 | 12.8s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_config_awareness_audit` | mixed_coding | yes | `rtk` | 3.0 | 6,724 | 22,447 | 1,175 (610) | $0.0415 / $0.0523 | 14.8s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_config_awareness_audit` | mixed_coding | yes | `tkr` | 3.0 | 5,074 | 22,314 | 1,002 (346) | $0.0383 / $0.0464 | 12.6s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_engine_ansi_empty_test` | mixed_coding | yes | `raw` | 4.0 | 7,879 | 30,439 | 842 (179) | $0.0424 / $0.0507 | 22.7s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_engine_ansi_empty_test` | mixed_coding | yes | `rtk` | 4.0 | 7,677 | 31,412 | 896 (372) | $0.0433 / $0.0514 | 23.1s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_engine_ansi_empty_test` | mixed_coding | yes | `tkr` | 4.0 | 7,845 | 31,098 | 770 (169) | $0.0422 / $0.0504 | 21.8s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_workspace_manifest_audit` | mixed_coding | yes | `raw` | 2.0 | 3,317 | 11,740 | 2,315 (1,000) | $0.0456 / $0.0544 | 17.7s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_workspace_manifest_audit` | mixed_coding | yes | `rtk` | 2.0 | 3,383 | 11,986 | 2,359 (818) | $0.0465 / $0.0555 | 17.1s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_workspace_manifest_audit` | mixed_coding | yes | `tkr` | 2.0 | 3,385 | 11,979 | 2,009 (879) | $0.0431 / $0.0521 | 15.7s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_edit_and_reverify_rle` | mixed_coding | yes | `raw` | 5.0 | 10,267 | 43,252 | 1,135 (410) | $0.0524 / $0.0597 | 30.7s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_edit_and_reverify_rle` | mixed_coding | yes | `rtk` | 5.0 | 10,820 | 45,737 | 1,602 (574) | $0.0624 / $0.0698 | 30.4s | 0 | 2.0 | 0 | 0 | 3/3 |
| `mx_edit_and_reverify_rle` | mixed_coding | yes | `tkr` | 5.0 | 10,588 | 44,015 | 1,113 (380) | $0.0530 / $0.0606 | 29.9s | 0 | 0.0 | 0 | 0 | 3/3 |

## Honest Takeaways (Before vs After P0-P2 Fixes)

### Verified Impact vs `tkr 1.39.1` Baseline (`AGY_GEMINI_HELIUM_HIGH_RTK_REPO_TEST.md`)
- **Turn tax completely eliminated:** Total turns dropped from `46.0` (`+5` vs `raw`) to **`41.0`** (`0` vs `raw`), while `rtk 1.4.0` took `43.0` (`+2`).
- **Zero `.raw` recalls (`7 -> 0`) and zero host truncations (`13 -> 0`):** Every targeted fix worked as designed (`_tkr_counts` cut `sh_web_release_api_audit` from 3 turns + 3 recalls to 2 turns + 0 recalls; per-suite `CargoTransformer` cut `sh_cargo_engine_test_clippy` recalls `3 -> 0`; scoped `SLIM_RULE_BLOCK` eliminated short-file turn splits on `mx_workspace_manifest_audit`, `mx_text_crate_edge_test`, and `mx_engine_ansi_empty_test`).
- **Net cost flipped from `+3.9%` to `-2.2%` Gem / `-1.8%` S5.6 (`9/3` wins vs `raw`, exact Wilcoxon `p = 0.0522`, 95% bootstrap CI `[$-0.0023, $-0.0001]`):** Faster than `raw` (`230.5s` vs `242.6s`, `-5.0%`) with `36/36` pass.
- **Head-to-head vs `rtk 1.4.0`:** `tkr` beat `rtk` overall by `-6.4%` Gem (`p = 0.0640`) / `-5.0%` S5.6 (`p = 0.0425`, `9/3` wins), beat `rtk` `6/0` on Mixed Coding (`-9.5%`, `p = 0.0312`), tied on Overlap-Only Shell-Heavy (`-2.2%` vs `-2.1%`), and eliminated all `6` truncations and `2` recalls `rtk` still experienced.

### Remaining Limitations & Honest Caveats
- Overall `tkr vs raw` exact Wilcoxon `p = 0.0522` sits right at the `0.05` boundary on `n=12` (the 95% bootstrap CI sits strictly below zero, `[$-0.0023, $-0.0001]`). Shell-Heavy (`n=6`) alone is directional (`-2.6%`, `p = 0.3125`).
- On `sh_cargo_engine_test_clippy` and `sh_gh_pr_history_audit`, `rtk 1.4.0` still edged `tkr` by `~$0.003` per task on median USD.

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

