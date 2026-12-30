# Real Workflow Comparison: `raw` vs `rtk 1.4.0` vs `tkr 1.22.0` (Antigravity / Claude Opus 5.5)

**Date:** 2026-12-24 13:31:44 IST  
**Environment:** Linux (x86_64) · `rtk 1.4.0` (`/home/dev/.local/bin/rtk`) · `tkr 1.22.0` (`/home/dev/.cargo/bin/tkr`)  
**Workflow:** 37 identical real-world commands across 12 tool groups  
**Execution log:** [`AGY_CLAUDE_OPUS_LOG.md`](./AGY_CLAUDE_OPUS_LOG.md) · **Methodology:** [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md)

> **Mode B (Interactive Host 3-Pass Benchmark):** Three sequential passes (`raw` → `rtk` → `tkr`) run by Claude Opus 5.5 in Antigravity on identical commands, measuring **combined `stdout + stderr` bytes**, estimated tokens (`ceil(bytes / 4)`), exit codes, latency, and case-insensitive expected-fact recall. These `~bytes / 4` numbers are **output token estimates**, not provider API billing tokens.

---

## At a Glance

| Mode | Combined Output (`stdout+stderr`) | Est. Tokens (`~B/4`) | Cut vs `raw` | Literal Fact Match | Exit-Code Mismatches | Total Time |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` (baseline) | 417,550 B | ~104,402 tok | 0.0% | 58/67 | 0 | 25.55s |
| `rtk 1.4.0` | 173,120 B | ~43,293 tok | **58.5%** | 51/67 | 2 | 9.37s |
| **`tkr 1.22.0`** | **51,089 B** | **~12,788 tok** | **87.8%** | **51/67** | 2 | **8.02s** |

### Key Takeaways
- **`tkr 1.22.0` cut 87.8% of combined output vs `raw`** (~104,402 → ~12,788 est. tokens) and produced **70.5% smaller output than `rtk 1.4.0`**.
- **Head-to-head across 37 commands:** `tkr` smaller on **26**, `rtk` smaller on **9**, tied on **2**.
- **Session dedup verified live (`dedup_cargo_test_2nd`):** with `TOKRIM_SESSION_ID` set, the second `cargo test --locked` dropped to **86 B** (`[tkr: identical to previous run (0s ago, exit 0, 13342B raw) - same results as above]`).
- **Honest test notes:** `cargo_test` and `dedup_cargo_test_2nd` showed exit `101` in `raw` only because `TOKRIM_BYPASS=1` conflicted with an offline test inside `cargo test` that expects `TOKRIM_BYPASS` unset; `rtk` and `tkr` both passed with exit `0`. Literal substring checks flagged `node_test` (`2 pass, 1 fail` vs `pass 2, fail 1`) and `find_rs` (grouped directory layout) even though the facts were present.

---

## Savings by Tool Group

| Tool Group | Cmds | Raw | `rtk 1.4.0` (Cut) | **`tkr 1.22.0` (Cut)** | Fact Recall (`raw` / `rtk` / **`tkr`**) |
| :--- | ---: | ---: | ---: | ---: | :---: |
| **`git`** | 6 | 245,796 B | 42,601 B (82.7%) | **20,779 B (91.5%)** | 5/10 · 4/10 · **4/10** |
| **`fs`** | 5 | 34,849 B | 7,592 B (78.2%) | **5,669 B (83.7%)** | 10/10 · 8/10 · **8/10** |
| **`cargo`** | 3 | 65,998 B | 61,039 B (7.5%) | **3,914 B (94.1%)** | 2/2 · 1/2 · **2/2** |
| **`dedup`** | 1 | 4,858 B | 53 B (98.9%) | **86 B (98.2%)** | 1/1 · 1/1 · **0/1** |
| **`pytest`** | 2 | 1,825 B | 253 B (86.1%) | **346 B (81.0%)** | 5/5 · 4/5 · **5/5** |
| **`pytool`** | 2 | 1,378 B | 684 B (50.4%) | **345 B (75.0%)** | 4/4 · 4/4 · **4/4** |
| **`go`** | 4 | 702 B | 334 B (52.4%) | **256 B (63.5%)** | 6/8 · 5/8 · **6/8** |
| **`jstest`** | 2 | 1,458 B | 1,167 B (20.0%) | **696 B (52.3%)** | 6/6 · 5/6 · **4/6** |
| **`cpp`** | 2 | 984 B | 710 B (27.8%) | **199 B (79.8%)** | 5/5 · 4/5 · **4/5** |
| **`docker`** | 3 | 2,304 B | 1,716 B (25.5%) | **1,242 B (46.1%)** | 4/5 · 4/5 · **4/5** |
| **`gh`** | 4 | 12,992 B | 12,564 B (3.3%) | **7,220 B (44.4%)** | 4/5 · 5/5 · **4/5** |
| **`web`** | 3 | 44,406 B | 44,407 B (-0.0%) | **10,337 B (76.7%)** | 6/6 · 6/6 · **6/6** |

---

## Full Command-by-Command Matrix (37 Identical Commands)

| Step | Command | Raw | `rtk` | **`tkr`** | Cut (`rtk` / **`tkr`**) | Facts (`raw`/`rtk`/`tkr`) | Winner |
| :--- | :--- | ---: | ---: | ---: | :---: | :---: | :---: |
| `git_status` | `git status` | 394 B | 102 B | **143 B** | 74.1% / **63.7%** | 0/0/0 of 1 | rtk |
| `git_log_20` | `git log -n 20` | 4,520 B | 1,793 B | **1,836 B** | 60.3% / **59.4%** | 0/0/0 of 2 | rtk |
| `git_diff_range` | `git diff HEAD~3..HEAD` | 232,643 B | 32,961 B | **11,418 B** | 85.8% / **95.1%** | 2/1/1 of 2 | **tkr** |
| `git_show_head` | `git show HEAD` | 1,605 B | 1,307 B | **1,054 B** | 18.6% / **34.3%** | 0/0/0 of 2 | **tkr** |
| `git_branch_a` | `git branch -a` | 181 B | 102 B | **109 B** | 43.6% / **39.8%** | 2/2/2 of 2 | rtk |
| `git_diff_wt` | `git diff` | 6,453 B | 6,336 B | **6,219 B** | 1.8% / **3.6%** | 1/1/1 of 1 | **tkr** |
| `rg_symbol` | `rg -n TargetTool src/` | 15,697 B | 2,707 B | **2,101 B** | 82.8% / **86.6%** | 2/2/2 of 2 | **tkr** |
| `grep_symbol` | `grep -rn TargetTool src/` | 15,697 B | 2,707 B | **2,103 B** | 82.8% / **86.6%** | 2/2/2 of 2 | **tkr** |
| `find_rs` | `find src tests -name *.rs` | 1,212 B | 647 B | **761 B** | 46.6% / **37.2%** | 2/0/0 of 2 | rtk |
| `ls_la` | `ls -la src/transformer` | 1,091 B | 404 B | **248 B** | 63.0% / **77.3%** | 2/2/2 of 2 | **tkr** |
| `tree_l2` | `tree -L 2 src` | 1,152 B | 1,127 B | **456 B** | 2.2% / **60.4%** | 2/2/2 of 2 | **tkr** |
| `cargo_test` | `cargo test --locked` | 4,914 B | 53 B | **270 B** | 98.9% / **94.5%** | 2/1/2 of 2 | rtk |
| `cargo_clippy` | `cargo clippy --all-targets --locked -- -D warnings` | 128 B | 30 B | **11 B** | 76.6% / **91.4%** | — | **tkr** |
| `cargo_fmt_check` | `cargo fmt --all -- --check` | 60,956 B | 60,956 B | **3,633 B** | 0.0% / **94.0%** | — | **tkr** |
| `dedup_cargo_test_2nd` | `cargo test --locked` | 4,858 B | 53 B | **86 B** | 98.9% / **98.2%** | 1/1/0 of 1 | rtk |
| `pytest_pass` | `pytest -v test_pass.py` | 604 B | 26 B | **18 B** | 95.7% / **97.0%** | 1/1/1 of 1 | **tkr** |
| `pytest_fail` | `pytest -v test_fail.py` | 1,221 B | 227 B | **328 B** | 81.4% / **73.1%** | 4/3/4 of 4 | rtk |
| `ruff_check` | `ruff check --no-cache app.py` | 1,181 B | 487 B | **316 B** | 58.8% / **73.2%** | 3/3/3 of 3 | **tkr** |
| `ruff_format_check` | `ruff format --check --no-cache app.py` | 197 B | 197 B | **29 B** | 0.0% / **85.3%** | 1/1/1 of 1 | **tkr** |
| `go_test_pass` | `go test -count=1 -v ./passpkg/...` | 392 B | 32 B | **23 B** | 91.8% / **94.1%** | 1/0/1 of 1 | **tkr** |
| `go_test_fail` | `go test -count=1 -v ./failpkg/...` | 178 B | 170 B | **101 B** | 4.5% / **43.3%** | 3/3/3 of 3 | **tkr** |
| `go_vet` | `go vet ./vetpkg/...` | 70 B | 70 B | **70 B** | 0.0% / **0.0%** | 2/2/2 of 2 | tie |
| `go_build_err` | `go build ./buildpkg/` | 62 B | 62 B | **62 B** | 0.0% / **0.0%** | 0/0/0 of 2 | tie |
| `node_test` | `node --test` | 869 B | 871 B | **449 B** | -0.2% / **48.3%** | 3/3/1 of 3 | **tkr** |
| `bun_test` | `bun test` | 589 B | 296 B | **247 B** | 49.7% / **58.1%** | 3/2/3 of 3 | **tkr** |
| `ninja_build` | `ninja -C build` | 566 B | 566 B | **113 B** | 0.0% / **80.0%** | 2/2/2 of 2 | **tkr** |
| `ctest_fail` | `ctest --test-dir build --output-on-failure` | 418 B | 144 B | **86 B** | 65.6% / **79.4%** | 3/2/2 of 3 | **tkr** |
| `docker_info` | `docker info` | 1,553 B | 1,553 B | **1,063 B** | 0.0% / **31.6%** | 2/2/2 of 2 | **tkr** |
| `docker_images` | `docker images` | 680 B | 143 B | **166 B** | 79.0% / **75.6%** | 2/2/2 of 2 | rtk |
| `docker_ps_a` | `docker ps -a` | 71 B | 20 B | **13 B** | 71.8% / **81.7%** | 0/0/0 of 1 | **tkr** |
| `gh_pr_list` | `gh pr list -R cli/cli --limit 10` | 1,228 B | 740 B | **1,208 B** | 39.7% / **1.6%** | 0/1/0 of 1 | rtk |
| `gh_api_repo` | `gh api repos/BurntSushi/ripgrep` | 5,485 B | 5,485 B | **1,407 B** | 0.0% / **74.3%** | 2/2/2 of 2 | **tkr** |
| `gh_issue_view` | `gh issue view 2351 -R asyncapi/generator` | 3,303 B | 3,363 B | **3,185 B** | -1.8% / **3.6%** | 1/1/1 of 1 | **tkr** |
| `gh_release_view` | `gh release view 14.1.0 -R BurntSushi/ripgrep` | 2,976 B | 2,976 B | **1,420 B** | 0.0% / **52.3%** | 1/1/1 of 1 | **tkr** |
| `curl_docs_html` | `curl -sL https://docs.rs/serde/latest/serde/` | 18,972 B | 18,973 B | **5,465 B** | -0.0% / **71.2%** | 2/2/2 of 2 | **tkr** |
| `curl_json_api` | `curl -s https://api.github.com/repos/rust-lang/rust` | 6,839 B | 6,839 B | **1,502 B** | 0.0% / **78.0%** | 2/2/2 of 2 | **tkr** |
| `wget_html` | `wget -qO- https://www.rust-lang.org/` | 18,595 B | 18,595 B | **3,370 B** | 0.0% / **81.9%** | 2/2/2 of 2 | **tkr** |

---

## Honest Trade-Offs

### Where `rtk` Is Smaller
- `git_status` (`git status`): `rtk` 102 B vs `tkr` 143 B
- `git_log_20` (`git log -n 20`): `rtk` 1,793 B vs `tkr` 1,836 B
- `git_branch_a` (`git branch -a`): `rtk` 102 B vs `tkr` 109 B
- `find_rs` (`find src tests -name *.rs`): `rtk` 647 B vs `tkr` 761 B
- `cargo_test` (`cargo test --locked`): `rtk` 53 B vs `tkr` 270 B
- `dedup_cargo_test_2nd` (`cargo test --locked`): `rtk` 53 B vs `tkr` 86 B
- `pytest_fail` (`pytest -v test_fail.py`): `rtk` 227 B vs `tkr` 328 B
- `docker_images` (`docker images`): `rtk` 143 B vs `tkr` 166 B
- `gh_pr_list` (`gh pr list -R cli/cli --limit 10`): `rtk` 740 B vs `tkr` 1,208 B

## Excluded Tools
- `mypy` (not installed locally)
- Cloud CLIs (`aws`, `gcloud`, `az`) and JS ecosystem extras (`tsc`, `eslint`, `biome`, `prettier`, `oxlint`, `playwright`, `vitest`) — not installed/configured in this run.
