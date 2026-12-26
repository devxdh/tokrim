# Full AI Agent Benchmark (`raw` vs `rtk` vs `tkr`)

**Updated:** 2026-12-26  
**Model:** `gemini:gemini-3.1-flash-lite-preview` (Google AI Studio Gemini API, `temperature=0.0`)  
**Versions:** `tkr 1.33.0`, `rtk 1.4.0`  
**Size Limit Simulation:** outputs over `24,000` characters are cut off and saved to a temp file in all 3 modes (same as Claude Code and Antigravity).  
**Hook Simulation (`tkr`):** `PreToolUse` rewrite + `PostToolUse` on uncovered `>= 4 KB` Bash outputs (matching Claude Code, Copilot CLI, OpenClaw, and Pi).  
**Tasks Run:** 14 (14 skipped)  
**Back to:** [Full Benchmark Report](../REPORT.md) · [README](../README.md)

### Quick Summary

- **Total API tokens:** `tkr` used **112,349** tokens vs `raw` **227,167** (**50.5%** saved) and `rtk` **342,276** (**67.2%** fewer than `rtk`).
- **Reliability:** `tkr` had **4 failed** and **1 repeated** commands, compared to `rtk`'s **9 failed** and **3 repeated** commands.
- **Accuracy:** expected facts matched — `raw` 32/35, `rtk` 32/35, `tkr` 32/35.

---

## 1. Overall Totals (Real Gemini API Tokens)

| Mode | Total API Tokens (vs `raw`) | Turns | Commands | Repeated | Failed | Cut-off Outputs | Lookup Calls (grep / read / recall) | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 227,167 (baseline) | 43 | 55 | 1 | 5 | 13 | 4 / 6 / 0 | 1,909,407 B (0.0%) | 32/35 |
| `rtk` | 342,276 (**-50.7%**) | 60 | 59 | 3 | 9 | 12 | 4 / 5 / 0 | 1,663,629 B (12.9%) | 32/35 |
| `tkr` | 112,349 (**50.5%**) | 43 | 54 | 1 | 4 | 0 | 3 / 4 / 0 | 162,788 B (91.5%) | 32/35 |

### Paired Billed Cost & Turn-Tax Analysis

- **Estimated billed USD (median per task, cache-aware):** `raw` $0.00175 · `rtk` $0.00164 · `tkr` **$0.00067** (Wilcoxon paired `n=14`, `p=0.0011`).
- **Turn-count delta (`tkr - raw`):** median **+0.0 turns/task** (total `43` vs `43`), with **13** `>24,000`-char truncations prevented.
- **Paired quality (exact sign test vs `raw`):** `0` better / `0` worse / `14` tied (`p=1.0000`).

### Workload Bucket Breakdown (Shell-Heavy vs Mixed Coding)

| Bucket | Tasks | `raw` Tokens | `tkr` Tokens (Saved) | Median USD (`raw` -> `tkr`) | Turns (`raw` -> `tkr`) |
| :--- | ---: | ---: | ---: | :---: | :---: |
| Shell-Heavy DevOps / CI / Tests | 10 | 189,331 | 83,663 (+55.8%) | $0.00184 -> $0.00080 | 23 -> 25 |
| Mixed Real-World Coding | 4 | 37,836 | 28,686 (+24.2%) | $0.00062 -> $0.00051 | 20 -> 18 |

---

## 2. What Happened in Each Mode

- **`raw`:** 5 commands exited non-zero; 13 outputs went over the 24,000-char limit and were cut off; 1 commands used pipes or `--jq` directly; the agent ran 4 `grep_file` and 6 `read_file` lookups.
- **`rtk`:** 9 commands exited non-zero; 12 outputs went over the 24,000-char limit and were cut off; the agent ran 4 `grep_file` and 5 `read_file` lookups.
- **`tkr`:** 4 commands exited non-zero; 1 commands used pipes or `--jq` directly; the agent ran 3 `grep_file` and 4 `read_file` lookups.

---

## 3. Task-by-Task Results

### GitHub PR, Checks, Diff, List & Repo (6 commands) (`gh_pr_workflow`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 18,267 (baseline) | 2 | 6 (0 / 0) | 2 | 0 / 0 / 0 | 61,824 B / 61,824 B (**0.0%**) | 2/2 |
| `rtk` | 36,510 (-99.9%) | 7 | 6 (0 / 0) | 1 | 0 / 0 / 0 | 33,503 B / 61,824 B (**45.8%**) | 2/2 |
| `tkr` | 7,823 (57.2%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 16,418 B / 61,824 B (**73.4%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `gh pr view 2356 -R asyncapi/generator --comments`: 6,608 B -> 6,608 B
- `gh pr checks 2356 -R asyncapi/generator`: 2,333 B -> 2,333 B
- `gh pr diff 2356 -R asyncapi/generator`: 958 B -> 958 B
- `gh pr list -R asyncapi/generator --limit 10`: 1,305 B -> 1,305 B
- `gh api repos/asyncapi/generator/pulls/2356`: 25,098 B -> 25,098 B
- `gh repo view asyncapi/generator`: 25,522 B -> 25,522 B

**`rtk` shell calls:**
- `gh pr view 2356 -R asyncapi/generator --comments`: 6,608 B -> 6,608 B
- `gh pr checks 2356 -R asyncapi/generator`: 2,333 B -> 86 B
- `gh pr diff 2356 -R asyncapi/generator`: 958 B -> 700 B
- `gh pr list -R asyncapi/generator --limit 10`: 1,305 B -> 833 B
- `gh api repos/asyncapi/generator/pulls/2356`: 25,098 B -> 25,098 B
- `gh repo view asyncapi/generator`: 25,522 B -> 178 B

**`tkr` shell calls:**
- `gh pr view 2356 -R asyncapi/generator --comments`: 6,608 B -> 4,492 B
- `gh pr checks 2356 -R asyncapi/generator`: 2,333 B -> 29 B
- `gh pr diff 2356 -R asyncapi/generator`: 958 B -> 958 B
- `gh pr list -R asyncapi/generator --limit 10`: 1,305 B -> 1,205 B
- `gh api repos/asyncapi/generator/pulls/2356`: 25,098 B -> 3,394 B
- `gh repo view asyncapi/generator`: 25,522 B -> 6,340 B

</details>

### GitHub Issue, Workflow, CI Log, API & Release (7 commands) (`gh_ci_api_release`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 16,616 (baseline) | 2 | 7 (0 / 0) | 1 | 0 / 0 / 0 | 249,408 B / 249,408 B (**0.0%**) | 2/3 |
| `rtk` | 16,269 (2.1%) | 2 | 7 (0 / 0) | 1 | 0 / 0 / 0 | 248,136 B / 249,408 B (**0.5%**) | 2/3 |
| `tkr` | 8,006 (51.8%) | 2 | 7 (0 / 0) | 0 | 0 / 0 / 0 | 16,394 B / 249,408 B (**93.4%**) | 2/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,303 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,666 B -> 1,666 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 689 B -> 689 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 233,466 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 5,485 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,976 B
- Missing expected facts: MIT

**`rtk` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,363 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,666 B -> 779 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 689 B -> 244 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 233,466 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 5,485 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,976 B
- Missing expected facts: MIT

**`tkr` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,163 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,666 B -> 1,526 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 689 B -> 689 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 6,342 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 1,431 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 1,420 B
- Missing expected facts: MIT

</details>

### HTTP Web Docs & JSON API Research (6 commands) (`curl_wget_web_api`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 44,641 (baseline) | 2 | 6 (0 / 0) | 6 | 0 / 0 / 0 | 1,118,498 B / 1,118,498 B (**0.0%**) | 3/3 |
| `rtk` | 153,475 (-243.8%) | 7 | 6 (0 / 0) | 6 | 0 / 0 / 0 | 1,118,491 B / 1,118,496 B (**0.0%**) | 3/3 |
| `tkr` | 17,221 (61.4%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 43,317 B / 1,118,497 B (**96.1%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,897 B -> 62,897 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 311,142 B
- `curl -sL https://github.com/asyncapi/generator`: 380,429 B -> 380,429 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 311,142 B

**`rtk` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,445 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,897 B -> 62,897 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 311,143 B
- `curl -sL https://github.com/asyncapi/generator`: 380,427 B -> 380,420 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 311,142 B

**`tkr` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 8,931 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,897 B -> 6,342 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 6,385 B
- `curl -sL https://github.com/asyncapi/generator`: 380,428 B -> 6,343 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 8,931 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 6,385 B

</details>

### GitLab CLI Public Project Inspection (6 commands) (`glab_public_repo`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,686 (baseline) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 12,283 B / 12,283 B (**0.0%**) | 3/3 |
| `rtk` | 30,516 (-356.4%) | 7 | 11 (2 / 5) | 0 | 0 / 0 / 0 | 12,216 B / 19,833 B (**38.4%**) | 3/3 |
| `tkr` | 6,195 (7.3%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 11,284 B / 12,283 B (**8.1%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,487 B -> 4,487 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,583 B -> 1,583 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,398 B -> 2,398 B
- `glab release list -R gitlab-org/cli`: 1,159 B -> 1,159 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 970 B
- `glab api projects/gitlab-org%2Fcli/pipelines?per_page=5`: 1,686 B -> 1,686 B

**`rtk` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,487 B -> 4,674 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,583 B -> 966 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,398 B -> 178 B _(exit 1)_
- `glab release list -R gitlab-org/cli`: 1,159 B -> 632 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 970 B
- `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=5'`: 1,686 B -> 1,686 B
- `glab issue list -R gitlab-org/cli --per-page 10 --output ids`: 178 B -> 178 B _(exit 1)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,398 B -> 178 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output details`: 178 B -> 178 B _(exit 1)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,398 B -> 178 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output text`: 2,398 B -> 2,398 B

**`tkr` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,487 B -> 4,475 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,583 B -> 1,330 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,398 B -> 2,297 B
- `glab release list -R gitlab-org/cli`: 1,159 B -> 526 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 970 B
- `glab api projects/gitlab-org%2Fcli/pipelines?per_page=5`: 1,686 B -> 1,686 B

</details>

### Docker Daemon & Container Runtime Inspection (6 commands) (`docker_runtime_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,196 (baseline) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 13,213 B / 13,213 B (**0.0%**) | 1/2 |
| `rtk` | 6,122 (1.2%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 12,626 B / 13,214 B (**4.4%**) | 1/2 |
| `tkr` | 3,367 (45.7%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 4,511 B / 13,213 B (**65.9%**) | 1/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `docker info`: 1,553 B -> 1,553 B
- `docker info --format json`: 10,422 B -> 10,422 B
- `docker ps -a`: 71 B -> 71 B
- `docker images`: 680 B -> 680 B
- `docker network ls`: 205 B -> 205 B
- `docker system df`: 282 B -> 282 B
- Missing expected facts: Server

**`rtk` shell calls:**
- `docker info`: 1,553 B -> 1,553 B
- `docker info --format json`: 10,423 B -> 10,423 B
- `docker ps -a`: 71 B -> 20 B
- `docker images`: 680 B -> 143 B
- `docker network ls`: 205 B -> 205 B
- `docker system df`: 282 B -> 282 B
- Missing expected facts: Server

**`tkr` shell calls:**
- `docker info`: 1,553 B -> 1,063 B
- `docker info --format json`: 10,422 B -> 2,724 B
- `docker ps -a`: 71 B -> 71 B
- `docker images`: 680 B -> 166 B
- `docker network ls`: 205 B -> 205 B
- `docker system df`: 282 B -> 282 B
- Missing expected facts: Server

</details>

### Git History, Diff & Working Tree Inspection (5 commands) (`git_repo_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 19,852 (baseline) | 2 | 5 (0 / 0) | 2 | 0 / 0 / 0 | 208,344 B / 208,344 B (**0.0%**) | 2/2 |
| `rtk` | 17,315 (12.8%) | 2 | 5 (0 / 0) | 2 | 0 / 0 / 0 | 85,592 B / 208,344 B (**58.9%**) | 2/2 |
| `tkr` | 13,510 (31.9%) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 31,235 B / 208,399 B (**85.0%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `git -C /home/dev/projects/tokrim status`: 823 B -> 823 B
- `git -C /home/dev/projects/tokrim log -n 15`: 3,436 B -> 3,436 B
- `git -C /home/dev/projects/tokrim show 1ecda9e`: 94,130 B -> 94,130 B
- `git -C /home/dev/projects/tokrim diff HEAD~3..HEAD`: 108,789 B -> 108,789 B
- `git -C /home/dev/projects/tokrim branch -a`: 1,166 B -> 1,166 B

**`rtk` shell calls:**
- `git -C /home/dev/projects/tokrim status`: 823 B -> 406 B
- `git -C /home/dev/projects/tokrim log -n 15`: 3,436 B -> 1,486 B
- `git -C /home/dev/projects/tokrim show 1ecda9e`: 94,130 B -> 31,211 B
- `git -C /home/dev/projects/tokrim diff HEAD~3..HEAD`: 108,789 B -> 51,950 B
- `git -C /home/dev/projects/tokrim branch -a`: 1,166 B -> 539 B

**`tkr` shell calls:**
- `git -C /home/dev/projects/tokrim status`: 878 B -> 486 B
- `git -C /home/dev/projects/tokrim log -n 15`: 3,436 B -> 1,474 B
- `git -C /home/dev/projects/tokrim show 1ecda9e`: 94,130 B -> 14,407 B
- `git -C /home/dev/projects/tokrim diff HEAD~3..HEAD`: 108,789 B -> 14,341 B
- `git -C /home/dev/projects/tokrim branch -a`: 1,166 B -> 527 B

</details>

### Cargo Workspace Test & Lint Checks (3 commands) (`cargo_workspace_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 15,957 (baseline) | 2 | 3 (0 / 2) | 1 | 0 / 0 / 0 | 112,748 B / 112,748 B (**0.0%**) | 3/3 |
| `rtk` | 9,166 (42.6%) | 2 | 3 (0 / 2) | 1 | 0 / 0 / 0 | 91,438 B / 112,748 B (**18.9%**) | 3/3 |
| `tkr` | 5,471 (65.7%) | 2 | 3 (0 / 2) | 0 | 0 / 0 / 0 | 9,342 B / 112,748 B (**91.7%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `cargo test --manifest-path /home/dev/projects/tokrim/Cargo.toml --locked`: 24,309 B -> 24,309 B _(exit 101)_
- `cargo clippy --manifest-path /home/dev/projects/tokrim/Cargo.toml --all-targets --locked -- -D warnings`: 72 B -> 72 B
- `cargo fmt --manifest-path /home/dev/projects/tokrim/Cargo.toml --all -- --check`: 88,367 B -> 88,367 B _(exit 1)_

**`rtk` shell calls:**
- `cargo test --manifest-path /home/dev/projects/tokrim/Cargo.toml --locked`: 24,309 B -> 3,041 B _(exit 101)_
- `cargo clippy --manifest-path /home/dev/projects/tokrim/Cargo.toml --all-targets --locked -- -D warnings`: 72 B -> 30 B
- `cargo fmt --manifest-path /home/dev/projects/tokrim/Cargo.toml --all -- --check`: 88,367 B -> 88,367 B _(exit 1)_

**`tkr` shell calls:**
- `cargo test --manifest-path /home/dev/projects/tokrim/Cargo.toml --locked`: 24,309 B -> 4,693 B _(exit 101)_
- `cargo clippy --manifest-path /home/dev/projects/tokrim/Cargo.toml --all-targets --locked -- -D warnings`: 72 B -> 72 B
- `cargo fmt --manifest-path /home/dev/projects/tokrim/Cargo.toml --all -- --check`: 88,367 B -> 4,577 B _(exit 1)_

</details>

### Search & Filesystem Utilities (`rg`, `grep`, `find`, `ls`, `tree`, 5 commands) (`fs_search_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 14,849 (baseline) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 35,384 B / 35,384 B (**0.0%**) | 2/2 |
| `rtk` | 17,273 (-16.3%) | 6 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 8,085 B / 35,384 B (**77.2%**) | 2/2 |
| `tkr` | 13,383 (9.9%) | 6 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 5,334 B / 34,315 B (**84.5%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `rg -n TargetTool src/`: 15,875 B -> 15,875 B
- `grep -rn TargetTool src/`: 15,875 B -> 15,875 B
- `find src -name '*.rs'`: 1,072 B -> 1,072 B
- `ls -la src/transformer`: 1,193 B -> 1,193 B
- `tree -L 2 src`: 1,369 B -> 1,369 B

**`rtk` shell calls:**
- `rg -n TargetTool src/`: 15,875 B -> 2,859 B
- `grep -rn TargetTool src/`: 15,875 B -> 2,859 B
- `find src -name '*.rs'`: 1,072 B -> 574 B
- `ls -la src/transformer`: 1,193 B -> 449 B
- `tree -L 2 src`: 1,369 B -> 1,344 B

**`tkr` shell calls:**
- `rg -n TargetTool src/`: 15,875 B -> 2,250 B
- `grep -rn TargetTool src/`: 15,875 B -> 2,252 B
- `find src -name '*.rs' | wc -l`: 3 B -> 3 B
- `ls -la src/transformer`: 1,193 B -> 276 B
- `tree -L 2 src`: 1,369 B -> 553 B

</details>

### Repeat-Run Session Dedup Loop (`cargo test --locked` twice) (`dedup_repeat_loop`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 24,857 (baseline) | 3 | 2 (1 / 2) | 0 | 0 / 0 / 0 | 48,412 B / 48,412 B (**0.0%**) | 1/2 |
| `rtk` | 4,861 (80.4%) | 3 | 2 (1 / 2) | 0 | 0 / 0 / 0 | 6,082 B / 48,412 B (**87.4%**) | 1/2 |
| `tkr` | 5,795 (76.7%) | 3 | 2 (1 / 2) | 0 | 0 / 0 / 0 | 7,072 B / 48,412 B (**85.4%**) | 1/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `cargo test --locked`: 24,207 B -> 24,207 B _(exit 101)_
- `cargo test --locked`: 24,205 B -> 24,205 B _(exit 101, REPEATED)_
- Missing expected facts: 0 failed

**`rtk` shell calls:**
- `cargo test --locked`: 24,207 B -> 3,041 B _(exit 101)_
- `cargo test --locked`: 24,205 B -> 3,041 B _(exit 101, REPEATED)_
- Missing expected facts: 0 failed

**`tkr` shell calls:**
- `cargo test --locked`: 24,205 B -> 4,695 B _(exit 101)_
- `cargo test --locked`: 24,207 B -> 2,377 B _(exit 101, REPEATED)_
- Missing expected facts: 0 failed

</details>

### Forced .raw Recall & Fact-Check (local JSON payload) (`raw_recall_middle`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 21,410 (baseline) | 4 | 1 (0 / 0) | 1 | 1 / 1 / 0 | 35,887 B / 35,887 B (**0.0%**) | 3/3 |
| `rtk` | 21,572 (-0.8%) | 4 | 1 (0 / 0) | 1 | 1 / 1 / 0 | 35,888 B / 35,887 B (**-0.0%**) | 3/3 |
| `tkr` | 2,892 (86.5%) | 2 | 1 (0 / 0) | 0 | 0 / 0 / 0 | 6,284 B / 35,887 B (**82.5%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `curl -sL file:///tmp/tkr_recall_fixture.json`: 35,887 B -> 35,887 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`rtk` shell calls:**
- `curl -sL file:///tmp/tkr_recall_fixture.json`: 35,887 B -> 35,888 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`tkr` shell calls:**
- `curl -sL file:///tmp/tkr_recall_fixture.json`: 35,887 B -> 6,284 B

</details>

### Mixed Real-World Coding Workflow (Read + Grep + python3 + Git) (`mixed_repo_inspection`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 4,891 (baseline) | 5 | 2 (0 / 0) | 0 | 1 / 1 / 0 | 1,216 B / 1,216 B (**0.0%**) | 3/3 |
| `rtk` | 4,625 (5.4%) | 5 | 2 (0 / 0) | 0 | 1 / 1 / 0 | 486 B / 1,216 B (**60.0%**) | 3/3 |
| `tkr` | 4,475 (8.5%) | 5 | 2 (0 / 0) | 0 | 1 / 1 / 0 | 504 B / 1,216 B (**58.6%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `python3 -c "import tomllib; print(tomllib.load(open('Cargo.toml','rb'))['package']['name'])"`: 7 B -> 7 B
- `git log -n 5`: 1,209 B -> 1,209 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`rtk` shell calls:**
- `python3 -c "import tomllib; print(tomllib.load(open('Cargo.toml','rb'))['package']['name'])"`: 7 B -> 7 B
- `git log -n 5`: 1,209 B -> 479 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`tkr` shell calls:**
- `python3 -c "import tomllib; print(tomllib.load(open('Cargo.toml','rb'))['package']['name'])"`: 7 B -> 7 B
- `git log -n 5`: 1,209 B -> 497 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

</details>

### Mixed Coding: Symbol Trace + Targeted Read + Cargo Check (`mixed_symbol_trace`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 5,464 (baseline) | 6 | 3 (0 / 1) | 0 | 0 / 2 / 0 | 254 B / 254 B (**0.0%**) | 3/3 |
| `rtk` | 4,749 (13.1%) | 5 | 3 (0 / 0) | 0 | 0 / 1 / 0 | 901 B / 901 B (**0.0%**) | 3/3 |
| `tkr` | 4,565 (16.5%) | 5 | 3 (0 / 0) | 0 | 0 / 1 / 0 | 901 B / 901 B (**0.0%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `rg -n MIN_POST_BASH_BYTES src/`: 126 B -> 126 B
- `cargo check --locked`: 128 B -> 128 B
- `grep -n "pub fn" src/posthook.rs | grep -A 1 "38"`: 0 B -> 0 B _(exit 1)_
- Recovery calls: 0 `grep_file`, 2 `read_file`

**`rtk` shell calls:**
- `rg -n MIN_POST_BASH_BYTES src/`: 126 B -> 126 B
- `grep -n "pub fn" src/posthook.rs`: 703 B -> 703 B
- `cargo check --locked`: 72 B -> 72 B
- Recovery calls: 0 `grep_file`, 1 `read_file`

**`tkr` shell calls:**
- `rg -n MIN_POST_BASH_BYTES src/`: 126 B -> 126 B
- `grep -n "pub fn" src/posthook.rs`: 703 B -> 703 B
- `cargo check --locked`: 72 B -> 72 B
- Recovery calls: 0 `grep_file`, 1 `read_file`

</details>

### Mixed Coding: Noisy Python Script + Targeted Source Check (`mixed_script_debug`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 21,655 (baseline) | 5 | 2 (0 / 0) | 0 | 1 / 1 / 0 | 10,050 B / 10,050 B (**0.0%**) | 2/2 |
| `rtk` | 15,985 (26.2%) | 4 | 1 (0 / 0) | 0 | 1 / 1 / 0 | 9,393 B / 9,393 B (**0.0%**) | 2/2 |
| `tkr` | 15,821 (26.9%) | 4 | 1 (0 / 0) | 0 | 1 / 1 / 0 | 9,393 B / 9,393 B (**0.0%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `python3 -c "for i in range(1, 250): print(f'INFO processing shard {i}/250 in 12ms')
print('ERROR ERR_SHARD_77 timeout on shard 77')"`: 9,393 B -> 9,393 B
- `ls -R src`: 657 B -> 657 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`rtk` shell calls:**
- `python3 -c "for i in range(1, 250): print(f'INFO processing shard {i}/250 in 12ms')
print('ERROR ERR_SHARD_77 timeout on shard 77')"`: 9,393 B -> 9,393 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`tkr` shell calls:**
- `python3 -c "for i in range(1, 250): print(f'INFO processing shard {i}/250 in 12ms')
print('ERROR ERR_SHARD_77 timeout on shard 77')"`: 9,393 B -> 9,393 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

</details>

### Mixed Coding: Git Commit Review + Targeted Read (`mixed_diff_review`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 5,826 (baseline) | 4 | 1 (0 / 0) | 0 | 1 / 1 / 0 | 1,886 B / 1,886 B (**0.0%**) | 2/2 |
| `rtk` | 3,838 (34.1%) | 4 | 1 (0 / 0) | 0 | 1 / 1 / 0 | 792 B / 1,886 B (**58.0%**) | 2/2 |
| `tkr` | 3,825 (34.3%) | 4 | 1 (0 / 0) | 0 | 1 / 1 / 0 | 799 B / 1,886 B (**57.6%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `git log -n 8`: 1,886 B -> 1,886 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`rtk` shell calls:**
- `git log -n 8`: 1,886 B -> 792 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`tkr` shell calls:**
- `git log -n 8`: 1,886 B -> 799 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

</details>

---

## 4. Skipped Tasks

- `kubectl_cluster_ops` (Kubernetes Cluster Inspection (`kubectl`)): preflight failed: kubectl cluster-info --request-timeout=3s
- `pytest_suite_ops` (Pytest Pass & Failure Debugging (2 commands)): preflight failed: test -d /tmp/pytest-sample
- `jstest_suite_ops` (JS/TS Test Runners (`bun test` & `node --test`, 4 commands)): preflight failed: test -d /tmp/jstest-sample
- `jsdiag_suite_ops` (JS/TS Diagnostics (`tsc`, `eslint`, `biome`, `prettier`, 4 commands)): preflight failed: test -d /tmp/jsdiag-bench/node_modules/.bin
- `jspkg_suite_ops` (JS/TS Runners, Package Ops & Bundlers (`npm`, `vite`, `esbuild`, 5 commands)): preflight failed: test -d /tmp/js-eco-bench/node_modules/.bin
- `go_suite_ops` (Go Tooling (`go test`, `go vet`, `go build`, 5 commands)): preflight failed: test -d /tmp/go-bench/passpkg
- `pytool_suite_ops` (Python Lint & Env (`ruff`, `pip`, `uv`, 4 commands)): preflight failed: test -f /tmp/py-bench/app.py
- `cpp_build_ops` (C/C++ Build & Test (`ninja`, `ctest`, 2 commands)): preflight failed: test -d /tmp/cpp-bench/build
- `oxc_suite_ops` (Oxc & Bunx Toolchain (`oxlint`, `oxfmt`, `bunx`, 3 commands)): missing `oxlint` binary
- `playwright_e2e_ops` (Playwright E2E (`playwright test`, 1 command)): missing `playwright` binary
- `infra_iac_ops` (Infra & Lint (`golangci-lint`, `terraform`, `tofu`, 3 commands)): missing `golangci-lint` binary
- `cloud_cli_ops` (Cloud CLIs (`aws`, `gcloud`, `az`, 3 commands)): missing `aws` binary
- `jvm_build_ops` (JVM Build Tools (`mvn`, `gradle`/`gradlew`, 2 commands)): missing `mvn` binary
- `js_extra_runners_ops` (Extra JS Runners & Bundlers (`vitest`, `jest`, `pnpm`, `yarn`, `next`, 5 commands)): missing `vitest` binary

---

## 5. Reproduce This Evaluation

Anyone can run this exact 25-command benchmark using their own API key (Gemini, OpenAI / OpenRouter / Ollama, or Anthropic):

```bash
cargo build --release --locked

# Google AI Studio (Gemini)
export GEMINI_API_KEY="..."
python3 scripts/bench/agent_eval.py --provider gemini --model gemini-3.1-flash-lite-preview

# OpenAI / OpenRouter / Local Ollama (OpenAI-compatible)
export OPENAI_API_KEY="..."
python3 scripts/bench/agent_eval.py --provider openai --model gpt-4o-mini

# Anthropic (Claude)
export ANTHROPIC_API_KEY="..."
python3 scripts/bench/agent_eval.py --provider anthropic --model claude-sonnet-5-6
```

Optional flags: `--base-url <url>`, `--tool <gh|glab|kubectl|docker|curl_wget>`, `--only <task_id,...>`, `--resume`, `--tkr-bin <path>`, `--rtk-bin <path>`, `--report <path>`.
