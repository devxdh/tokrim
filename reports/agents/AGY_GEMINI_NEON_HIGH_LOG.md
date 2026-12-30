# Antigravity (`agy 1.6.4`) + Gemini Neon (High) — Chronological Benchmark Log (`tkr 1.32.1`)

- **Date:** 2026-12-26 15:24 IST (09:54 UTC)
- **Model:** `gemini-4-neon-high` (High effort)
- **Binary:** Installed `/home/dev/.cargo/bin/tkr` (`tkr 1.32.1`), repo `main` @ `5d2a11a` (`HEAD~1 = 979ef28`, `212` offline tests)
- **Plugin:** `tokrim (enabled, 1.32.1)` (`1 rule, 1 hook`)
- **Runner:** `agy_bench.py --runs 3 --model gemini-4-neon-high`
- **Total Duration:** 12m 53s (`36/36` trials succeeded, `0` errors, `0` timeouts)

## Step 0 — Free Transcript Replay (`tkr discover --replay --json`)

- `files_scanned`: `664` (last 7 days)
- `total_commands`: `4,542` (`already_wrapped: 2,346`, `missed_total: 618`), `builtin_file_tools`: `8,239`
- `replayed_results`: `13,530`, `touched_results`: `679`
- `delivered_raw_chars`: `26,041,731` → `delivered_after_chars`: `24,873,074` (`4%` saved; `weighted_saved_pct: 4%`)
- `grew_count`: `0`, `harness_truncated_in_log`: `1,530`, `large_read_results`: `133`

## Step 1 — Wiring Check (`k=1`, `mixed_codebase_debug`)

- `raw` (`2e43a442`): `ok=True pass=True turns=3 in=22,620 cr=31,827 out=890 gem=$0.0471 hooks=0 stats=0 trunc=0 facts=3/3 t=35.24s`
- `tkr` (`89f3cf11`): `ok=True pass=True turns=3 in=22,792 cr=31,985 out=943 gem=$0.0479 hooks=1 stats=1 trunc=0 facts=3/3 t=24.31s`
- Verified: `TOKRIM_STATS_FILE` captured `stats=1`; `is_tiny_antigravity_noop` skipped narrow single-test `cargo test` (`hooks=1` instead of `2`).

## Step 2 — Full `k=3` Paired Runs (36 Trials)

| Task | Run | Arm | Turns | Input | Cache Read | Output | Gem USD | Hooks | Stats | Truncs | Facts | Time |
| :--- | :---: | :---: | :---: | ---: | ---: | ---: | ---: | :---: | :---: | :---: | :---: | ---: |
| `git_cargo_triage` | 1 | `raw` | 3 | 25,049 | 37,966 | 971 | `$0.0529` | 0 | 10* | 0 | 4/4 | 33.97s |
| `git_cargo_triage` | 1 | `tkr` | 2 | 20,761 | 16,808 | 1,021 | `$0.0414` | 4 | 14 | 0 | 4/4 | 22.47s |
| `git_cargo_triage` | 2 | `raw` | 2 | 23,900 | 16,727 | 847 | `$0.0436` | 0 | 10* | 1 | 4/4 | 17.37s |
| `git_cargo_triage` | 2 | `tkr` | 2 | 20,623 | 16,802 | 742 | `$0.0384` | 4 | 14 | 0 | 4/4 | 19.30s |
| `git_cargo_triage` | 3 | `raw` | 3 | 26,419 | 38,692 | 997 | `$0.0551` | 0 | 10* | 1 | 4/4 | 29.71s |
| `git_cargo_triage` | 3 | `tkr` | 2 | 20,594 | 16,810 | 711 | `$0.0381` | 4 | 14 | 0 | 4/4 | 21.19s |
| `gh_web_audit` | 1 | `raw` | 3 | 28,052 | 39,189 | 601 | `$0.0533` | 0 | 0 | 1 | 4/4 | 20.37s |
| `gh_web_audit` | 1 | `tkr` | 2 | 19,189 | 16,809 | 435 | `$0.0336` | 2 | 2 | 0 | 4/4 | 15.42s |
| `gh_web_audit` | 2 | `raw` | 3 | 28,085 | 39,264 | 606 | `$0.0534` | 0 | 0 | 1 | 4/4 | 21.67s |
| `gh_web_audit` | 2 | `tkr` | 2 | 19,125 | 16,801 | 420 | `$0.0334` | 2 | 2 | 0 | 4/4 | 17.03s |
| `gh_web_audit` | 3 | `raw` | 3 | 28,204 | 39,309 | 757 | `$0.0551` | 0 | 0 | 1 | 4/4 | 20.94s |
| `gh_web_audit` | 3 | `tkr` | 2 | 19,218 | 16,806 | 508 | `$0.0344` | 2 | 2 | 0 | 4/4 | 20.68s |
| `repo_search_and_clippy` | 1 | `raw` | 2 | 20,203 | 16,741 | 872 | `$0.0392` | 0 | 0 | 0 | 3/3 | 22.69s |
| `repo_search_and_clippy` | 1 | `tkr` | 2 | 19,800 | 16,820 | 672 | `$0.0367` | 3 | 3 | 0 | 3/3 | 18.40s |
| `repo_search_and_clippy` | 2 | `raw` | 2 | 19,939 | 16,740 | 891 | `$0.0391` | 0 | 0 | 0 | 3/3 | 21.44s |
| `repo_search_and_clippy` | 2 | `tkr` | 2 | 19,905 | 16,826 | 665 | `$0.0368` | 3 | 3 | 0 | 3/3 | 15.19s |
| `repo_search_and_clippy` | 3 | `raw` | 2 | 20,114 | 16,743 | 691 | `$0.0373` | 0 | 0 | 0 | 3/3 | 17.62s |
| `repo_search_and_clippy` | 3 | `tkr` | 2 | 19,892 | 16,827 | 749 | `$0.0376` | 3 | 3 | 0 | 3/3 | 18.58s |
| `mixed_codebase_debug` | 1 | `raw` | 3 | 22,593 | 31,721 | 716 | `$0.0453` | 0 | 0 | 0 | 3/3 | 24.57s |
| `mixed_codebase_debug` | 1 | `tkr` | 3 | 22,773 | 31,996 | 875 | `$0.0472` | 1 | 1 | 0 | 3/3 | 21.04s |
| `mixed_codebase_debug` | 2 | `raw` | 3 | 22,706 | 31,843 | 1,010 | `$0.0484` | 0 | 0 | 0 | 3/3 | 22.23s |
| `mixed_codebase_debug` | 2 | `tkr` | 3 | 22,815 | 32,018 | 882 | `$0.0473` | 1 | 1 | 0 | 3/3 | 21.96s |
| `mixed_codebase_debug` | 3 | `raw` | 3 | 22,679 | 31,849 | 884 | `$0.0471` | 0 | 0 | 0 | 3/3 | 19.82s |
| `mixed_codebase_debug` | 3 | `tkr` | 3 | 22,776 | 31,992 | 779 | `$0.0463` | 1 | 1 | 0 | 3/3 | 20.10s |
| `mixed_registry_audit` | 1 | `raw` | 2 | 27,561 | 16,762 | 1,372 | `$0.0534` | 0 | 0 | 0 | 6/6 | 26.06s |
| `mixed_registry_audit` | 1 | `tkr` | 2 | 27,713 | 16,850 | 1,036 | `$0.0503` | 0 | 0 | 0 | 6/6 | 17.96s |
| `mixed_registry_audit` | 2 | `raw` | 2 | 27,578 | 16,768 | 993 | `$0.0496` | 0 | 0 | 0 | 6/6 | 17.56s |
| `mixed_registry_audit` | 2 | `tkr` | 2 | 22,273 | 16,850 | 1,351 | `$0.0466` | 0 | 0 | 0 | 6/6 | 22.59s |
| `mixed_registry_audit` | 3 | `raw` | 2 | 27,580 | 16,761 | 1,082 | `$0.0505` | 0 | 0 | 0 | 6/6 | 19.23s |
| `mixed_registry_audit` | 3 | `tkr` | 2 | 27,708 | 16,849 | 981 | `$0.0497` | 0 | 0 | 0 | 6/6 | 18.50s |
| `mixed_script_and_repeat_test` | 1 | `raw` | 3 | 22,511 | 34,604 | 1,088 | `$0.0498` | 0 | 0 | 0 | 5/5 | 26.71s |
| `mixed_script_and_repeat_test` | 1 | `tkr` | 3 | 22,369 | 34,650 | 745 | `$0.0462` | 0 | 0 | 0 | 5/5 | 19.86s |
| `mixed_script_and_repeat_test` | 2 | `raw` | 3 | 22,603 | 34,801 | 1,184 | `$0.0510` | 0 | 0 | 0 | 5/5 | 25.41s |
| `mixed_script_and_repeat_test` | 2 | `tkr` | 3 | 22,568 | 30,339 | 1,049 | `$0.0482` | 0 | 0 | 0 | 5/5 | 22.06s |
| `mixed_script_and_repeat_test` | 3 | `raw` | 3 | 22,284 | 34,477 | 749 | `$0.0461` | 0 | 0 | 0 | 5/5 | 21.87s |
| `mixed_script_and_repeat_test` | 3 | `tkr` | 3 | 22,509 | 34,783 | 925 | `$0.0483` | 0 | 0 | 0 | 5/5 | 21.15s |

\*Note: `stats=10` on `git_cargo_triage` `raw` comes from `cargo test --locked --test offline` itself executing internal `tkr` CLI integration tests that inherit `TOKRIM_STATS_FILE`; `hooks=0` confirms the `raw` arm never fired `tkr` hooks on agent commands.

## Post-Run Verification

- `agy plugin list`: `tokrim (enabled, 1.32.1)` restored.
- `~/.gemini/GEMINI.md`: restored (`2,892` bytes).
- Temporary detached worktree removed cleanly.
