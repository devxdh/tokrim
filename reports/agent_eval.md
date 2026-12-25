# Full AI Agent Benchmark (`raw` vs `rtk` vs `tkr`)

**Updated:** 2026-12-25  
**Model:** `gemini:gemini-3.1-flash-lite-preview` (Google AI Studio Gemini API, `temperature=0.0`)  
**Versions:** `tkr 1.28.0`, `rtk 1.4.0`  
**Size Limit Simulation:** outputs over `24,000` characters are cut off and saved to a temp file in all 3 modes (same as Claude Code and Antigravity).  
**Tasks Run:** 14 (14 skipped)  
**Back to:** [Full Benchmark Report](../REPORT.md) · [README](../README.md)

### Quick Summary

- **Total API tokens:** `tkr` used **149,049** tokens vs `raw` **195,855** (**23.9%** saved) and `rtk` **324,681** (**54.1%** fewer than `rtk`).
- **Reliability:** `tkr` had **1 failed** and **1 repeated** commands, compared to `rtk`'s **4 failed** and **2 repeated** commands.
- **Accuracy:** expected facts matched — `raw` 32/35, `rtk` 32/35, `tkr` 33/35.

---

## 1. Overall Totals (Real Gemini API Tokens)

| Mode | Total API Tokens (vs `raw`) | Turns | Commands | Repeated | Failed | Cut-off Outputs | Lookup Calls (grep / read / recall) | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 195,855 (baseline) [spread 195,692–197,423] | 41 | 54 | 1 | 1 | 13 | 4 / 5 / 0 | 1,828,691 B (0.0%) | 32/35 |
| `rtk` | 324,681 (**-65.8%**) [spread 324,382–337,624] | 58 | 57 | 2 | 4 | 12 | 4 / 5 / 0 | 1,616,007 B (11.6%) | 32/35 |
| `tkr` | 149,049 (**23.9%**) [spread 147,232–149,199] | 44 | 54 | 1 | 1 | 0 | 3 / 5 / 0 | 246,853 B (86.5%) | 33/35 |

### Paired Billed Cost & Turn-Tax Analysis

- **Estimated billed USD (median per task, cache-aware):** `raw` $0.00156 · `rtk` $0.00162 · `tkr` **$0.00096** (Wilcoxon paired `n=14`, `p=0.0901`).
- **Turn-count delta (`tkr - raw`):** median **+0.0 turns/task** (total `44` vs `41`), with **13** `>24,000`-char truncations prevented.
- **Paired quality (exact sign test vs `raw`):** `1` better / `0` worse / `13` tied (`p=1.0000`).

### Workload Bucket Breakdown (Shell-Heavy vs Mixed Coding)

| Bucket | Tasks | `raw` Tokens | `tkr` Tokens (Saved) | Median USD (`raw` -> `tkr`) | Turns (`raw` -> `tkr`) |
| :--- | ---: | ---: | ---: | :---: | :---: |
| Shell-Heavy DevOps / CI / Tests | 10 | 177,992 | 112,246 (+36.9%) | $0.00181 -> $0.00096 | 23 -> 25 |
| Mixed Real-World Coding | 4 | 17,863 | 36,803 (-106.0%) | $0.00052 -> $0.00088 | 18 -> 19 |

### Statistical Analysis (Mean ± SD, 95% CI, Paired t-test)

- **`raw`:** mean 13,990 ± 10,861 tok · 95% CI [7,720, 20,259] · baseline
- **`rtk`:** mean 23,192 ± 38,659 tok · 95% CI [874, 45,509] · t=-1.15, df=13, p=0.2589
- **`tkr`:** mean 10,646 ± 8,743 tok · 95% CI [5,599, 15,693] · t=1.63, df=13, p=0.1098

---

## 2. What Happened in Each Mode

- **`raw`:** 1 commands exited non-zero; 13 outputs went over the 24,000-char limit and were cut off; 1 file redirects (`>`) skipped compaction; the agent ran 4 `grep_file` and 5 `read_file` lookups.
- **`rtk`:** 4 commands exited non-zero; 12 outputs went over the 24,000-char limit and were cut off; the agent ran 4 `grep_file` and 5 `read_file` lookups.
- **`tkr`:** 1 commands exited non-zero; the agent ran 3 `grep_file` and 5 `read_file` lookups.

---

## 3. Task-by-Task Results

### GitHub PR, Checks, Diff, List & Repo (6 commands) (`gh_pr_workflow`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 18,270 (baseline) | 2 | 6 (0 / 0) | 2 | 0 / 0 / 0 | 61,824 B / 61,824 B (**0.0%**) | 2/2 |
| `rtk` | 36,521 (-99.9%) | 7 | 6 (0 / 0) | 1 | 0 / 0 / 0 | 33,503 B / 61,824 B (**45.8%**) | 2/2 |
| `tkr` | 13,232 (27.6%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 32,904 B / 61,824 B (**46.8%**) | 2/2 |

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
- `gh pr view 2356 -R asyncapi/generator --comments`: 6,608 B -> 4,569 B
- `gh pr checks 2356 -R asyncapi/generator`: 2,333 B -> 29 B
- `gh pr diff 2356 -R asyncapi/generator`: 958 B -> 958 B
- `gh pr list -R asyncapi/generator --limit 10`: 1,305 B -> 1,205 B
- `gh api repos/asyncapi/generator/pulls/2356`: 25,098 B -> 5,494 B
- `gh repo view asyncapi/generator`: 25,522 B -> 20,649 B

</details>

### GitHub Issue, Workflow, CI Log, API & Release (7 commands) (`gh_ci_api_release`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 16,688 (baseline) | 2 | 7 (0 / 0) | 1 | 0 / 0 / 0 | 249,744 B / 249,744 B (**0.0%**) | 2/3 |
| `rtk` | 16,243 (2.7%) | 2 | 7 (0 / 0) | 1 | 0 / 0 / 0 | 248,172 B / 249,744 B (**0.6%**) | 2/3 |
| `tkr` | 15,038 (9.9%) | 2 | 7 (0 / 0) | 0 | 0 / 0 / 0 | 31,035 B / 249,744 B (**87.6%**) | 2/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,303 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,556 B -> 1,556 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 1,135 B -> 1,135 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 233,466 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 5,485 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,976 B
- Missing expected facts: MIT

**`rtk` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,363 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,556 B -> 767 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 1,135 B -> 292 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 233,466 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 5,485 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,976 B
- Missing expected facts: MIT

**`tkr` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,185 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,556 B -> 1,416 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 1,135 B -> 1,135 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 20,652 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 1,404 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 1,420 B
- Missing expected facts: MIT

</details>

### HTTP Web Docs & JSON API Research (6 commands) (`curl_wget_web_api`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 44,681 (baseline) | 2 | 6 (0 / 0) | 6 | 0 / 0 / 0 | 1,118,501 B / 1,118,501 B (**0.0%**) | 3/3 |
| `rtk` | 153,495 (-243.5%) | 7 | 6 (0 / 0) | 6 | 0 / 0 / 0 | 1,118,490 B / 1,118,498 B (**0.0%**) | 3/3 |
| `tkr` | 36,031 (19.4%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 97,105 B / 1,118,501 B (**91.3%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,897 B -> 62,897 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 311,142 B
- `curl -sL https://github.com/asyncapi/generator`: 380,432 B -> 380,432 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 311,142 B

**`rtk` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,445 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,897 B -> 62,897 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 311,143 B
- `curl -sL https://github.com/asyncapi/generator`: 380,429 B -> 380,419 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 311,142 B

**`tkr` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 8,873 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,897 B -> 20,652 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 19,027 B
- `curl -sL https://github.com/asyncapi/generator`: 380,432 B -> 20,653 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 8,873 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 19,027 B

</details>

### GitLab CLI Public Project Inspection (6 commands) (`glab_public_repo`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,581 (baseline) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 12,142 B / 12,142 B (**0.0%**) | 3/3 |
| `rtk` | 20,100 (-205.4%) | 5 | 9 (1 / 3) | 0 | 0 / 0 / 0 | 11,614 B / 17,114 B (**32.1%**) | 3/3 |
| `tkr` | 6,494 (1.3%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 11,608 B / 12,142 B (**4.4%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,489 B -> 4,489 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,459 B -> 1,459 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,397 B -> 2,397 B
- `glab release list -R gitlab-org/cli`: 1,157 B -> 1,157 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 970 B
- `glab api projects/gitlab-org%2Fcli/pipelines?per_page=5`: 1,670 B -> 1,670 B

**`rtk` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,489 B -> 4,518 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,459 B -> 895 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,397 B -> 178 B _(exit 1)_
- `glab release list -R gitlab-org/cli`: 1,157 B -> 630 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 970 B
- `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=5'`: 1,670 B -> 1,670 B
- `glab issue list -R gitlab-org/cli --per-page 10 --output ids`: 178 B -> 178 B _(exit 1)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,397 B -> 178 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output text`: 2,397 B -> 2,397 B

**`tkr` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,489 B -> 4,477 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,459 B -> 1,459 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,397 B -> 2,397 B
- `glab release list -R gitlab-org/cli`: 1,157 B -> 635 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 970 B
- `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=5'`: 1,670 B -> 1,670 B

</details>

### Docker Daemon & Container Runtime Inspection (6 commands) (`docker_runtime_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,205 (baseline) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 13,213 B / 13,213 B (**0.0%**) | 1/2 |
| `rtk` | 6,124 (1.3%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 12,626 B / 13,214 B (**4.4%**) | 1/2 |
| `tkr` | 3,533 (43.1%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 4,484 B / 13,214 B (**66.1%**) | 1/2 |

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
- `docker info --format json`: 10,423 B -> 2,697 B
- `docker ps -a`: 71 B -> 71 B
- `docker images`: 680 B -> 166 B
- `docker network ls`: 205 B -> 205 B
- `docker system df`: 282 B -> 282 B
- Missing expected facts: Server

</details>

### Git History, Diff & Working Tree Inspection (5 commands) (`git_repo_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 17,017 (baseline) | 2 | 5 (0 / 0) | 2 | 0 / 0 / 0 | 174,841 B / 174,841 B (**0.0%**) | 1/2 |
| `rtk` | 14,683 (13.7%) | 2 | 5 (0 / 0) | 2 | 0 / 0 / 0 | 62,009 B / 174,841 B (**64.5%**) | 2/2 |
| `tkr` | 10,376 (39.0%) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 24,739 B / 174,841 B (**85.9%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `git -C /home/dev/projects/tokrim status`: 1,435 B -> 1,435 B
- `git -C /home/dev/projects/tokrim log -n 15`: 3,338 B -> 3,338 B
- `git -C /home/dev/projects/tokrim show 1ecda9e`: 94,130 B -> 94,130 B
- `git -C /home/dev/projects/tokrim diff HEAD~3..HEAD`: 75,787 B -> 75,787 B
- `git -C /home/dev/projects/tokrim branch -a`: 151 B -> 151 B
- Missing expected facts: tokrim

**`rtk` shell calls:**
- `git -C /home/dev/projects/tokrim status`: 1,435 B -> 834 B
- `git -C /home/dev/projects/tokrim log -n 15`: 3,338 B -> 1,501 B
- `git -C /home/dev/projects/tokrim show 1ecda9e`: 94,130 B -> 31,211 B
- `git -C /home/dev/projects/tokrim diff HEAD~3..HEAD`: 75,787 B -> 28,421 B
- `git -C /home/dev/projects/tokrim branch -a`: 151 B -> 42 B

**`tkr` shell calls:**
- `git -C /home/dev/projects/tokrim status`: 1,435 B -> 858 B
- `git -C /home/dev/projects/tokrim log -n 15`: 3,338 B -> 1,479 B
- `git -C /home/dev/projects/tokrim show 1ecda9e`: 94,130 B -> 11,158 B
- `git -C /home/dev/projects/tokrim diff HEAD~3..HEAD`: 75,787 B -> 11,184 B
- `git -C /home/dev/projects/tokrim branch -a`: 151 B -> 60 B

</details>

### Cargo Workspace Test & Lint Checks (3 commands) (`cargo_workspace_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 13,943 (baseline) | 2 | 3 (0 / 1) | 1 | 0 / 0 / 0 | 90,840 B / 90,840 B (**0.0%**) | 3/3 |
| `rtk` | 8,092 (42.0%) | 2 | 3 (0 / 1) | 1 | 0 / 0 / 0 | 73,946 B / 90,998 B (**18.7%**) | 3/3 |
| `tkr` | 3,933 (71.8%) | 2 | 3 (0 / 1) | 0 | 0 / 0 / 0 | 4,363 B / 90,840 B (**95.2%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `cargo test --manifest-path /home/dev/projects/tokrim/Cargo.toml --locked`: 16,905 B -> 16,905 B
- `cargo clippy --manifest-path /home/dev/projects/tokrim/Cargo.toml --all-targets --locked -- -D warnings`: 72 B -> 72 B
- `cargo fmt --manifest-path /home/dev/projects/tokrim/Cargo.toml --all -- --check`: 73,863 B -> 73,863 B _(exit 1)_

**`rtk` shell calls:**
- `cargo test --manifest-path /home/dev/projects/tokrim/Cargo.toml --locked`: 16,905 B -> 53 B
- `cargo clippy --manifest-path /home/dev/projects/tokrim/Cargo.toml --all-targets --locked -- -D warnings`: 230 B -> 30 B
- `cargo fmt --manifest-path /home/dev/projects/tokrim/Cargo.toml --all -- --check`: 73,863 B -> 73,863 B _(exit 1)_

**`tkr` shell calls:**
- `cargo test --manifest-path /home/dev/projects/tokrim/Cargo.toml --locked`: 16,905 B -> 147 B
- `cargo clippy --manifest-path /home/dev/projects/tokrim/Cargo.toml --all-targets --locked -- -D warnings`: 72 B -> 11 B
- `cargo fmt --manifest-path /home/dev/projects/tokrim/Cargo.toml --all -- --check`: 73,863 B -> 4,205 B _(exit 1)_

</details>

### Search & Filesystem Utilities (`rg`, `grep`, `find`, `ls`, `tree`, 5 commands) (`fs_search_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 14,816 (baseline) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 35,239 B / 35,239 B (**0.0%**) | 2/2 |
| `rtk` | 17,353 (-17.1%) | 6 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 8,011 B / 35,239 B (**77.3%**) | 2/2 |
| `tkr` | 14,473 (2.3%) | 6 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 5,838 B / 35,239 B (**83.4%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `rg -n TargetTool src/`: 15,873 B -> 15,873 B
- `grep -rn TargetTool src/`: 15,873 B -> 15,873 B
- `find src -name '*.rs'`: 1,031 B -> 1,031 B
- `ls -la src/transformer`: 1,142 B -> 1,142 B
- `tree -L 2 src`: 1,320 B -> 1,320 B

**`rtk` shell calls:**
- `rg -n TargetTool src/`: 15,873 B -> 2,859 B
- `grep -rn TargetTool src/`: 15,873 B -> 2,859 B
- `find src -name '*.rs'`: 1,031 B -> 573 B
- `ls -la src/transformer`: 1,142 B -> 425 B
- `tree -L 2 src`: 1,320 B -> 1,295 B

**`tkr` shell calls:**
- `rg -n TargetTool src/`: 15,873 B -> 2,223 B
- `grep -rn TargetTool src/`: 15,873 B -> 2,225 B
- `find src -name '*.rs'`: 1,031 B -> 597 B
- `ls -la src/transformer`: 1,142 B -> 261 B
- `tree -L 2 src`: 1,320 B -> 532 B

</details>

### Repeat-Run Session Dedup Loop (`cargo test --locked` twice) (`dedup_repeat_loop`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 18,378 (baseline) | 3 | 2 (1 / 0) | 0 | 0 / 0 / 0 | 32,874 B / 32,874 B (**0.0%**) | 2/2 |
| `rtk` | 1,899 (89.7%) | 3 | 2 (1 / 0) | 0 | 0 / 0 / 0 | 106 B / 32,874 B (**99.7%**) | 1/2 |
| `tkr` | 2,213 (88.0%) | 3 | 2 (1 / 0) | 0 | 0 / 0 / 0 | 294 B / 32,874 B (**99.1%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `cargo test --locked`: 16,437 B -> 16,437 B
- `cargo test --locked`: 16,437 B -> 16,437 B _(REPEATED)_

**`rtk` shell calls:**
- `cargo test --locked`: 16,437 B -> 53 B
- `cargo test --locked`: 16,437 B -> 53 B _(REPEATED)_
- Missing expected facts: 0 failed

**`tkr` shell calls:**
- `cargo test --locked`: 16,437 B -> 147 B
- `cargo test --locked`: 16,437 B -> 147 B _(REPEATED)_

</details>

### Forced .raw Recall & Fact-Check (local JSON payload) (`raw_recall_middle`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 21,413 (baseline) | 4 | 1 (0 / 0) | 1 | 1 / 1 / 0 | 35,887 B / 35,887 B (**0.0%**) | 3/3 |
| `rtk` | 21,575 (-0.8%) | 4 | 1 (0 / 0) | 1 | 1 / 1 / 0 | 35,888 B / 35,887 B (**-0.0%**) | 3/3 |
| `tkr` | 6,923 (67.7%) | 2 | 1 (0 / 0) | 0 | 0 / 0 / 0 | 20,522 B / 35,887 B (**42.8%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `curl -sL file:///tmp/tkr_recall_fixture.json`: 35,887 B -> 35,887 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`rtk` shell calls:**
- `curl -sL file:///tmp/tkr_recall_fixture.json`: 35,887 B -> 35,888 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`tkr` shell calls:**
- `curl -sL file:///tmp/tkr_recall_fixture.json`: 35,887 B -> 20,522 B

</details>

### Mixed Real-World Coding Workflow (Read + Grep + python3 + Git) (`mixed_repo_inspection`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 4,822 (baseline) | 5 | 2 (0 / 0) | 0 | 1 / 1 / 0 | 1,250 B / 1,250 B (**0.0%**) | 3/3 |
| `rtk` | 4,599 (4.6%) | 5 | 2 (0 / 0) | 0 | 1 / 1 / 0 | 606 B / 1,250 B (**51.5%**) | 3/3 |
| `tkr` | 11,896 (-146.7%) | 6 | 3 (0 / 0) | 0 | 1 / 1 / 0 | 3,541 B / 2,175,765 B (**99.8%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `python3 -c "import tomllib; print(tomllib.load(open('Cargo.toml','rb'))['package']['name'])"`: 7 B -> 7 B
- `git log -n 5`: 1,243 B -> 1,243 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`rtk` shell calls:**
- `python3 -c "import tomllib; print(tomllib.load(open('Cargo.toml','rb'))['package']['name'])"`: 7 B -> 7 B
- `git log -n 5`: 1,243 B -> 599 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`tkr` shell calls:**
- `ls -R`: 2,174,515 B -> 2,915 B
- `python3 -c "import tomllib; print(tomllib.load(open('Cargo.toml','rb'))['package']['name'])"`: 7 B -> 7 B
- `git log -n 5`: 1,243 B -> 619 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

</details>

### Mixed Coding: Symbol Trace + Targeted Read + Cargo Check (`mixed_symbol_trace`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 3,129 (baseline) | 4 | 2 (0 / 0) | 0 | 0 / 1 / 0 | 408 B / 408 B (**0.0%**) | 3/3 |
| `rtk` | 4,471 (-42.9%) | 5 | 3 (0 / 0) | 0 | 0 / 1 / 0 | 775 B / 851 B (**8.9%**) | 3/3 |
| `tkr` | 4,601 (-47.0%) | 5 | 2 (0 / 0) | 0 | 0 / 2 / 0 | 137 B / 198 B (**30.8%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `rg -n MIN_POST_BASH_BYTES src/`: 126 B -> 126 B
- `cargo check --locked`: 282 B -> 282 B
- Recovery calls: 0 `grep_file`, 1 `read_file`

**`rtk` shell calls:**
- `rg -n MIN_POST_BASH_BYTES src/`: 126 B -> 126 B
- `cargo check --locked`: 176 B -> 100 B
- `grep -n "pub fn" src/posthook.rs`: 549 B -> 549 B
- Recovery calls: 0 `grep_file`, 1 `read_file`

**`tkr` shell calls:**
- `rg -n MIN_POST_BASH_BYTES src/`: 126 B -> 126 B
- `cargo check --locked`: 72 B -> 11 B
- Recovery calls: 0 `grep_file`, 2 `read_file`

</details>

### Mixed Coding: Noisy Python Script + Targeted Source Check (`mixed_script_debug`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 4,264 (baseline) | 5 | 2 (0 / 0) | 0 | 1 / 1 / 0 | 39 B / 39 B (**0.0%**) | 2/2 |
| `rtk` | 15,933 (-273.7%) | 4 | 1 (0 / 0) | 0 | 1 / 1 / 0 | 9,393 B / 9,393 B (**0.0%**) | 2/2 |
| `tkr` | 16,155 (-278.9%) | 4 | 1 (0 / 0) | 0 | 1 / 1 / 0 | 9,393 B / 9,393 B (**0.0%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `python3 -c "for i in range(1, 250): print(f'INFO processing shard {i}/250 in 12ms')
print('ERROR ERR_SHARD_77 timeout on shard 77')" > output.txt`: 0 B -> 0 B
- `tail -n 1 output.txt`: 39 B -> 39 B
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
| `raw` | 5,648 (baseline) | 4 | 1 (0 / 0) | 0 | 1 / 1 / 0 | 1,889 B / 1,889 B (**0.0%**) | 2/2 |
| `rtk` | 3,593 (36.4%) | 4 | 1 (0 / 0) | 0 | 1 / 1 / 0 | 868 B / 1,889 B (**54.0%**) | 2/2 |
| `tkr` | 4,151 (26.5%) | 4 | 1 (0 / 0) | 0 | 1 / 1 / 0 | 890 B / 1,889 B (**52.9%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `git log -n 8`: 1,889 B -> 1,889 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`rtk` shell calls:**
- `git log -n 8`: 1,889 B -> 868 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`tkr` shell calls:**
- `git log -n 8`: 1,889 B -> 890 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

</details>

---

## 4. Skipped Tasks

- `kubectl_cluster_ops` (Kubernetes Cluster Inspection (`kubectl`)): not run
- `pytest_suite_ops` (Pytest Pass & Failure Debugging (2 commands)): not run
- `jstest_suite_ops` (JS/TS Test Runners (`bun test` & `node --test`, 4 commands)): not run
- `jsdiag_suite_ops` (JS/TS Diagnostics (`tsc`, `eslint`, `biome`, `prettier`, 4 commands)): not run
- `jspkg_suite_ops` (JS/TS Runners, Package Ops & Bundlers (`npm`, `vite`, `esbuild`, 5 commands)): not run
- `go_suite_ops` (Go Tooling (`go test`, `go vet`, `go build`, 5 commands)): not run
- `pytool_suite_ops` (Python Lint & Env (`ruff`, `pip`, `uv`, 4 commands)): not run
- `cpp_build_ops` (C/C++ Build & Test (`ninja`, `ctest`, 2 commands)): not run
- `oxc_suite_ops` (Oxc & Bunx Toolchain (`oxlint`, `oxfmt`, `bunx`, 3 commands)): not run
- `playwright_e2e_ops` (Playwright E2E (`playwright test`, 1 command)): not run
- `infra_iac_ops` (Infra & Lint (`golangci-lint`, `terraform`, `tofu`, 3 commands)): not run
- `cloud_cli_ops` (Cloud CLIs (`aws`, `gcloud`, `az`, 3 commands)): not run
- `jvm_build_ops` (JVM Build Tools (`mvn`, `gradle`/`gradlew`, 2 commands)): not run
- `js_extra_runners_ops` (Extra JS Runners & Bundlers (`vitest`, `jest`, `pnpm`, `yarn`, `next`, 5 commands)): not run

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
python3 scripts/bench/agent_eval.py --provider anthropic --model claude-3-5-haiku-latest
```

Optional flags: `--base-url <url>`, `--tool <gh|glab|kubectl|docker|curl_wget>`, `--only <task_id,...>`, `--resume`, `--tkr-bin <path>`, `--rtk-bin <path>`, `--report <path>`.
