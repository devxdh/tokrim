# Antigravity (`agy 1.6.4`) + Gemini Neon (Low) — Chronological Benchmark Log

- **Date:** 2026-12-26 (UTC)
- **Model:** `gemini-4-neon-low`
- **Binary:** Local `target/release/tkr` (`tkr 1.31.2+dev`, commit `8935fc2` on `feat/deep-compaction-optimizations`, `HEAD~1 = 481e69f`)
- **Runner:** `agy_bench.py --runs 3 --model gemini-4-neon-low --use-local-release`
- **Total Duration:** 12m 05s (36/36 trials succeeded, 0 errors, 0 timeouts)

## Step 1 — Wiring Check (`k=1`, `mixed_codebase_debug`)

- `raw`: `ok=True pass=True turns=3 in=22,542 cr=29,655 out=594 gem=$0.0434 hooks=0 stats=0 trunc=0 facts=3/3 t=33.09s`
- `tkr`: `ok=True pass=True turns=3 in=22,578 cr=29,795 out=592 gem=$0.0435 hooks=1 stats=1 trunc=0 facts=3/3 t=25.33s`
- Verified: `TOKRIM_STATS_FILE` captured `stats=1` from local `target/release/tkr`; `is_tiny_antigravity_noop` skipped narrow single-test `cargo test` (`hooks=1` instead of `2`).

## Step 2 — Full `k=3` Paired Runs (36 Trials)

| Task | Run | Arm | Turns | Input | Cache Read | Output | Gem USD | Hooks | Stats | Truncs | Facts | Time |
| :--- | :---: | :---: | :---: | ---: | ---: | ---: | ---: | :---: | :---: | :---: | :---: | ---: |
| `git_cargo_triage` | 1 | `raw` | 3 | 25,589 | 38,857 | 587 | `$0.0500` | 0 | 10* | 1 | 4/4 | 32.09s |
| `git_cargo_triage` | 1 | `tkr` | 2 | 20,023 | 14,540 | 436 | `$0.0339` | 2 | 13 | 0 | 4/4 | 16.18s |
| `git_cargo_triage` | 2 | `raw` | 2 | 24,885 | 16,717 | 467 | `$0.0410` | 0 | 10* | 2 | 4/4 | 19.61s |
| `git_cargo_triage` | 2 | `tkr` | 2 | 6,598 | 31,345 | 503 | `$0.0231` | 2 | 14 | 1 | 4/4 | 16.19s |
| `git_cargo_triage` | 3 | `raw` | 2 | 24,063 | 16,722 | 470 | `$0.0400` | 0 | 10* | 2 | 4/4 | 16.62s |
| `git_cargo_triage` | 3 | `tkr` | 2 | 20,042 | 14,535 | 468 | `$0.0343` | 2 | 12 | 0 | 4/4 | 18.30s |
| `gh_web_audit` | 1 | `raw` | 2 | 22,360 | 16,719 | 379 | `$0.0370` | 0 | 0 | 1 | 4/4 | 18.80s |
| `gh_web_audit` | 1 | `tkr` | 2 | 19,092 | 16,804 | 317 | `$0.0323` | 2 | 2 | 0 | 4/4 | 13.84s |
| `gh_web_audit` | 2 | `raw` | 3 | 25,224 | 39,068 | 509 | `$0.0488` | 0 | 0 | 1 | 4/4 | 30.09s |
| `gh_web_audit` | 2 | `tkr` | 2 | 19,084 | 16,808 | 321 | `$0.0323` | 2 | 2 | 0 | 4/4 | 24.21s |
| `gh_web_audit` | 3 | `raw` | 2 | 22,405 | 16,725 | 393 | `$0.0372` | 0 | 0 | 1 | 4/4 | 19.58s |
| `gh_web_audit` | 3 | `tkr` | 2 | 19,093 | 16,805 | 305 | `$0.0322` | 2 | 2 | 0 | 4/4 | 15.64s |
| `repo_search_and_clippy` | 1 | `raw` | 2 | 19,975 | 14,445 | 626 | `$0.0357` | 0 | 0 | 0 | 3/3 | 24.02s |
| `repo_search_and_clippy` | 1 | `tkr` | 2 | 20,020 | 14,538 | 424 | `$0.0338` | 2 | 2 | 0 | 3/3 | 14.82s |
| `repo_search_and_clippy` | 2 | `raw` | 2 | 19,922 | 14,457 | 586 | `$0.0353` | 0 | 0 | 0 | 3/3 | 20.50s |
| `repo_search_and_clippy` | 2 | `tkr` | 2 | 20,915 | 16,824 | 531 | `$0.0367` | 3 | 3 | 1 | 3/3 | 16.94s |
| `repo_search_and_clippy` | 3 | `raw` | 2 | 19,883 | 14,455 | 552 | `$0.0349` | 0 | 0 | 0 | 3/3 | 17.26s |
| `repo_search_and_clippy` | 3 | `tkr` | 2 | 20,126 | 14,540 | 641 | `$0.0361` | 2 | 2 | 0 | 3/3 | 14.90s |
| `mixed_codebase_debug` | 1 | `raw` | 3 | 22,406 | 29,636 | 640 | `$0.0437` | 0 | 0 | 0 | 3/3 | 22.58s |
| `mixed_codebase_debug` | 1 | `tkr` | 3 | 22,544 | 29,787 | 453 | `$0.0420` | 1 | 1 | 0 | 3/3 | 19.09s |
| `mixed_codebase_debug` | 2 | `raw` | 3 | 22,273 | 29,587 | 523 | `$0.0423` | 0 | 0 | 0 | 3/3 | 20.22s |
| `mixed_codebase_debug` | 2 | `tkr` | 3 | 22,426 | 29,826 | 459 | `$0.0419` | 1 | 1 | 0 | 3/3 | 17.77s |
| `mixed_codebase_debug` | 3 | `raw` | 3 | 22,320 | 29,630 | 505 | `$0.0422` | 0 | 0 | 0 | 3/3 | 18.98s |
| `mixed_codebase_debug` | 3 | `tkr` | 3 | 22,536 | 29,776 | 507 | `$0.0425` | 1 | 1 | 0 | 3/3 | 20.84s |
| `mixed_registry_audit` | 1 | `raw` | 2 | 21,910 | 16,764 | 757 | `$0.0402` | 0 | 0 | 0 | 6/6 | 16.33s |
| `mixed_registry_audit` | 1 | `tkr` | 2 | 22,044 | 16,853 | 979 | `$0.0426` | 0 | 0 | 0 | 6/6 | 20.55s |
| `mixed_registry_audit` | 2 | `raw` | 2 | 21,558 | 16,763 | 930 | `$0.0415` | 0 | 0 | 0 | 6/6 | 19.38s |
| `mixed_registry_audit` | 2 | `tkr` | 2 | 22,006 | 16,852 | 717 | `$0.0399` | 0 | 0 | 0 | 6/6 | 18.36s |
| `mixed_registry_audit` | 3 | `raw` | 2 | 21,901 | 16,769 | 775 | `$0.0404` | 0 | 0 | 0 | 6/6 | 20.43s |
| `mixed_registry_audit` | 3 | `tkr` | 2 | 27,720 | 16,850 | 692 | `$0.0468` | 0 | 0 | 0 | 6/6 | 19.80s |
| `mixed_script_and_repeat_test` | 1 | `raw` | 3 | 22,180 | 29,918 | 721 | `$0.0443` | 0 | 0 | 0 | 5/5 | 22.90s |
| `mixed_script_and_repeat_test` | 1 | `tkr` | 2 | 19,840 | 14,535 | 700 | `$0.0363` | 1 | 2 | 0 | 5/5 | 17.03s |
| `mixed_script_and_repeat_test` | 2 | `raw` | 3 | 22,028 | 29,772 | 585 | `$0.0427` | 0 | 0 | 0 | 5/5 | 22.44s |
| `mixed_script_and_repeat_test` | 2 | `tkr` | 3 | 22,126 | 29,952 | 590 | `$0.0429` | 0 | 0 | 0 | 5/5 | 20.29s |
| `mixed_script_and_repeat_test` | 3 | `raw` | 3 | 22,094 | 29,844 | 626 | `$0.0432` | 0 | 0 | 0 | 5/5 | 27.86s |
| `mixed_script_and_repeat_test` | 3 | `tkr` | 3 | 22,282 | 30,104 | 754 | `$0.0448` | 0 | 0 | 0 | 5/5 | 20.94s |

\*Note: `stats=10` on `git_cargo_triage` `raw` comes from `cargo test --locked --test offline` itself executing internal `tkr` CLI integration tests that inherit `TOKRIM_STATS_FILE`; `hooks=0` confirms the `raw` arm never fired `tkr` hooks on agent commands.

## Post-Run Verification

- `agy plugin list`: `tokrim (enabled, 1.31.2)` restored.
- `~/.gemini/GEMINI.md`: restored (`2,892` bytes).
- Temporary detached worktree removed cleanly.
