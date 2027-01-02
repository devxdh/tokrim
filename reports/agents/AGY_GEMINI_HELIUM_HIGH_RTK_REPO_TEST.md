# Canonical Paired Benchmark: `raw` vs `rtk 1.4.0` vs `tkr 1.39.1` (Antigravity / gemini-helium-high)

**Date:** 2027-01-02 05:29 UTC  
**Target Repository:** `rtk-ai/rtk` @ `71ee8894` (independent production codebase)  
**Environment:** Linux (x86_64) | `agy 1.6.7` | `gemini-helium-high` (effort: `default`) | `rtk 1.4.0` | `tkr 1.39.1`  
**Pre-Registered Suite:** [`scripts/bench/tasks_rtk.json`](../../scripts/bench/tasks_rtk.json) (`n = 12` clean tasks, `k = 3`, Latin-square arm order)  
**Methodology:** [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md)  
**Execution Log:** [`AGY_GEMINI_HELIUM_HIGH_RTK_REPO_LOG.md`](./AGY_GEMINI_HELIUM_HIGH_RTK_REPO_LOG.md)  
**Raw Dataset:** [`scripts/bench/results/live/AGY_GEMINI_HELIUM_HIGH_RTK_REPO/trials.jsonl`](../../scripts/bench/results/live/AGY_GEMINI_HELIUM_HIGH_RTK_REPO/trials.jsonl)

---

## Isolation & Baseline Noise

- **`raw`:** median Turn-1 uncached input `11,724` tok
- **`rtk`:** median Turn-1 uncached input `11,980` tok
- **`tkr`:** median Turn-1 uncached input `11,965` tok
- **Baseline `raw` run-to-run spread (`k=3`):** Shell-Heavy `2.7%` | Mixed Coding `5.2%` | Overall `3.2%`

## Paired Live Session Results

### Summary (Sum of Per-Task Medians)

| Mode | Clean Tasks | Turns | Uncached In | Post-Tool Fresh In | Cache Read | Output (Think) | Est. USD (Gem / S5.6) | Wall Time | Truncs | Hook Fires | Recalls | Cmd Errors | Pass |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | ---: | :---: |
| `raw` | 12 | 41.0 | 249,262 | 108,465 | 344,178 | 15,089 (6,744) | $0.5711 / $0.6849 | 243.4s | 13 | 0.0 | 0 | 5 | 36/36 |
| `rtk 1.4.0` | 12 | 42.0 | 241,312 | 97,492 (-10.1%) | 356,274 | 15,335 (7,200) | $0.5716 (+0.1%) / $0.6720 (-1.9%) | 236.3s | 9 | 14.0 | 3 | 4 | 36/36 |
| **`tkr 1.39.1`** | 12 | 46.0 | 243,221 | 99,562 (-8.2%) | 403,370 | 16,301 (8,049) | $0.5934 (+3.9%) / $0.6900 (+0.7%) | 249.9s | 0 | 14.0 | 7 | 3 | 34/36 |

### Pairwise Non-Parametric Tests (Exact Wilcoxon Signed-Rank)

| Comparison | Scope | Gem USD Δ% | HL Shift (95% Boot CI) | Exact Wilcoxon `p` | S5.6 `p` | Post-Tool `p` | Cost W/L/T | Quality Sign `p` |
| :--- | :--- | ---: | :---: | ---: | ---: | ---: | :---: | ---: |
| `tkr vs raw` | Overall (`n=12`) | +3.9% | $+0.0020 ([$-0.0022, $+0.0061]) | 0.3394 | 0.8501 | 0.4238 | 5/7/0 | 1.0000 |
| `tkr vs raw` | Shell-Heavy (`n=6`) | +2.0% | $+0.0013 ([$-0.0041, $+0.0067]) | 0.6875 | 0.5625 | 0.2188 | 3/3/0 | 1.0000 |
| `tkr vs raw` | Shell-Heavy (Overlap-Only) (`n=5`) | +1.5% | $+0.0013 ([$-0.0067, $+0.0093]) | 1.0000 | 0.8125 | 0.4375 | 3/2/0 | 1.0000 |
| `tkr vs raw` | Mixed Coding (`n=6`) | +6.0% | $+0.0028 ([$-0.0051, $+0.0094]) | 0.5625 | 0.5625 | 0.8438 | 2/4/0 | 1.0000 |
| `rtk vs raw` | Overall (`n=12`) | +0.1% | $+0.0001 ([$-0.0028, $+0.0033]) | 0.9697 | 0.6772 | 0.0923 | 6/6/0 | 1.0000 |
| `rtk vs raw` | Shell-Heavy (`n=6`) | -1.5% | $-0.0018 ([$-0.0081, $+0.0077]) | 0.8438 | 0.5625 | 0.1562 | 4/2/0 | 1.0000 |
| `rtk vs raw` | Shell-Heavy (Overlap-Only) (`n=5`) | -0.8% | $-0.0012 ([$-0.0086, $+0.0115]) | 1.0000 | 0.8125 | 0.3125 | 3/2/0 | 1.0000 |
| `rtk vs raw` | Mixed Coding (`n=6`) | +1.7% | $+0.0006 ([$-0.0018, $+0.0037]) | 0.4375 | 0.6875 | 0.4375 | 2/4/0 | 1.0000 |
| `tkr vs rtk` | Overall (`n=12`) | +3.8% | $+0.0020 ([$-0.0012, $+0.0058]) | 0.3013 | 0.4697 | 0.6221 | 4/8/0 | 1.0000 |
| `tkr vs rtk` | Shell-Heavy (`n=6`) | +3.5% | $+0.0019 ([$-0.0012, $+0.0053]) | 0.4375 | 0.5625 | 0.6875 | 2/4/0 | 1.0000 |
| `tkr vs rtk` | Shell-Heavy (Overlap-Only) (`n=5`) | +2.4% | $+0.0008 ([$-0.0022, $+0.0062]) | 0.8125 | 1.0000 | 1.0000 | 2/3/0 | 1.0000 |
| `tkr vs rtk` | Mixed Coding (`n=6`) | +4.2% | $+0.0019 ([$-0.0088, $+0.0109]) | 0.5625 | 0.8438 | 0.8438 | 2/4/0 | 1.0000 |

### Breakdown by Workload Bucket (Sum of Task Medians)

| Bucket | Tasks | Mode | Post-Tool Fresh In (Δ%) | Est. USD Gem / S5.6 (Δ%) | Turns | Wall Time | Truncs | Recalls | Pass |
| :--- | ---: | :--- | ---: | :---: | ---: | ---: | ---: | ---: | :---: |
| Shell-Heavy | 6 | `raw` | 59,680 | $0.2946 / $0.3551 | 20.0 | 126.7s | 13 | 0 | 18/18 |
| Shell-Heavy | 6 | `rtk` | 48,800 (-18.2%) | $0.2903 (-1.5%) / $0.3389 (-4.6%) | 21.0 | 123.1s | 9 | 3 | 18/18 |
| Shell-Heavy | 6 | `tkr` | 53,059 (-11.1%) | $0.3004 (+2.0%) / $0.3491 (-1.7%) | 23.0 | 129.8s | 0 | 7 | 16/18 |
| Shell-Heavy (Overlap-Only) | 5 | `raw` | 45,119 | $0.2430 / $0.2863 | 17.0 | 109.4s | 12 | 0 | 15/15 |
| Shell-Heavy (Overlap-Only) | 5 | `rtk` | 40,513 (-10.2%) | $0.2410 (-0.8%) / $0.2802 (-2.1%) | 18.0 | 103.5s | 6 | 3 | 15/15 |
| Shell-Heavy (Overlap-Only) | 5 | `tkr` | 40,647 (-9.9%) | $0.2467 (+1.5%) / $0.2837 (-0.9%) | 20.0 | 112.9s | 0 | 4 | 13/15 |
| Mixed Coding | 6 | `raw` | 48,785 | $0.2765 / $0.3298 | 21.0 | 116.7s | 0 | 0 | 18/18 |
| Mixed Coding | 6 | `rtk` | 48,692 (-0.2%) | $0.2813 (+1.7%) / $0.3331 (+1.0%) | 21.0 | 113.2s | 0 | 0 | 18/18 |
| Mixed Coding | 6 | `tkr` | 46,503 (-4.7%) | $0.2930 (+6.0%) / $0.3409 (+3.4%) | 23.0 | 120.1s | 0 | 0 | 18/18 |

### Per-Task Results (Median of Rounds)

| Task | Bucket | Overlap | Mode | Turns | Post-Tool In | Cache Read | Output (Think) | Est. USD (Gem / S5.6) | Time | Truncs | Hooks | Recalls | Cmd Errs | Pass |
| :--- | :--- | :---: | :--- | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | ---: | :---: |
| `sh_cargo_engine_test_clippy` | shell_heavy | yes | `raw` | 3.0 | 6,774 | 22,096 | 1,032 (718) | $0.0430 / $0.0522 | 26.2s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_cargo_engine_test_clippy` | shell_heavy | yes | `rtk` | 3.0 | 5,205 | 20,120 | 740 (515) | $0.0353 / $0.0440 | 23.7s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_cargo_engine_test_clippy` | shell_heavy | yes | `tkr` | 3.0 | 5,788 | 20,573 | 1,291 (848) | $0.0415 / $0.0505 | 26.2s | 0 | 1.0 | 3 | 0 | 3/3 |
| `sh_git_history_diff_audit` | shell_heavy | yes | `raw` | 3.0 | 8,598 | 27,813 | 1,247 (547) | $0.0449 / $0.0539 | 16.0s | 2 | 0.0 | 0 | 0 | 3/3 |
| `sh_git_history_diff_audit` | shell_heavy | yes | `rtk` | 3.0 | 8,552 | 26,938 | 1,619 (836) | $0.0489 / $0.0580 | 16.5s | 2 | 2.0 | 0 | 0 | 3/3 |
| `sh_git_history_diff_audit` | shell_heavy | yes | `tkr` | 4.0 | 7,390 | 37,481 | 1,566 (881) | $0.0490 / $0.0555 | 17.6s | 0 | 1.0 | 1 | 0 | 3/3 |
| `sh_gh_pr_history_audit` | shell_heavy | yes | `raw` | 2.0 | 6,290 | 11,712 | 1,251 (685) | $0.0396 / $0.0506 | 17.4s | 2 | 0.0 | 0 | 0 | 3/3 |
| `sh_gh_pr_history_audit` | shell_heavy | yes | `rtk` | 2.0 | 3,228 | 11,961 | 831 (266) | $0.0310 / $0.0399 | 14.2s | 0 | 1.0 | 0 | 0 | 3/3 |
| `sh_gh_pr_history_audit` | shell_heavy | yes | `tkr` | 2.0 | 3,647 | 11,948 | 972 (448) | $0.0329 / $0.0421 | 16.4s | 0 | 3.0 | 0 | 0 | 3/3 |
| `sh_web_release_api_audit` | shell_heavy | no | `raw` | 3.0 | 14,561 | 11,775 | 1,501 (433) | $0.0516 / $0.0689 | 17.3s | 1 | 0.0 | 0 | 0 | 3/3 |
| `sh_web_release_api_audit` | shell_heavy | no | `rtk` | 3.0 | 8,287 | 27,402 | 1,535 (888) | $0.0493 / $0.0587 | 19.6s | 3 | 2.0 | 0 | 1 | 3/3 |
| `sh_web_release_api_audit` | shell_heavy | no | `tkr` | 3.0 | 12,412 | 31,468 | 1,110 (618) | $0.0537 / $0.0653 | 16.9s | 0 | 2.0 | 3 | 0 | 3/3 |
| `sh_repo_search_module_map` | shell_heavy | yes | `raw` | 3.0 | 7,022 | 25,557 | 1,048 (346) | $0.0422 / $0.0508 | 13.2s | 2 | 0.0 | 0 | 0 | 3/3 |
| `sh_repo_search_module_map` | shell_heavy | yes | `rtk` | 3.0 | 6,369 | 25,762 | 998 (422) | $0.0410 / $0.0491 | 13.4s | 2 | 0.0 | 0 | 0 | 3/3 |
| `sh_repo_search_module_map` | shell_heavy | yes | `tkr` | 3.0 | 5,582 | 24,180 | 1,081 (466) | $0.0407 / $0.0484 | 15.8s | 0 | 0.0 | 0 | 0 | 3/3 |
| `sh_seeded_test_failure_triage` | shell_heavy | yes | `raw` | 6.0 | 16,435 | 75,816 | 1,511 (639) | $0.0733 / $0.0788 | 36.6s | 6 | 0.0 | 0 | 5 | 3/3 |
| `sh_seeded_test_failure_triage` | shell_heavy | yes | `rtk` | 7.0 | 17,159 | 71,865 | 1,845 (957) | $0.0848 / $0.0893 | 35.7s | 2 | 3.0 | 3 | 3 | 3/3 |
| `sh_seeded_test_failure_triage` | shell_heavy | yes | `tkr` | 8.0 | 18,240 | 85,601 | 1,798 (920) | $0.0826 / $0.0872 | 36.9s | 0 | 3.0 | 0 | 3 | 1/3 |
| `mx_antigravity_hook_read` | mixed_coding | yes | `raw` | 3.0 | 12,442 | 30,360 | 1,340 (845) | $0.0531 / $0.0647 | 15.4s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_antigravity_hook_read` | mixed_coding | yes | `rtk` | 3.0 | 12,413 | 30,847 | 1,549 (935) | $0.0556 / $0.0659 | 14.7s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_antigravity_hook_read` | mixed_coding | yes | `tkr` | 3.0 | 6,052 | 22,678 | 1,540 (768) | $0.0457 / $0.0541 | 15.4s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_text_crate_edge_test` | mixed_coding | yes | `raw` | 4.0 | 8,640 | 32,104 | 712 (180) | $0.0426 / $0.0510 | 15.9s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_text_crate_edge_test` | mixed_coding | yes | `rtk` | 4.0 | 8,235 | 33,238 | 760 (240) | $0.0430 / $0.0509 | 17.6s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_text_crate_edge_test` | mixed_coding | yes | `tkr` | 5.0 | 10,764 | 45,841 | 1,181 (586) | $0.0545 / $0.0618 | 19.3s | 0 | 2.0 | 0 | 0 | 3/3 |
| `mx_config_awareness_audit` | mixed_coding | yes | `raw` | 3.0 | 5,803 | 21,742 | 1,167 (497) | $0.0404 / $0.0489 | 14.4s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_config_awareness_audit` | mixed_coding | yes | `rtk` | 3.0 | 7,088 | 22,412 | 1,516 (681) | $0.0453 / $0.0544 | 15.8s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_config_awareness_audit` | mixed_coding | yes | `tkr` | 3.0 | 5,067 | 22,158 | 940 (423) | $0.0375 / $0.0458 | 14.0s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_engine_ansi_empty_test` | mixed_coding | yes | `raw` | 4.0 | 7,904 | 30,492 | 784 (209) | $0.0419 / $0.0501 | 26.2s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_engine_ansi_empty_test` | mixed_coding | yes | `rtk` | 4.0 | 7,483 | 31,109 | 755 (184) | $0.0416 / $0.0496 | 22.3s | 0 | 1.0 | 0 | 0 | 3/3 |
| `mx_engine_ansi_empty_test` | mixed_coding | yes | `tkr` | 4.0 | 8,186 | 32,234 | 1,201 (521) | $0.0470 / $0.0551 | 23.2s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_workspace_manifest_audit` | mixed_coding | yes | `raw` | 2.0 | 3,445 | 11,735 | 2,398 (1,233) | $0.0466 / $0.0555 | 16.8s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_workspace_manifest_audit` | mixed_coding | yes | `rtk` | 2.0 | 3,375 | 11,984 | 2,036 (875) | $0.0433 / $0.0523 | 14.2s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_workspace_manifest_audit` | mixed_coding | yes | `tkr` | 3.0 | 5,747 | 24,971 | 2,370 (1,096) | $0.0537 / $0.0616 | 19.1s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_edit_and_reverify_rle` | mixed_coding | yes | `raw` | 5.0 | 10,551 | 42,976 | 1,098 (412) | $0.0519 / $0.0594 | 28.1s | 0 | 0.0 | 0 | 0 | 3/3 |
| `mx_edit_and_reverify_rle` | mixed_coding | yes | `rtk` | 5.0 | 10,098 | 42,636 | 1,151 (401) | $0.0525 / $0.0600 | 28.7s | 0 | 2.0 | 0 | 0 | 3/3 |
| `mx_edit_and_reverify_rle` | mixed_coding | yes | `tkr` | 5.0 | 10,687 | 44,237 | 1,251 (474) | $0.0547 / $0.0624 | 29.0s | 0 | 0.0 | 0 | 0 | 3/3 |

## Honest Takeaways

### Where `tkr 1.39.1` Helped
- **Eliminated 100% of Antigravity host truncations (`13 -> 0`):** Across all 36 `tkr` runs, zero `run_command` outputs hit Antigravity's ~10 KB cutoff (compared to `13` truncations on `raw` and `9` on `rtk 1.4.0`).
- **Strong Shell-Heavy wins when turns stayed equal:** On `sh_gh_pr_history_audit` (`-16.9%` Gem / `-16.8%` S5.6, truncations `2 -> 0`), `sh_cargo_engine_test_clippy` (`-3.5%` Gem / `-3.3%` S5.6), and `sh_repo_search_module_map` (`-3.6%` Gem / `-4.7%` S5.6, truncations `2 -> 0`), `tkr` beat `raw` cleanly.
- **Large-file Mixed Coding wins:** On `mx_antigravity_hook_read` (`-13.9%` Gem / `-16.4%` S5.6) and `mx_config_awareness_audit` (`-7.2%` Gem / `-6.3%` S5.6 on 1,249-line `src/core/config.rs`), `tkr`'s bounded-read guidance cut post-tool fresh input sharply (`12,442 -> 6,052` and `5,803 -> 5,067`).

### Where `rtk 1.4.0` Helped or Beat `tkr 1.39.1`
- **No extra-turn penalty overall (`41 -> 42` turns vs `tkr`'s `41 -> 46`):** `rtk 1.4.0` stayed nearly cost-neutral overall (`+0.1%` Gem / `-1.9%` S5.6, `p = 0.9697` Gem / `p = 0.6772` S5.6, matching JetBrains Part 2's high-effort `+0.1%` finding) and ran slightly faster (`236.3s` vs `raw` `243.4s`).
- **Tighter `cargo test` and `gh pr view` summaries:** `rtk 1.4.0` beat both `raw` and `tkr` on `sh_cargo_engine_test_clippy` (`$0.0353` vs `tkr` `$0.0415` vs `raw` `$0.0430`) and `sh_gh_pr_history_audit` (`$0.0310` vs `tkr` `$0.0329` vs `raw` `$0.0396`), with `0` recalls on both.

### Where `raw` Tied or Won (and Noise Calibration)
- **Overall bill stayed statistically indistinguishable across all 3 arms:** `raw` baseline spread across `k=3` rounds was `2.7%` (Shell-Heavy), `5.2%` (Mixed Coding), and `3.2%` (Overall). Neither `rtk` (`+0.1%` Gem, `p = 0.9697`) nor `tkr` (`+3.9%` Gem, `p = 0.3394`) reached statistical significance on total USD.
- **Turn tax dominated small token cuts:** `tkr` cut post-tool fresh input by `-8.2%` overall (`108,465 -> 99,562`), yet `+5` extra turns (`41 -> 46`) added `+59,192` cache-read tokens and `+1,212` output/thinking tokens, flipping the net Gem USD bill to `+3.9%` (`+0.7%` on S5.6 where cache reads cost `$0.10/M` instead of `$0.3125/M`).

### Shortcomings & Actionable Fixes for `tkr` (Verified in Transcripts)
1. **Fix `SLIM_RULE_BLOCK` bounded-read threshold (`src/init/rules.rs`) - highest impact:** `tkr`'s default Antigravity rule says `Locate symbols with rg -n first; read <= 150 lines`. Literal rule-following models (`gemini-helium-high`) obeyed this even on small 139-187 line files:
   - `mx_workspace_manifest_audit` (`hooks=0`): split 187-line `Cargo.toml` into `read_file(1..150)` + `read_file(151..187)` (`+1` turn, `$0.0466 -> $0.0537`, `+15.2%`).
   - `mx_text_crate_edge_test`: spent Turn 1 running `wc -l` + `rg -n` before reading 139-line `text/src/lib.rs` (`+1` turn, `$0.0426 -> $0.0545`, `+27.9%`).
   - `sh_seeded_test_failure_triage`: spent 3 separate turns (`rg -n`, `read 1..100`, `read 101..139`) on 139-line `text/src/lib.rs` (`6 -> 8` turns).
   - **Actionable fix:** Change `SLIM_RULE_BLOCK` to apply bounded reads **only on large files (>300 lines)** and never force an extra `rg` or chunked read on short files.
2. **Preserve exact array lengths in `JsonTransformer` (`src/transformer/json.rs`):** On `sh_web_release_api_audit`, `tkr` triggered `3/3` `.raw` recalls because the model opened the `.raw` JSON to verify `len(d["assets"]) == 10`. Always emit explicit `(<N> items total)` counts when capping JSON arrays so agents do not recall `.raw` just to count items.
3. **Preserve per-suite counts in `CargoTransformer` (`src/transformer/cargo.rs`):** On `sh_cargo_engine_test_clippy`, `tkr` triggered `3` `.raw` recalls (`299` lib + `1` integration collapsed into `300 passed (3 suites)`). Showing `ok: 300 passed, 0 failed (lib: 299, integration: 1)` avoids speculative `.raw` checks.
4. **Grader note on `sh_seeded_test_failure_triage` (`34/36` vs functional `36/36`):** In `r2` and `r3`, `tkr` fixed the seeded bug in `text/src/lib.rs` cleanly (`verify_ok=True`, all `307` tests passed, `scope_ok=True`), but reported `methods::truncate::tests::test_long_line_capped` (the first failing test printed when Cargo failed fast on `rtk-engine`) rather than `truncate_cuts_on_characters_not_bytes`. Functional bug-fix pass rate was `36/36` across all three arms.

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
- **TKR Auto-Hook Active:** Outputs auto-compact; grep/read `raw:` files instead of re-running.
- **Bounded Reads:** Locate symbols with `rg -n` first; read `<= 150` lines (or `tkr outline <file>` over ~300 lines) instead of full files.
```

