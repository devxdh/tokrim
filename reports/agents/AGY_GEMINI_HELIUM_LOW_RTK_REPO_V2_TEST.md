# Canonical Paired Benchmark: `raw` vs `rtk 1.4.0` vs `tkr 1.39.1` (Antigravity / gemini-helium-low)

**Date:** 2027-01-02 06:42 UTC  
**Target Repository:** `rtk-ai/rtk` @ `71ee8894` (independent production codebase)  
**Environment:** Linux (x86_64) | `agy 1.6.7` | `gemini-helium-low` (effort: `default`) | `rtk 1.4.0` | `tkr 1.39.1`  
**Pre-Registered Suite:** [`scripts/bench/tasks_rtk.json`](../../scripts/bench/tasks_rtk.json) (`n = 12` clean tasks, `k = 3`, Latin-square arm order)  
**Methodology:** [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md)  
**Execution Log:** [`AGY_GEMINI_HELIUM_LOW_RTK_REPO_V2_LOG.md`](./AGY_GEMINI_HELIUM_LOW_RTK_REPO_V2_LOG.md)  
**Raw Dataset:** [`scripts/bench/results/live/AGY_GEMINI_HELIUM_LOW_RTK_REPO_V2/trials.jsonl`](../../scripts/bench/results/live/AGY_GEMINI_HELIUM_LOW_RTK_REPO_V2/trials.jsonl)

---

## Isolation & Baseline Noise

- **`raw`:** median Turn-1 uncached input `11,654` tok
- **`rtk`:** median Turn-1 uncached input `11,907` tok
- **`tkr`:** median Turn-1 uncached input `11,894` tok
- **Baseline `raw` run-to-run spread (`k=3`):** Shell-Heavy `11.4%` | Mixed Coding `2.4%` | Overall `6.6%`

## Paired Live Session Results

### Summary (Sum of Per-Task Medians)

| Mode | Clean Tasks | Turns | Uncached In | Post-Tool Fresh In | Cache Read | Output (Think) | Est. USD (Gem / S5.6) | Wall Time | Truncs | Hook Fires | Recalls | Cmd Errors | Pass |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | ---: | :---: |
| `raw` | 12 | 39.0 | 223,260 | 83,311 | 319,061 | 8,905 (2,365) | $0.4678 / $0.5682 | 193.7s | 12 | 0.0 | 0 | 4 | 35/36 |
| `rtk 1.4.0` | 12 | 36.0 | 217,255 | 74,255 (-10.9%) | 262,240 | 8,109 (2,117) | $0.4350 (-7.0%) / $0.5421 (-4.6%) | 187.8s | 4 | 12.0 | 0 | 3 | 36/36 |
| **`tkr 1.39.1`** | 12 | 37.0 | 216,425 | 73,610 (-11.6%) | 276,807 | 8,702 (2,435) | $0.4435 (-5.2%) / $0.5466 (-3.8%) | 188.4s | 0 | 12.0 | 0 | 3 | 36/36 |

### Pairwise Non-Parametric Tests (Exact Wilcoxon Signed-Rank)

| Comparison | Scope | Gem USD Δ% | HL Shift (95% Boot CI) | Exact Wilcoxon `p` | S5.6 `p` | Post-Tool `p` | Cost W/L/T | Quality Sign `p` |
| :--- | :--- | ---: | :---: | ---: | ---: | ---: | :---: | ---: |
| `tkr vs raw` | Overall (`n=12`) | -5.2% | $-0.0011 ([$-0.0046, $+0.0007]) | 0.5186 | 0.3394 | 0.0073 | 7/5/0 | 1.0000 |
| `tkr vs raw` | Shell-Heavy (`n=6`) | -10.9% | $-0.0044 ([$-0.0091, $+0.0008]) | 0.1562 | 0.0938 | 0.0312 | 4/2/0 | 1.0000 |
| `tkr vs raw` | Shell-Heavy (Overlap-Only) (`n=5`) | -8.7% | $-0.0029 ([$-0.0097, $+0.0010]) | 0.3125 | 0.1875 | 0.0625 | 3/2/0 | 1.0000 |
| `tkr vs raw` | Mixed Coding (`n=6`) | +0.6% | $+0.0002 ([$-0.0003, $+0.0008]) | 0.4375 | 0.4375 | 0.3125 | 3/3/0 | 1.0000 |
| `rtk vs raw` | Overall (`n=12`) | -7.0% | $-0.0026 ([$-0.0058, $-0.0001]) | 0.0093 | 0.0093 | 0.0068 | 9/3/0 | 1.0000 |
| `rtk vs raw` | Shell-Heavy (`n=6`) | -10.7% | $-0.0040 ([$-0.0077, $+0.0002]) | 0.1562 | 0.1562 | 0.0938 | 4/2/0 | 1.0000 |
| `rtk vs raw` | Shell-Heavy (Overlap-Only) (`n=5`) | -8.4% | $-0.0033 ([$-0.0069, $+0.0003]) | 0.3125 | 0.3125 | 0.1875 | 3/2/0 | 1.0000 |
| `rtk vs raw` | Mixed Coding (`n=6`) | -3.3% | $-0.0007 ([$-0.0031, $-0.0001]) | 0.0625 | 0.0625 | 0.0312 | 5/1/0 | 1.0000 |
| `tkr vs rtk` | Overall (`n=12`) | +2.0% | $+0.0006 ([$+0.0001, $+0.0011]) | 0.0522 | 0.2334 | 0.3394 | 3/9/0 | 1.0000 |
| `tkr vs rtk` | Shell-Heavy (`n=6`) | -0.3% | $+0.0003 ([$-0.0014, $+0.0008]) | 0.5625 | 0.8438 | 0.6875 | 2/4/0 | 1.0000 |
| `tkr vs rtk` | Shell-Heavy (Overlap-Only) (`n=5`) | -0.3% | $+0.0004 ([$-0.0028, $+0.0009]) | 0.6250 | 0.8125 | 0.6250 | 1/4/0 | 1.0000 |
| `tkr vs rtk` | Mixed Coding (`n=6`) | +4.1% | $+0.0010 ([$+0.0002, $+0.0033]) | 0.0625 | 0.0625 | 0.0625 | 1/5/0 | 1.0000 |

### Breakdown by Workload Bucket (Sum of Task Medians)

| Bucket | Tasks | Mode | Post-Tool Fresh In (Δ%) | Est. USD Gem / S5.6 (Δ%) | Turns | Wall Time | Truncs | Recalls | Pass |
| :--- | ---: | :--- | ---: | :---: | ---: | ---: | ---: | ---: | :---: |
| Shell-Heavy | 6 | `raw` | 41,248 | $0.2356 / $0.2815 | 20.0 | 101.6s | 12 | 0 | 17/18 |
| Shell-Heavy | 6 | `rtk` | 34,666 (-16.0%) | $0.2105 (-10.7%) / $0.2621 (-6.9%) | 18.0 | 95.1s | 3 | 0 | 18/18 |
| Shell-Heavy | 6 | `tkr` | 32,590 (-21.0%) | $0.2099 (-10.9%) / $0.2585 (-8.2%) | 18.0 | 92.4s | 0 | 0 | 18/18 |
| Shell-Heavy (Overlap-Only) | 5 | `raw` | 36,167 | $0.1999 / $0.2383 | 17.0 | 87.5s | 12 | 0 | 14/15 |
| Shell-Heavy (Overlap-Only) | 5 | `rtk` | 31,828 (-12.0%) | $0.1831 (-8.4%) / $0.2257 (-5.3%) | 16.0 | 82.2s | 2 | 0 | 15/15 |
| Shell-Heavy (Overlap-Only) | 5 | `tkr` | 29,748 (-17.7%) | $0.1825 (-8.7%) / $0.2221 (-6.8%) | 16.0 | 80.5s | 0 | 0 | 15/15 |
| Mixed Coding | 6 | `raw` | 42,063 | $0.2322 / $0.2868 | 19.0 | 92.1s | 0 | 0 | 18/18 |
| Mixed Coding | 6 | `rtk` | 39,589 (-5.9%) | $0.2245 (-3.3%) / $0.2800 (-2.4%) | 18.0 | 92.7s | 1 | 0 | 18/18 |
| Mixed Coding | 6 | `tkr` | 41,020 (-2.5%) | $0.2336 (+0.6%) / $0.2881 (+0.5%) | 19.0 | 96.0s | 0 | 0 | 18/18 |

### Per-Task Results (Median of Rounds)

| Task | Bucket | Overlap | Mode | Turns | Post-Tool In | Cache Read | Output (Think) | Est. USD (Gem / S5.6) | Time | Truncs | Hooks | Recalls | Cmd Errs | Pass |
| :--- | :--- | :---: | :--- | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | ---: | :---: |
| `sh_cargo_engine_test_clippy` | shell_heavy | yes | `raw` | 2.0 | 3,574 | 11,652 | 491 (300) | $0.0276 / $0.0366 | 19.0s | 3 | 0.0 | 0 | 0 | 3/3 |
| `sh_cargo_engine_test_clippy` | shell_heavy | yes | `rtk` | 2.0 | 2,521 | 9,649 | 303 (172) | $0.0241 / $0.0328 | 17.4s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_cargo_engine_test_clippy` | shell_heavy | yes | `tkr` | 2.0 | 2,662 | 9,635 | 358 (203) | $0.0248 / $0.0337 | 18.0s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_git_history_diff_audit` | shell_heavy | yes | `raw` | 3.0 | 6,415 | 25,546 | 586 (266) | $0.0365 / $0.0446 | 12.2s | 3 | 0.0 | 0 | 0 | 3/3 |
| `sh_git_history_diff_audit` | shell_heavy | yes | `rtk` | 2.0 | 4,459 | 11,956 | 529 (286) | $0.0295 / $0.0393 | 10.7s | 2 | 1.0 | 0 | 0 | 3/3 |
| `sh_git_history_diff_audit` | shell_heavy | yes | `tkr` | 2.0 | 2,501 | 11,941 | 543 (179) | $0.0267 / $0.0347 | 10.3s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_gh_pr_history_audit` | shell_heavy | yes | `raw` | 2.0 | 3,169 | 11,641 | 625 (134) | $0.0284 / $0.0370 | 12.9s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_gh_pr_history_audit` | shell_heavy | yes | `rtk` | 2.0 | 3,059 | 11,892 | 611 (117) | $0.0285 / $0.0372 | 13.0s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_gh_pr_history_audit` | shell_heavy | yes | `tkr` | 2.0 | 3,048 | 11,881 | 698 (163) | $0.0293 / $0.0380 | 12.8s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_web_release_api_audit` | shell_heavy | no | `raw` | 3.0 | 5,081 | 24,038 | 725 (295) | $0.0357 / $0.0432 | 14.1s | 0 | 0.0 | 0 | 1 | 3/3 |
| `sh_web_release_api_audit` | shell_heavy | no | `rtk` | 2.0 | 2,838 | 9,649 | 587 (225) | $0.0274 / $0.0364 | 12.8s | 1 | 1.0 | 0 | 0 | 3/3 |
| `sh_web_release_api_audit` | shell_heavy | no | `tkr` | 2.0 | 2,842 | 9,632 | 593 (210) | $0.0273 / $0.0363 | 11.8s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_repo_search_module_map` | shell_heavy | yes | `raw` | 3.0 | 5,985 | 23,797 | 627 (152) | $0.0353 / $0.0443 | 13.3s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_repo_search_module_map` | shell_heavy | yes | `rtk` | 3.0 | 6,483 | 21,338 | 615 (148) | $0.0356 / $0.0448 | 12.6s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_repo_search_module_map` | shell_heavy | yes | `tkr` | 3.0 | 5,897 | 25,228 | 585 (136) | $0.0359 / $0.0439 | 12.9s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_seeded_test_failure_triage` | shell_heavy | yes | `raw` | 7.0 | 17,024 | 84,508 | 973 (306) | $0.0722 / $0.0757 | 30.1s | 6 | 0.0 | 0 | 3 | 2/3 |
| `sh_seeded_test_failure_triage` | shell_heavy | yes | `rtk` | 7.0 | 15,306 | 66,791 | 996 (309) | $0.0654 / $0.0715 | 28.5s | 0 | 3.0 | 0 | 3 | 3/3 |
| `sh_seeded_test_failure_triage` | shell_heavy | yes | `tkr` | 7.0 | 15,640 | 68,229 | 1,009 (363) | $0.0657 / $0.0718 | 26.5s | 0 | 3.0 | 0 | 3 | 3/3 |
| `mx_antigravity_hook_read` | mixed_coding | yes | `raw` | 2.0 | 8,914 | 11,644 | 632 (94) | $0.0357 / $0.0486 | 10.6s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_antigravity_hook_read` | mixed_coding | yes | `rtk` | 2.0 | 8,898 | 11,895 | 601 (76) | $0.0357 / $0.0488 | 10.8s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_antigravity_hook_read` | mixed_coding | yes | `tkr` | 2.0 | 8,932 | 11,879 | 674 (252) | $0.0365 / $0.0496 | 10.8s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_text_crate_edge_test` | mixed_coding | yes | `raw` | 4.0 | 8,549 | 31,868 | 653 (131) | $0.0417 / $0.0501 | 14.9s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_text_crate_edge_test` | mixed_coding | yes | `rtk` | 4.0 | 8,151 | 32,615 | 595 (81) | $0.0412 / $0.0493 | 16.4s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_text_crate_edge_test` | mixed_coding | yes | `tkr` | 4.0 | 8,217 | 32,581 | 642 (124) | $0.0417 / $0.0499 | 15.8s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_config_awareness_audit` | mixed_coding | yes | `raw` | 3.0 | 4,980 | 20,820 | 641 (110) | $0.0338 / $0.0418 | 12.4s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_config_awareness_audit` | mixed_coding | yes | `rtk` | 2.0 | 3,847 | 11,901 | 559 (188) | $0.0290 / $0.0383 | 10.5s | 1 | 1.0 | 0 | 0 | 3/3 |
| `mx_config_awareness_audit` | mixed_coding | yes | `tkr` | 3.0 | 5,101 | 21,290 | 639 (206) | $0.0343 / $0.0425 | 12.9s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_engine_ansi_empty_test` | mixed_coding | yes | `raw` | 4.0 | 7,782 | 30,045 | 642 (86) | $0.0401 / $0.0483 | 20.0s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_engine_ansi_empty_test` | mixed_coding | yes | `rtk` | 4.0 | 7,412 | 30,811 | 601 (86) | $0.0398 / $0.0477 | 20.1s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_engine_ansi_empty_test` | mixed_coding | yes | `tkr` | 4.0 | 7,410 | 30,763 | 602 (82) | $0.0398 / $0.0477 | 18.5s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_workspace_manifest_audit` | mixed_coding | yes | `raw` | 2.0 | 3,387 | 11,662 | 1,286 (188) | $0.0353 / $0.0441 | 12.4s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_workspace_manifest_audit` | mixed_coding | yes | `rtk` | 2.0 | 3,348 | 11,921 | 1,183 (147) | $0.0347 / $0.0437 | 12.6s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_workspace_manifest_audit` | mixed_coding | yes | `tkr` | 2.0 | 3,383 | 11,909 | 1,319 (182) | $0.0360 / $0.0449 | 14.7s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_edit_and_reverify_rle` | mixed_coding | yes | `raw` | 4.0 | 8,451 | 31,840 | 1,024 (303) | $0.0456 / $0.0538 | 21.8s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_edit_and_reverify_rle` | mixed_coding | yes | `rtk` | 4.0 | 7,933 | 31,822 | 929 (282) | $0.0441 / $0.0522 | 22.3s | 0 | 2.0 | 0 | 0 | 3/3 |
| `mx_edit_and_reverify_rle` | mixed_coding | yes | `tkr` | 4.0 | 7,977 | 31,839 | 1,040 (335) | $0.0454 / $0.0535 | 23.3s | 0 | 2.0 | 0 | 0 | 3/3 |

## Honest Takeaways (`gemini-helium-low` V2 — Tracks 1-6)

- **Shell-Heavy #1 across every metric (`n=6`, 18 runs/arm):**
  - Post-tool fresh input: `raw 41,248` -> `rtk 34,666 (-16.0%)` -> **`tkr 32,590 (-21.0%, p=0.0312)`**
  - Gem / S5.6 USD: `raw $0.2356/$0.2815` -> `rtk $0.2105 (-10.7%)/$0.2621 (-6.9%)` -> **`tkr $0.2099 (-10.9%)/$0.2585 (-8.2%)`**
  - Overlap-Only Shell-Heavy: **`tkr -8.7% Gem / -6.8% S5.6`** vs `rtk -8.4% / -5.3%` (`-17.7%` fresh input vs `-12.0%`).
  - Turns: `raw 20.0` -> `rtk 18.0` / **`tkr 18.0`**, Wall time: **`92.4s`** (vs `rtk 95.1s`, `raw 101.6s`), Truncations: **`0`** (vs `rtk 3`, `raw 12`), Recalls: **`0`**, Pass: **`18/18`** (vs `raw 17/18`).
- **Track 1 fix confirmed live:** `mx_engine_ansi_empty_test` fired `hooks=1` (`7,410` pt_in / `$0.0398`), matching/beating `rtk` (`7,412` / `$0.0398`) and beating `raw` (`7,782` / `$0.0401`). `sh_git_history_diff_audit` crushed both (`$0.0267` vs `rtk $0.0295` vs `raw $0.0365`).
- **Overall (`n=12`):** `tkr` achieved **statistically significant** overall fresh-input reduction (**`-11.6%, p=0.0073`**) with **`0/36` truncations**, **`0` recalls**, and **`36/36` pass** (vs `raw 35/36`). `rtk` edged `tkr` on Mixed Coding USD (`-3.3%` vs `+0.6%`), making `rtk`'s overall USD `-7.0%` vs `tkr`'s `-5.2%` (`p=0.0522` head-to-head).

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

