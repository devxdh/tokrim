# Full AI Agent Benchmark (`raw` vs `rtk` vs `tkr`)

**Updated:** 2026-12-22  
**Model:** `gemini:gemini-3.1-flash-lite-preview` (Google AI Studio Gemini API, `temperature=0.0`)  
**Versions:** `tkr 1.14.0`, `rtk 1.4.0`  
**Size Limit Simulation:** outputs over `24,000` characters are cut off and saved to a temp file in all 3 modes (same as Claude Code and Antigravity).  
**Tasks Run:** 9 (14 skipped)  
**Back to:** [Full Benchmark Report](../REPORT.md) · [README](../README.md)

### Quick Summary

- **Total API tokens:** `tkr` used **120,247** tokens vs `raw` **157,733** (**23.8%** saved) and `rtk` **316,188** (**62.0%** fewer than `rtk`).
- **Reliability:** `tkr` had **1 failed** and **0 repeated** commands, compared to `rtk`'s **8 failed** and **3 repeated** commands.
- **Accuracy:** expected facts matched — `raw` 21/23, `rtk` 21/23, `tkr` 20/23.

---

## 1. Overall Totals (Real Gemini API Tokens)

| Mode | Total API Tokens (vs `raw`) | Turns | Commands | Repeated | Failed | Cut-off Outputs | Lookup Calls (grep / read / recall) | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 157,733 (baseline) | 20 | 45 | 0 | 1 | 13 | 1 / 1 / 0 | 1,767,027 B (0.0%) | 21/23 |
| `rtk` | 316,188 (**-100.5%**) | 41 | 52 | 3 | 8 | 12 | 1 / 1 / 0 | 1,538,578 B (12.9%) | 21/23 |
| `tkr` | 120,247 (**23.8%**) | 24 | 45 | 0 | 1 | 0 | 1 / 1 / 0 | 236,519 B (86.6%) | 20/23 |

---

## 2. What Happened in Each Mode

- **`raw`:** 1 commands exited non-zero; 13 outputs went over the 24,000-char limit and were cut off; the agent ran 1 `grep_file` and 1 `read_file` lookups.
- **`rtk`:** 8 commands exited non-zero; 12 outputs went over the 24,000-char limit and were cut off; the agent ran 1 `grep_file` and 1 `read_file` lookups.
- **`tkr`:** 1 commands exited non-zero; the agent ran 1 `grep_file` and 1 `read_file` lookups.

---

## 3. Task-by-Task Results

### GitHub PR, Checks, Diff, List & Repo (6 commands) (`gh_pr_workflow`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 18,288 (baseline) | 2 | 6 (0 / 0) | 2 | 0 / 0 / 0 | 61,857 B / 61,857 B (**0.0%**) | 2/2 |
| `rtk` | 36,501 (-99.6%) | 7 | 6 (0 / 0) | 1 | 0 / 0 / 0 | 33,515 B / 61,857 B (**45.8%**) | 2/2 |
| `tkr` | 13,286 (27.4%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 33,111 B / 61,857 B (**46.5%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `gh pr view 2356 -R asyncapi/generator --comments`: 6,608 B -> 6,608 B
- `gh pr checks 2356 -R asyncapi/generator`: 2,333 B -> 2,333 B
- `gh pr diff 2356 -R asyncapi/generator`: 958 B -> 958 B
- `gh pr list -R asyncapi/generator --limit 10`: 1,338 B -> 1,338 B
- `gh api repos/asyncapi/generator/pulls/2356`: 25,098 B -> 25,098 B
- `gh repo view asyncapi/generator`: 25,522 B -> 25,522 B

**`rtk` shell calls:**
- `gh pr view 2356 -R asyncapi/generator --comments`: 6,608 B -> 6,608 B
- `gh pr checks 2356 -R asyncapi/generator`: 2,333 B -> 86 B
- `gh pr diff 2356 -R asyncapi/generator`: 958 B -> 700 B
- `gh pr list -R asyncapi/generator --limit 10`: 1,338 B -> 845 B
- `gh api repos/asyncapi/generator/pulls/2356`: 25,098 B -> 25,098 B
- `gh repo view asyncapi/generator`: 25,522 B -> 178 B

**`tkr` shell calls:**
- `gh pr view 2356 -R asyncapi/generator --comments`: 6,608 B -> 4,572 B
- `gh pr checks 2356 -R asyncapi/generator`: 2,333 B -> 29 B
- `gh pr diff 2356 -R asyncapi/generator`: 958 B -> 958 B
- `gh pr list -R asyncapi/generator --limit 10`: 1,338 B -> 1,318 B
- `gh api repos/asyncapi/generator/pulls/2356`: 25,098 B -> 5,582 B
- `gh repo view asyncapi/generator`: 25,522 B -> 20,652 B

</details>

### GitHub Issue, Workflow, CI Log, API & Release (7 commands) (`gh_ci_api_release`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 16,573 (baseline) | 2 | 7 (0 / 0) | 1 | 0 / 0 / 0 | 249,197 B / 249,197 B (**0.0%**) | 2/3 |
| `rtk` | 16,286 (1.7%) | 2 | 7 (0 / 0) | 1 | 0 / 0 / 0 | 248,151 B / 249,197 B (**0.4%**) | 2/3 |
| `tkr` | 15,911 (4.0%) | 2 | 7 (0 / 0) | 0 | 0 / 0 / 0 | 32,357 B / 249,197 B (**87.0%**) | 2/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,303 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,402 B -> 1,402 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 742 B -> 742 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 233,466 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 5,485 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,976 B
- Missing expected facts: MIT

**`rtk` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,363 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,402 B -> 761 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 742 B -> 277 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 233,466 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 5,485 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,976 B
- Missing expected facts: MIT

**`tkr` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,293 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,402 B -> 1,382 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 742 B -> 742 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 20,655 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 1,510 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,952 B
- Missing expected facts: MIT

</details>

### HTTP Web Docs & JSON API Research (6 commands) (`curl_wget_web_api`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 44,814 (baseline) | 2 | 6 (0 / 0) | 6 | 0 / 0 / 0 | 1,075,466 B / 1,075,466 B (**0.0%**) | 3/3 |
| `rtk` | 153,897 (-243.4%) | 7 | 6 (0 / 0) | 6 | 0 / 0 / 0 | 1,075,460 B / 1,075,466 B (**0.0%**) | 3/3 |
| `tkr` | 35,627 (20.5%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 98,929 B / 1,075,467 B (**90.8%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,816 B -> 62,816 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 289,559 B
- `curl -sL https://github.com/asyncapi/generator`: 380,644 B -> 380,644 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 289,559 B

**`rtk` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,445 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,816 B -> 62,816 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 289,560 B
- `curl -sL https://github.com/asyncapi/generator`: 380,644 B -> 380,636 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 289,559 B

**`tkr` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 8,937 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,816 B -> 20,655 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 19,872 B
- `curl -sL https://github.com/asyncapi/generator`: 380,645 B -> 20,656 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 8,937 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 19,872 B

</details>

### GitLab CLI Public Project Inspection (6 commands) (`glab_public_repo`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,647 (baseline) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 12,050 B / 12,050 B (**0.0%**) | 3/3 |
| `rtk` | 40,121 (-503.6%) | 9 | 13 (3 / 7) | 0 | 0 / 0 / 0 | 12,228 B / 38,605 B (**68.3%**) | 3/3 |
| `tkr` | 6,333 (4.7%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 11,342 B / 12,050 B (**5.9%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,487 B -> 4,487 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,445 B -> 1,445 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,267 B -> 2,267 B
- `glab release list -R gitlab-org/cli`: 1,158 B -> 1,158 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 970 B
- `glab api projects/gitlab-org%2Fcli/pipelines?per_page=5`: 1,723 B -> 1,723 B

**`rtk` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,487 B -> 4,518 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,445 B -> 873 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,267 B -> 178 B _(exit 1)_
- `glab release list -R gitlab-org/cli`: 1,158 B -> 631 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 970 B
- `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=5'`: 1,723 B -> 1,723 B
- `glab issue list -R gitlab-org/cli --per-page 1`: 192 B -> 178 B _(exit 1)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,267 B -> 178 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli`: 7,057 B -> 178 B _(exit 1)_
- `glab issue list -R gitlab-org/cli --help`: 5,448 B -> 178 B _(exit 1)_
- `glab issue list -R gitlab-org/cli`: 7,057 B -> 178 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,267 B -> 178 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10 -F details`: 2,267 B -> 2,267 B

**`tkr` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,487 B -> 4,475 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,445 B -> 1,423 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,267 B -> 2,267 B
- `glab release list -R gitlab-org/cli`: 1,158 B -> 769 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 745 B
- `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=5'`: 1,723 B -> 1,663 B

</details>

### Docker Daemon & Container Runtime Inspection (6 commands) (`docker_runtime_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,207 (baseline) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 13,212 B / 13,212 B (**0.0%**) | 1/2 |
| `rtk` | 6,122 (1.4%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 12,624 B / 13,212 B (**4.5%**) | 1/2 |
| `tkr` | 3,747 (39.6%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 4,939 B / 13,212 B (**62.6%**) | 1/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `docker info`: 1,552 B -> 1,552 B
- `docker info --format json`: 10,422 B -> 10,422 B
- `docker ps -a`: 71 B -> 71 B
- `docker images`: 680 B -> 680 B
- `docker network ls`: 205 B -> 205 B
- `docker system df`: 282 B -> 282 B
- Missing expected facts: Server

**`rtk` shell calls:**
- `docker info`: 1,552 B -> 1,552 B
- `docker info --format json`: 10,422 B -> 10,422 B
- `docker ps -a`: 71 B -> 20 B
- `docker images`: 680 B -> 143 B
- `docker network ls`: 205 B -> 205 B
- `docker system df`: 282 B -> 282 B
- Missing expected facts: Server

**`tkr` shell calls:**
- `docker info`: 1,552 B -> 1,535 B
- `docker info --format json`: 10,422 B -> 2,699 B
- `docker ps -a`: 71 B -> 66 B
- `docker images`: 680 B -> 255 B
- `docker network ls`: 205 B -> 181 B
- `docker system df`: 282 B -> 203 B
- Missing expected facts: Server

</details>

### Git History, Diff & Working Tree Inspection (5 commands) (`git_repo_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 18,768 (baseline) | 2 | 5 (0 / 0) | 2 | 0 / 0 / 0 | 232,534 B / 232,534 B (**0.0%**) | 2/2 |
| `rtk` | 17,595 (6.2%) | 2 | 5 (0 / 0) | 2 | 0 / 0 / 0 | 69,005 B / 232,534 B (**70.3%**) | 2/2 |
| `tkr` | 14,854 (20.9%) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 34,264 B / 232,534 B (**85.3%**) | 1/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `git -C /home/dev/projects/tokrim status`: 451 B -> 451 B
- `git -C /home/dev/projects/tokrim log -n 15`: 3,633 B -> 3,633 B
- `git -C /home/dev/projects/tokrim show 1ecda9e`: 94,130 B -> 94,130 B
- `git -C /home/dev/projects/tokrim diff HEAD~3..HEAD`: 133,122 B -> 133,122 B
- `git -C /home/dev/projects/tokrim branch -a`: 1,198 B -> 1,198 B

**`rtk` shell calls:**
- `git -C /home/dev/projects/tokrim status`: 451 B -> 275 B
- `git -C /home/dev/projects/tokrim log -n 15`: 3,633 B -> 1,456 B
- `git -C /home/dev/projects/tokrim show 1ecda9e`: 94,130 B -> 31,211 B
- `git -C /home/dev/projects/tokrim diff HEAD~3..HEAD`: 133,122 B -> 35,426 B
- `git -C /home/dev/projects/tokrim branch -a`: 1,198 B -> 637 B

**`tkr` shell calls:**
- `git -C /home/dev/projects/tokrim status`: 451 B -> 299 B
- `git -C /home/dev/projects/tokrim log -n 15`: 3,633 B -> 1,540 B
- `git -C /home/dev/projects/tokrim show 1ecda9e`: 94,130 B -> 11,161 B
- `git -C /home/dev/projects/tokrim diff HEAD~3..HEAD`: 133,122 B -> 20,656 B
- `git -C /home/dev/projects/tokrim branch -a`: 1,198 B -> 608 B
- Missing expected facts: tokrim

</details>

### Cargo Workspace Test & Lint Checks (3 commands) (`cargo_workspace_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 11,696 (baseline) | 2 | 3 (0 / 1) | 1 | 0 / 0 / 0 | 55,965 B / 55,965 B (**0.0%**) | 3/3 |
| `rtk` | 7,873 (32.7%) | 2 | 3 (0 / 1) | 1 | 0 / 0 / 0 | 44,399 B / 55,965 B (**20.7%**) | 3/3 |
| `tkr` | 3,338 (71.5%) | 2 | 3 (0 / 1) | 0 | 0 / 0 / 0 | 3,437 B / 55,965 B (**93.9%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `cargo test --manifest-path /home/dev/projects/tokrim/Cargo.toml --locked`: 11,577 B -> 11,577 B
- `cargo clippy --manifest-path /home/dev/projects/tokrim/Cargo.toml --all-targets --locked -- -D warnings`: 72 B -> 72 B
- `cargo fmt --manifest-path /home/dev/projects/tokrim/Cargo.toml --all -- --check`: 44,316 B -> 44,316 B _(exit 1)_

**`rtk` shell calls:**
- `cargo test --manifest-path /home/dev/projects/tokrim/Cargo.toml --locked`: 11,577 B -> 53 B
- `cargo clippy --manifest-path /home/dev/projects/tokrim/Cargo.toml --all-targets --locked -- -D warnings`: 72 B -> 30 B
- `cargo fmt --manifest-path /home/dev/projects/tokrim/Cargo.toml --all -- --check`: 44,316 B -> 44,316 B _(exit 1)_

**`tkr` shell calls:**
- `cargo test --manifest-path /home/dev/projects/tokrim/Cargo.toml --locked`: 11,577 B -> 398 B
- `cargo clippy --manifest-path /home/dev/projects/tokrim/Cargo.toml --all-targets --locked -- -D warnings`: 72 B -> 72 B
- `cargo fmt --manifest-path /home/dev/projects/tokrim/Cargo.toml --all -- --check`: 44,316 B -> 2,967 B _(exit 1)_

</details>

### Search & Filesystem Utilities (`rg`, `grep`, `find`, `ls`, `tree`, 5 commands) (`fs_search_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 13,327 (baseline) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 30,859 B / 30,859 B (**0.0%**) | 2/2 |
| `rtk` | 16,227 (-21.8%) | 6 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 7,308 B / 30,859 B (**76.3%**) | 2/2 |
| `tkr` | 13,804 (-3.6%) | 6 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 5,459 B / 30,859 B (**82.3%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `rg -n TargetTool src/`: 13,976 B -> 13,976 B
- `grep -rn TargetTool src/`: 13,976 B -> 13,976 B
- `find src -name '*.rs'`: 822 B -> 822 B
- `ls -la src/transformer`: 1,091 B -> 1,091 B
- `tree -L 2 src`: 994 B -> 994 B

**`rtk` shell calls:**
- `rg -n TargetTool src/`: 13,976 B -> 2,755 B
- `grep -rn TargetTool src/`: 13,976 B -> 2,755 B
- `find src -name '*.rs'`: 822 B -> 426 B
- `ls -la src/transformer`: 1,091 B -> 403 B
- `tree -L 2 src`: 994 B -> 969 B

**`tkr` shell calls:**
- `rg -n TargetTool src/`: 13,976 B -> 2,184 B
- `grep -rn TargetTool src/`: 13,976 B -> 2,186 B
- `find src -name '*.rs'`: 822 B -> 451 B
- `ls -la src/transformer`: 1,091 B -> 246 B
- `tree -L 2 src`: 994 B -> 392 B

</details>

### Forced .raw Recall & Fact-Check (local JSON payload) (`raw_recall_middle`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 21,413 (baseline) | 4 | 1 (0 / 0) | 1 | 1 / 1 / 0 | 35,887 B / 35,887 B (**0.0%**) | 3/3 |
| `rtk` | 21,566 (-0.7%) | 4 | 1 (0 / 0) | 1 | 1 / 1 / 0 | 35,888 B / 35,887 B (**-0.0%**) | 3/3 |
| `tkr` | 13,347 (37.7%) | 4 | 1 (0 / 0) | 0 | 1 / 1 / 0 | 12,681 B / 35,887 B (**64.7%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `curl -sL file:///tmp/tkr_recall_fixture.json`: 35,887 B -> 35,887 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`rtk` shell calls:**
- `curl -sL file:///tmp/tkr_recall_fixture.json`: 35,887 B -> 35,888 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`tkr` shell calls:**
- `curl -sL file:///tmp/tkr_recall_fixture.json`: 35,887 B -> 12,681 B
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
python3 scripts/bench/agent_eval.py --provider anthropic --model claude-3-5-haiku-latest
```

Optional flags: `--base-url <url>`, `--tool <gh|glab|kubectl|docker|curl_wget>`, `--only <task_id,...>`, `--resume`, `--tkr-bin <path>`, `--rtk-bin <path>`, `--report <path>`.
