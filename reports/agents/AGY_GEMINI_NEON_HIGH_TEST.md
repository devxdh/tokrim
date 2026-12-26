# Real Workflow Comparison: `raw` vs `rtk 1.4.0` vs `tkr 1.30.2` (Antigravity `1.6.4` / Gemini Neon High)

**Date:** 2026-12-25 21:59:35 IST  
**Environment:** Linux (x86_64) · `agy 1.6.4` (`gemini-4-neon-high`, High effort) · `rtk 1.4.0` (`/home/dev/.local/bin/rtk`) · `tkr 1.30.2` (`/home/dev/.cargo/bin/tkr`)  
**Execution log:** [`AGY_GEMINI_NEON_HIGH_LOG.md`](./AGY_GEMINI_NEON_HIGH_LOG.md) · **Methodology:** [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md)

> **How this was run (clean isolation):**
> - **Part A (Live Antigravity Harness):** 4 realistic developer workflows (shell-heavy Git/Cargo, remote GitHub API + Docs HTML, mixed `read_file` + targeted Cargo test, and an iterative repeat-test loop) run live through `agy --model gemini-4-neon-high --no-server --output-format json` in a clean detached git worktree.
>   - `raw` = true out-of-the-box `agy 1.6.4` (`tokrim` plugin disabled, `~/.gemini/GEMINI.md` cleared during the run, no `tkr`/`rtk` hooks).
>   - `rtk 1.4.0` = clean `rtk rewrite` Antigravity `PreToolUse` hook with isolated `XDG_CONFIG_HOME` (and `~/.config/gh` symlinked so `gh` auth worked cleanly without `tkr --exclude-rtk` blocking `rtk`).
>   - `tkr 1.30.2` = standard `tkr init --agy --hook` plugin only (slim 1-line rule + `tkr hook antigravity`), no extra manual prompt rules.
> - **Part B (38-Command Real Tool Matrix):** 3 sequential passes (`raw` → `rtk 1.4.0` → `tkr 1.30.2`) measuring combined `stdout + stderr` bytes, 24 KB harness-delivered bytes, `>24 KB` truncations avoided, outputs grown, exit-code parity, latency, and case-insensitive fact recall.
> - **Cost note:** `agy --output-format json` reports exact `input_tokens` (uncached), `cache_read_tokens` (separate), `output_tokens` (including `thinking_tokens`), and per-step transcripts. Estimated USD uses two transparent cache-aware reference rate cards: **Gem ref** (`$1.25/M` uncached in, `$0.3125/M` cache read, `$10/M` out) and **Sonnet ref** (`$3.00/M` uncached in, `$0.30/M` cache read, `$15/M` out).

---

## Part A: Live Antigravity (`agy 1.6.4`) + Gemini Neon (High) Sessions

### All 4 Tasks Combined

| Mode | Model Turns | Uncached Input | Post-Tool Input | Cache Read | Output (Think) | Tool Bytes Delivered | Truncations | Est. USD (Gem / Sonnet) | Facts | Wall Time |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :---: | :---: | ---: |
| `raw` (default `agy`) | 12 | 94,818 | 28,030 | 135,147 | 3,552 (2,532) | 52,252 B | 3 | $0.1963 / $0.3783 | 13/13 | 119.0s |
| `rtk 1.4.0` | 12 | 90,877 (+4.2%) | 24,069 (+14.1%) | 131,115 | 4,126 (3,020) | 33,847 B | 1 | $0.1958 / $0.3739 | 12/13 | 102.0s |
| **`tkr 1.30.2`** | **12** | **89,688 (+5.4%)** | **22,568 (+19.5%)** | **133,645** | **4,355 (2,906)** | **29,862 B** | **0** | **$0.1974 / $0.3745** | **13/13** | **94.7s** |

### First 3 Tasks (`git_cargo_triage`, `gh_web_audit`, `mixed_codebase_debug` — excluding stochastic `update_steps` extra turn on task 4)

| Mode | Model Turns | Uncached Input | Post-Tool Input | Cache Read | Output | Tool Bytes Delivered | Truncations | Est. USD (Gem / Sonnet) | Facts | Wall Time |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :---: | :---: | ---: |
| `raw` (default `agy`) | 8 | 69,898 | 19,816 | 85,812 | 2,378 | 43,334 B | 3 | $0.1380 / $0.2711 | 10/10 | 93.9s |
| `rtk 1.4.0` | 8 | 66,135 (+5.4%) | 16,040 (+19.1%) | 82,018 | 2,512 | 25,731 B | 1 | $0.1334 / $0.2607 | 9/10 | 66.9s |
| **`tkr 1.30.2`** | **7** | **61,713 (+11.7%)** | **11,382 (+42.6%)** | **64,613** | **2,068** | **21,788 B** | **0** | **$0.1180 / $0.2355** | **10/10** | **57.5s** |

### Per-Task Live Harness Breakdown

| Task | Mode | Turns | Uncached Input | Post-Tool Input | Cache Read | Output (Think) | Tool Bytes | Truncations | Est. USD (Gem / Son) | Facts | Time |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :---: | :---: | ---: |
| `git_cargo_triage` | `raw` | 3 | 25,209 | 8,514 | 38,229 | 864 (614) | 21,064 B | 2 | $0.0521 / $0.1001 | 3/3 | 38.0s |
| `git_cargo_triage` | `rtk` | 2 | 21,496 | 4,798 | 16,699 | 899 (637) | 12,590 B | 1 | $0.0411 / $0.0830 | 2/3 | 18.4s |
| `git_cargo_triage` | **`tkr`** | 2 | 20,402 | 3,626 | 16,777 | 907 (644) | 9,071 B | 0 | $0.0398 / $0.0798 | 3/3 | 18.9s |
| `gh_web_audit` | `raw` | 2 | 22,411 | 5,721 | 16,691 | 480 (301) | 16,627 B | 1 | $0.0380 / $0.0794 | 4/4 | 19.9s |
| `gh_web_audit` | `rtk` | 3 | 22,117 | 5,420 | 34,421 | 814 (589) | 7,360 B | 0 | $0.0465 / $0.0889 | 4/4 | 26.9s |
| `gh_web_audit` | **`tkr`** | 2 | 19,046 | 2,273 | 16,774 | 369 (215) | 7,396 B | 0 | $0.0327 / $0.0677 | 4/4 | 16.2s |
| `mixed_codebase_debug` | `raw` | 3 | 22,278 | 5,581 | 30,892 | 1,034 (720) | 5,643 B | 0 | $0.0478 / $0.0916 | 3/3 | 36.0s |
| `mixed_codebase_debug` | `rtk` | 3 | 22,522 | 5,822 | 30,898 | 799 (479) | 5,781 B | 0 | $0.0458 / $0.0888 | 3/3 | 21.6s |
| `mixed_codebase_debug` | **`tkr`** | 3 | 22,265 | 5,483 | 31,062 | 792 (476) | 5,321 B | 0 | $0.0455 / $0.0880 | 3/3 | 22.3s |
| `repeat_test_loop` | `raw` | 4 | 24,920 | 8,214 | 49,335 | 1,174 (897) | 8,918 B | 0 | $0.0583 / $0.1072 | 3/3 | 25.1s |
| `repeat_test_loop` | `rtk` | 4 | 24,742 | 8,029 | 49,097 | 1,614 (1,315) | 8,116 B | 0 | $0.0624 / $0.1132 | 3/3 | 35.1s |
| `repeat_test_loop` | **`tkr`** | 5 | 27,975 | 11,186 | 69,032 | 2,287 (1,571) | 8,074 B | 0 | $0.0794 / $0.1389 | 3/3 | 37.2s |

### Honest Live Harness Findings
1. **Clear win on shell-heavy & web tasks (`git_cargo_triage` & `gh_web_audit`):**
   - On `git_cargo_triage`, `raw` hit 2 Antigravity output truncations on `git diff HEAD~2..HEAD` and took 3 model turns (`38.0s`). `tkr` finished in **2 turns (`18.9s`, 2× faster)** with **0 truncations**, **19.1% fewer uncached input tokens**, **56.1% fewer cache reads**, **23.6% lower est. cost (Gem ref) / 20.3% (Sonnet ref)**, and **3/3 facts** (`rtk` dropped a fact: **2/3**).
   - On `gh_web_audit`, `tkr` cut post-tool input tokens by **60.3%** (`5,721 → 2,273`), cut output tokens by **23.1%**, avoided the `curl` HTML truncation that hit `raw`, and lowered est. cost by **13.9% (Gem ref) / 14.7% (Sonnet ref)** vs `raw` and **29.7% / 23.8%** vs `rtk` (`16.2s` vs `19.9s` raw / `26.9s` rtk).
   - Across the first 3 tasks combined (`git_cargo_triage`, `gh_web_audit`, `mixed_codebase_debug`), `tkr` saved **14.4% est. cost (Gem ref) / 13.1% (Sonnet ref)** vs `raw` (**11.5% / 9.7%** vs `rtk`), cut post-tool input tokens by **42.6%**, eliminated all **3** harness truncations, ran **38.8% faster** (`57.5s` vs `93.9s`), and kept **10/10 facts**.
2. **Realistic result on mixed coding (`mixed_codebase_debug`):**
   - Because this task uses built-in `read_file` alongside a small targeted test, all three modes took 3 turns and scored **3/3 facts**. `tkr` still used the fewest uncached input tokens (`22,265` vs `22,278` raw / `22,522` rtk) and the lowest est. cost (`$0.0455` vs `$0.0478` raw / `$0.0458` rtk Gem ref), confirming the hook output floor adds no tax on small mixed sessions.
3. **Important real-world caveat observed on `repeat_test_loop` (why single-run variance matters!):**
   - On `repeat_test_loop`, Gemini Neon in `tkr` mode spontaneously invoked Antigravity's `update_steps` checklist tool **4 times** (including a standalone extra turn step 10 just to mark a checklist item done before printing the final reply), adding **+1 extra model turn** and **+1,113 extra output/thinking tokens** (`$0.0794` vs `$0.0583` raw Gem ref). Neither `raw` nor `rtk` called `update_steps` in their runs. This is a textbook illustration of why **an extra model turn dominates small terminal trims** — and why multi-run medians (`k=3`) matter in live agent evals.
4. **Static system-prompt overhead of `agy`:**
   - Every fresh `agy 1.6.4` session starts with ~**16,690 input tokens** of Antigravity system/tool definitions before the first tool runs (`+83 tokens` for the `tokrim` plugin rule). On a 2-turn task, that fixed base makes total session input cuts look smaller (~15–19%) even when post-tool input drops by **55–60%**; over a longer 20–50 turn session, those per-turn tool-output cuts compound across every cached/uncached turn.

---

## Part B: 38-Command Multi-Tool Output Matrix ($0 Cost, 11 Tool Groups)

| Mode | Combined Output (`stdout+stderr`) | Est. Tokens (`~B/4`) | Raw Cut | Delivered (24 KB Cap) | `>24 KB` Truncations | Outputs Grown | Fact Recall | Exit Mismatches | Total Time |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: |
| `raw` (baseline) | 322,469 B | ~80,631 tok | 0.0% | 232,349 B | 2 | 0 | 56/58 | 0 | 15.37s |
| `rtk 1.4.0` | 149,111 B | ~37,292 tok | **53.8%** | 128,673 B (44.6%) | 1 | **5** | 52/58 | **1** | 8.26s |
| **`tkr 1.30.2`** | **57,094 B** | **~14,286 tok** | **82.3%** | **57,094 B (75.4%)** | **0** | **0** | **56/58** | **0** | **7.79s** |

### Key Takeaways (Part B)
- **`tkr 1.30.2` cut 82.3% of raw output** (322,469 B → 57,094 B) and **75.4% under the realistic 24 KB harness delivery cap** — producing **61.7% smaller output than `rtk 1.4.0`**.
- **Zero outputs grown, zero exit-code mismatches, zero `>24 KB` truncations:** `tkr` eliminated both `>24 KB` truncations (`git_diff_3` 57 KB and `cargo_fmt_check` 81 KB), never grew any output (`0` vs `rtk`'s **5** grown outputs: `go_test_fail`, `go_test_all`, `node_test_pass`, `gh_issue_view`, `curl_docs_html`), and matched every exit code (`0` mismatches vs `rtk` returning exit `0` + 0 bytes on failing `cargo_fmt_check`).
- **Full fact preservation:** `tkr` preserved **56/58** facts (100% of `raw`), while `rtk 1.4.0` dropped **4** facts (`pytest_fail` `debug_marker_before_assert`, `bun_test_fail` `bun_debug_marker_77`, `go_test_pass`, etc.).
- **Head-to-head across 38 commands:** `tkr` smaller on **25**, `rtk` smaller on **12**, tied on **1**.

---

## Savings by Tool Group (Part B)

| Tool Group | Cmds | Raw | `rtk 1.4.0` (Cut) | **`tkr 1.30.2` (Cut)** | Fact Recall (`raw` / `rtk` / **`tkr`**) |
| :--- | ---: | ---: | ---: | ---: | :---: |
| **`git`** | 5 | 76,094 B | 59,813 B (21.4%) | **22,143 B (70.9%)** | 5/5 · 4/5 · **5/5** |
| **`fs`** | 5 | 36,234 B | 8,114 B (77.6%) | **6,443 B (82.2%)** | 10/10 · 10/10 · **10/10** |
| **`cargo`** | 3 | 98,933 B | 70 B (99.9%) | **4,714 B (95.2%)** | 2/2 · 1/2 · **2/2** |
| **`dedup`** | 1 | 18,088 B | 40 B (99.8%) | **126 B (99.3%)** | 1/1 · 1/1 · **1/1** |
| **`go`** | 4 | 2,796 B | 583 B (79.1%) | **520 B (81.4%)** | 8/8 · 8/8 · **8/8** |
| **`python`** | 4 | 10,424 B | 3,419 B (67.2%) | **935 B (91.0%)** | 7/8 · 6/8 · **7/8** |
| **`jstest`** | 4 | 2,550 B | 1,832 B (28.2%) | **1,133 B (55.6%)** | 7/7 · 6/7 · **7/7** |
| **`cpp`** | 3 | 8,524 B | 6,890 B (19.2%) | **673 B (92.1%)** | 5/5 · 5/5 · **5/5** |
| **`docker`** | 3 | 12,656 B | 12,119 B (4.2%) | **3,954 B (68.8%)** | 3/3 · 3/3 · **3/3** |
| **`gh`** | 3 | 11,764 B | 11,824 B (-0.5%) | **6,038 B (48.7%)** | 4/4 · 4/4 · **4/4** |
| **`web`** | 3 | 44,406 B | 44,407 B (-0.0%) | **10,415 B (76.5%)** | 4/5 · 4/5 · **4/5** |

---

## Full Command-by-Command Matrix (38 Identical Commands)

| Step | Command | Raw | `rtk 1.4.0` | **`tkr 1.30.2`** | Cut (`rtk` / **`tkr`**) | Facts (`raw`/`rtk`/`tkr`) | Winner |
| :--- | :--- | ---: | ---: | ---: | :---: | :---: | :---: |
| `git_status` | `git status` | 333 B | 136 B | **333 B** | 59.2% / **0.0%** | 1/0/1 of 1 | rtk |
| `git_log_20` | `git log -n 20` | 4,604 B | 2,012 B | **2,113 B** | 56.3% / **54.1%** | 1/1/1 of 1 | rtk |
| `git_diff_3` | `git diff HEAD~3..HEAD` | 57,347 B | 44,438 B | **6,343 B** | 22.5% / **88.9%** | 1/1/1 of 1 | **tkr** |
| `git_show_head` | `git show HEAD` | 13,190 B | 12,922 B | **12,734 B** | 2.0% / **3.5%** | 1/1/1 of 1 | **tkr** |
| `git_branch_a` | `git branch -a` | 620 B | 305 B | **620 B** | 50.8% / **0.0%** | 1/1/1 of 1 | rtk |
| `rg_symbol` | `rg -n TargetTool src/` | 15,873 B | 2,859 B | **2,252 B** | 82.0% / **85.8%** | 2/2/2 of 2 | **tkr** |
| `grep_symbol` | `grep -rn TargetTool src/` | 15,873 B | 2,859 B | **2,254 B** | 82.0% / **85.8%** | 2/2/2 of 2 | **tkr** |
| `find_rs` | `find src tests -name *.rs` | 1,926 B | 603 B | **1,108 B** | 68.7% / **42.5%** | 2/2/2 of 2 | rtk |
| `ls_la` | `ls -la src/transformer` | 1,193 B | 449 B | **276 B** | 62.4% / **76.9%** | 2/2/2 of 2 | **tkr** |
| `tree_l2` | `tree -L 2 src` | 1,369 B | 1,344 B | **553 B** | 1.8% / **59.6%** | 2/2/2 of 2 | **tkr** |
| `cargo_test` | `cargo test --locked --test offline` | 18,088 B | 40 B | **126 B** | 99.8% / **99.3%** | 2/1/2 of 2 | rtk |
| `cargo_clippy` | `cargo clippy --all-targets --locked -- -D warnings` | 72 B | 30 B | **72 B** | 58.3% / **0.0%** | — | rtk |
| `cargo_fmt_check` | `cargo fmt --all -- --check` | 80,773 B | 0 B | **4,516 B** | 100.0% / **94.4%** | — | **tkr** (rtk exit err) |
| `dedup_cargo_2nd` | `cargo test --locked --test offline` | 18,088 B | 40 B | **126 B** | 99.8% / **99.3%** | 1/1/1 of 1 | rtk |
| `go_test_pass` | `go test -count=1 -v ./passpkg/...` | 2,300 B | 33 B | **24 B** | 98.6% / **99.0%** | 1/1/1 of 1 | **tkr** |
| `go_test_fail` | `go test -count=1 -v ./failpkg/...` | 136 B | 179 B | **136 B** | -31.6% / **0.0%** | 3/3/3 of 3 | **tkr** |
| `go_test_all` | `go test -count=1 ./...` | 277 B | 288 B | **277 B** | -4.0% / **0.0%** | 2/2/2 of 2 | **tkr** |
| `go_vet` | `go vet ./vetpkg/...` | 83 B | 83 B | **83 B** | 0.0% / **0.0%** | 2/2/2 of 2 | tie |
| `pytest_pass` | `pytest -v test_pass.py` | 2,773 B | 27 B | **19 B** | 99.0% / **99.3%** | 1/1/1 of 1 | **tkr** |
| `pytest_fail` | `pytest -v test_fail.py` | 1,110 B | 218 B | **244 B** | 80.4% / **78.0%** | 2/1/2 of 3 | rtk |
| `ruff_check` | `ruff check --no-cache bad_style.py` | 5,036 B | 1,669 B | **637 B** | 66.9% / **87.4%** | 3/3/3 of 3 | **tkr** |
| `ruff_fmt_check` | `ruff format --check --no-cache bad_style.py` | 1,505 B | 1,505 B | **35 B** | 0.0% / **97.7%** | 1/1/1 of 1 | **tkr** |
| `node_test_pass` | `node --test pass.test.mjs` | 477 B | 482 B | **26 B** | -1.0% / **94.5%** | 1/1/1 of 1 | **tkr** |
| `node_test_fail` | `node --test fail.test.mjs` | 983 B | 983 B | **437 B** | 0.0% / **55.5%** | 3/3/3 of 3 | **tkr** |
| `bun_test_pass` | `bun test bun_pass.test.js` | 503 B | 70 B | **83 B** | 86.1% / **83.5%** | 1/1/1 of 1 | rtk |
| `bun_test_fail` | `bun test bun_fail.test.js` | 587 B | 297 B | **587 B** | 49.4% / **0.0%** | 2/1/2 of 2 | rtk |
| `ninja_build` | `ninja -C build` | 2,186 B | 2,186 B | **124 B** | 0.0% / **94.3%** | 1/1/1 of 1 | **tkr** |
| `ctest_fail` | `ctest --test-dir build --output-on-failure` | 1,823 B | 189 B | **114 B** | 89.6% / **93.7%** | 2/2/2 of 2 | **tkr** |
| `ctest_verbose` | `ctest --test-dir build -V` | 4,515 B | 4,515 B | **435 B** | 0.0% / **90.4%** | 2/2/2 of 2 | **tkr** |
| `docker_info` | `docker info` | 1,553 B | 1,553 B | **1,063 B** | 0.0% / **31.6%** | 1/1/1 of 1 | **tkr** |
| `docker_info_json` | `docker info --format json` | 10,423 B | 10,423 B | **2,725 B** | 0.0% / **73.9%** | 1/1/1 of 1 | **tkr** |
| `docker_images` | `docker images` | 680 B | 143 B | **166 B** | 79.0% / **75.6%** | 1/1/1 of 1 | rtk |
| `gh_api_repo` | `gh api repos/BurntSushi/ripgrep` | 5,485 B | 5,485 B | **1,433 B** | 0.0% / **73.9%** | 2/2/2 of 2 | **tkr** |
| `gh_issue_view` | `gh issue view 2351 -R asyncapi/generator` | 3,303 B | 3,363 B | **3,185 B** | -1.8% / **3.6%** | 1/1/1 of 1 | **tkr** |
| `gh_release_view` | `gh release view 14.1.0 -R BurntSushi/ripgrep` | 2,976 B | 2,976 B | **1,420 B** | 0.0% / **52.3%** | 1/1/1 of 1 | **tkr** |
| `curl_docs_html` | `curl -sL https://docs.rs/serde/latest/serde/` | 18,972 B | 18,973 B | **5,491 B** | -0.0% / **71.1%** | 2/2/2 of 2 | **tkr** |
| `curl_json_api` | `curl -sL https://api.github.com/repos/rust-lang/rust` | 6,839 B | 6,839 B | **1,528 B** | 0.0% / **77.7%** | 1/1/1 of 2 | **tkr** |
| `wget_html` | `wget -qO- https://www.rust-lang.org/` | 18,595 B | 18,595 B | **3,396 B** | 0.0% / **81.7%** | 1/1/1 of 1 | **tkr** |

---

## Honest Trade-Offs

### Where `tkr 1.30.2` Leads Decisively
- **`git diff HEAD~3..HEAD`:** 57,347 B → **6,343 B (88.9%)** vs `rtk` 44,438 B (22.5%).
- **`cargo fmt --all -- --check`:** 80,773 B (exit 1) → **4,516 B (94.4%, exit 1)** vs `rtk` swallowing exit code (`rc=0`, 0 B).
- **Web & GitHub API (`curl`, `wget`, `gh api`, `gh release view`):** `tkr` cut **52–82%** while `rtk 1.4.0` cut **0.0%** (and grew `gh_issue_view` +60 B).
- **`docker info --format json`:** 10,423 B → **2,725 B (73.9%)** vs `rtk` 0.0%.
- **C/C++ (`ninja`, `ctest -V`) & Python (`ruff check`/`ruff format --check`):** `tkr` cut **87–98%** vs `rtk` 0–67%.
- **Safety on tiny outputs (`TOKRIM_HOOK=1` output floor):** `tkr` grew **0** outputs, while `rtk` inflated `go_test_fail` (+31.6%), `go_test_all` (+4.0%), and `node_test_pass` (+1.0%).

### Where `rtk 1.4.0` Is Smaller
- `git_status` (`git status`): `rtk` 136 B vs `tkr` 333 B *(facts: `rtk` 0/1 vs `tkr` 1/1)*
- `git_log_20` (`git log -n 20`): `rtk` 2,012 B vs `tkr` 2,113 B
- `git_branch_a` (`git branch -a`): `rtk` 305 B vs `tkr` 620 B
- `find_rs` (`find src tests -name *.rs`): `rtk` 603 B vs `tkr` 1,108 B
- `cargo_test` (`cargo test --locked --test offline`): `rtk` 40 B vs `tkr` 126 B *(facts: `rtk` 1/2 vs `tkr` 2/2)*
- `cargo_clippy` (`cargo clippy --all-targets --locked -- -D warnings`): `rtk` 30 B vs `tkr` 72 B
- `dedup_cargo_2nd` (`cargo test --locked --test offline`): `rtk` 40 B vs `tkr` 126 B
- `pytest_fail` (`pytest -v test_fail.py`): `rtk` 218 B vs `tkr` 244 B *(facts: `rtk` 1/3 vs `tkr` 2/3)*
- `bun_test_pass` (`bun test bun_pass.test.js`): `rtk` 70 B vs `tkr` 83 B
- `bun_test_fail` (`bun test bun_fail.test.js`): `rtk` 297 B vs `tkr` 587 B *(facts: `rtk` 1/2 vs `tkr` 2/2)*
- `docker_images` (`docker images`): `rtk` 143 B vs `tkr` 166 B

### Actionable Findings for `tkr`
1. **Why `dedup_cargo_2nd` printed 126 B instead of `[tkr: unchanged ...]` in Part B:** `cargo test` includes elapsed runtime (`finished in 0.32s` vs `0.33s`) and/or interleaved commands (`cargo_clippy`, `cargo_fmt_check`) between the two `cargo test` runs. Worth checking `src/dedup.rs` to verify whether `cargo test` timing jitter prevents identical-pass dedup!
2. **Small `git status` / `git branch -a` under hook mode:** The hook output floor (`raw < 1536 && saved < 512 && pct < 60`) intentionally left `git status` (333 B) and `git branch -a` (620 B) untouched — which prevented output growth and saved latency, at the cost of ~200–315 B vs `rtk`.
3. **Antigravity `update_steps` variance:** In live `agy` benchmarks, run `k=3` passes or disable checklist churn when comparing turn counts so stochastic `update_steps` calls don't mask real tool-output savings.

---

## Excluded Tools
- `aws`, `gcloud`, `az` (require live cloud credentials).
- `kubectl` (no active local cluster during this run; measured separately in [`../kubectl.md`](../kubectl.md)).
- `terraform`/`tofu`, `golangci-lint`, `mvn`, `gradle`, `mypy`, `tsc`, `eslint`, `biome`, `prettier` (not installed locally in this environment).
