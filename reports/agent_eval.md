# Full AI Agent Benchmark (`raw` vs `rtk` vs `tkr`)

**Updated:** 2026-12-24  
**Model:** `gemini:gemini-3.1-flash-lite-preview` (Google AI Studio Gemini API, `temperature=0.0`)  
**Versions:** `tkr 1.24.0`, `rtk 1.4.0`  
**Size Limit Simulation:** outputs over `24,000` characters are cut off and saved to a temp file in all 3 modes (same as Claude Code and Antigravity).  
**Tasks Run:** 10 (14 skipped)  
**Back to:** [Full Benchmark Report](../REPORT.md) · [README](../README.md)

### Quick Summary

- **Total API tokens:** `tkr` used **111,592** tokens vs `raw` **177,885** (**37.3%** saved) and `rtk` **307,229** (**63.7%** fewer than `rtk`).
- **Reliability:** `tkr` had **1 failed** and **1 repeated** commands, compared to `rtk`'s **5 failed** and **3 repeated** commands.
- **Accuracy:** expected facts matched — `raw` 23/25, `rtk` 22/25, `tkr` 22/25.

---

## 1. Overall Totals (Real Gemini API Tokens)

| Mode | Total API Tokens (vs `raw`) | Turns | Commands | Repeated | Failed | Cut-off Outputs | Lookup Calls (grep / read / recall) | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 177,885 (baseline) | 23 | 47 | 1 | 1 | 13 | 1 / 1 / 0 | 1,825,139 B (0.0%) | 23/25 |
| `rtk` | 307,229 (**-72.7%**) | 42 | 52 | 3 | 5 | 11 | 1 / 1 / 0 | 1,586,692 B (13.1%) | 22/25 |
| `tkr` | 111,592 (**37.3%**) | 25 | 47 | 1 | 1 | 0 | 0 / 0 / 0 | 231,015 B (87.3%) | 22/25 |

---

## 2. What Happened in Each Mode

- **`raw`:** 1 commands exited non-zero; 13 outputs went over the 24,000-char limit and were cut off; the agent ran 1 `grep_file` and 1 `read_file` lookups.
- **`rtk`:** 5 commands exited non-zero; 11 outputs went over the 24,000-char limit and were cut off; the agent ran 1 `grep_file` and 1 `read_file` lookups.
- **`tkr`:** 1 commands exited non-zero.

---

## 3. Task-by-Task Results

### GitHub PR, Checks, Diff, List & Repo (6 commands) (`gh_pr_workflow`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 18,289 (baseline) | 2 | 6 (0 / 0) | 2 | 0 / 0 / 0 | 61,857 B / 61,857 B (**0.0%**) | 2/2 |
| `rtk` | 36,514 (-99.7%) | 7 | 6 (0 / 0) | 1 | 0 / 0 / 0 | 33,515 B / 61,857 B (**45.8%**) | 2/2 |
| `tkr` | 13,221 (27.7%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 32,897 B / 61,857 B (**46.8%**) | 2/2 |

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
- `gh pr view 2356 -R asyncapi/generator --comments`: 6,608 B -> 4,569 B
- `gh pr checks 2356 -R asyncapi/generator`: 2,333 B -> 29 B
- `gh pr diff 2356 -R asyncapi/generator`: 958 B -> 958 B
- `gh pr list -R asyncapi/generator --limit 10`: 1,338 B -> 1,198 B
- `gh api repos/asyncapi/generator/pulls/2356`: 25,098 B -> 5,494 B
- `gh repo view asyncapi/generator`: 25,522 B -> 20,649 B

</details>

### GitHub Issue, Workflow, CI Log, API & Release (7 commands) (`gh_ci_api_release`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 16,617 (baseline) | 2 | 7 (0 / 0) | 1 | 0 / 0 / 0 | 249,351 B / 249,351 B (**0.0%**) | 2/3 |
| `rtk` | 16,266 (2.1%) | 2 | 7 (0 / 0) | 1 | 0 / 0 / 0 | 248,142 B / 249,351 B (**0.5%**) | 2/3 |
| `tkr` | 14,920 (10.2%) | 2 | 7 (0 / 0) | 0 | 0 / 0 / 0 | 30,592 B / 249,351 B (**87.7%**) | 2/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,303 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,527 B -> 1,527 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 771 B -> 771 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 233,466 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 5,485 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,976 B
- Missing expected facts: MIT

**`rtk` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,363 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,527 B -> 767 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 771 B -> 262 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 233,466 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 5,485 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,976 B
- Missing expected facts: MIT

**`tkr` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,185 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,527 B -> 1,387 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 771 B -> 721 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 20,652 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 1,404 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 1,420 B
- Missing expected facts: MIT

</details>

### HTTP Web Docs & JSON API Research (6 commands) (`curl_wget_web_api`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 44,713 (baseline) | 2 | 6 (0 / 0) | 6 | 0 / 0 / 0 | 1,118,416 B / 1,118,416 B (**0.0%**) | 3/3 |
| `rtk` | 153,528 (-243.4%) | 7 | 6 (0 / 0) | 6 | 0 / 0 / 0 | 1,118,410 B / 1,118,417 B (**0.0%**) | 3/3 |
| `tkr` | 36,066 (19.3%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 97,105 B / 1,118,417 B (**91.3%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,816 B -> 62,816 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 311,142 B
- `curl -sL https://github.com/asyncapi/generator`: 380,428 B -> 380,428 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 311,142 B

**`rtk` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,445 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,816 B -> 62,816 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 311,143 B
- `curl -sL https://github.com/asyncapi/generator`: 380,429 B -> 380,420 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 311,142 B

**`tkr` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 8,873 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,816 B -> 20,652 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 19,027 B
- `curl -sL https://github.com/asyncapi/generator`: 380,429 B -> 20,653 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 8,873 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 311,142 B -> 19,027 B

</details>

### GitLab CLI Public Project Inspection (6 commands) (`glab_public_repo`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,681 (baseline) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 12,164 B / 12,164 B (**0.0%**) | 3/3 |
| `rtk` | 29,841 (-346.7%) | 7 | 11 (2 / 4) | 0 | 0 / 0 / 0 | 10,426 B / 16,288 B (**36.0%**) | 3/3 |
| `tkr` | 6,328 (5.3%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 11,175 B / 12,164 B (**8.1%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,489 B -> 4,489 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,359 B -> 1,359 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,487 B -> 2,487 B
- `glab release list -R gitlab-org/cli`: 1,156 B -> 1,156 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 970 B
- `glab api projects/gitlab-org%2Fcli/pipelines?per_page=5`: 1,703 B -> 1,703 B

**`rtk` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,489 B -> 4,518 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,359 B -> 922 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,487 B -> 178 B _(exit 1)_
- `glab release list -R gitlab-org/cli`: 1,156 B -> 629 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 970 B
- `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=5'`: 1,703 B -> 1,703 B
- `glab issue list -R gitlab-org/cli --per-page 10 --output-format ids`: 50 B -> 178 B _(exit 1)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,487 B -> 178 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10 -F ids`: 50 B -> 50 B
- `glab mr list -R gitlab-org/cli --per-page 10 -F ids`: 178 B -> 178 B _(exit 1)_
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,359 B -> 922 B _(REPEATED)_

**`tkr` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,489 B -> 4,477 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,359 B -> 1,337 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,487 B -> 2,451 B
- `glab release list -R gitlab-org/cli`: 1,156 B -> 635 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 632 B
- `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=5'`: 1,703 B -> 1,643 B

</details>

### Docker Daemon & Container Runtime Inspection (6 commands) (`docker_runtime_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,193 (baseline) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 13,214 B / 13,214 B (**0.0%**) | 1/2 |
| `rtk` | 6,114 (1.3%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 12,626 B / 13,214 B (**4.4%**) | 1/2 |
| `tkr` | 3,521 (43.1%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 4,323 B / 13,214 B (**67.3%**) | 1/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `docker info`: 1,553 B -> 1,553 B
- `docker info --format json`: 10,423 B -> 10,423 B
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
- `docker ps -a`: 71 B -> 13 B
- `docker images`: 680 B -> 166 B
- `docker network ls`: 205 B -> 181 B
- `docker system df`: 282 B -> 203 B
- Missing expected facts: Server

</details>

### Git History, Diff & Working Tree Inspection (5 commands) (`git_repo_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 18,401 (baseline) | 2 | 5 (0 / 0) | 2 | 0 / 0 / 0 | 184,188 B / 184,188 B (**0.0%**) | 2/2 |
| `rtk` | 16,798 (8.7%) | 2 | 5 (0 / 0) | 1 | 0 / 0 / 0 | 51,223 B / 184,133 B (**72.2%**) | 2/2 |
| `tkr` | 10,562 (42.6%) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 24,383 B / 184,133 B (**86.8%**) | 1/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `git -C /home/dev/projects/tokrim status`: 1,384 B -> 1,384 B
- `git -C /home/dev/projects/tokrim log -n 15`: 3,302 B -> 3,302 B
- `git -C /home/dev/projects/tokrim show 1ecda9e`: 94,130 B -> 94,130 B
- `git -C /home/dev/projects/tokrim diff HEAD~3..HEAD`: 85,227 B -> 85,227 B
- `git -C /home/dev/projects/tokrim branch -a`: 145 B -> 145 B

**`rtk` shell calls:**
- `git -C /home/dev/projects/tokrim status`: 1,329 B -> 758 B
- `git -C /home/dev/projects/tokrim log -n 15`: 3,302 B -> 1,436 B
- `git -C /home/dev/projects/tokrim show 1ecda9e`: 94,130 B -> 31,211 B
- `git -C /home/dev/projects/tokrim diff HEAD~3..HEAD`: 85,227 B -> 17,779 B
- `git -C /home/dev/projects/tokrim branch -a`: 145 B -> 39 B

**`tkr` shell calls:**
- `git -C /home/dev/projects/tokrim status`: 1,329 B -> 785 B
- `git -C /home/dev/projects/tokrim log -n 15`: 3,302 B -> 1,428 B
- `git -C /home/dev/projects/tokrim show 1ecda9e`: 94,130 B -> 11,158 B
- `git -C /home/dev/projects/tokrim diff HEAD~3..HEAD`: 85,227 B -> 10,955 B
- `git -C /home/dev/projects/tokrim branch -a`: 145 B -> 57 B
- Missing expected facts: tokrim

</details>

### Cargo Workspace Test & Lint Checks (3 commands) (`cargo_workspace_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 13,588 (baseline) | 2 | 3 (0 / 1) | 1 | 0 / 0 / 0 | 84,485 B / 84,485 B (**0.0%**) | 3/3 |
| `rtk` | 8,027 (40.9%) | 2 | 3 (0 / 1) | 1 | 0 / 0 / 0 | 68,733 B / 84,485 B (**18.6%**) | 3/3 |
| `tkr` | 3,874 (71.5%) | 2 | 3 (0 / 1) | 0 | 0 / 0 / 0 | 4,220 B / 84,485 B (**95.0%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `cargo test --manifest-path /home/dev/projects/tokrim/Cargo.toml --locked`: 15,763 B -> 15,763 B
- `cargo clippy --manifest-path /home/dev/projects/tokrim/Cargo.toml --all-targets --locked -- -D warnings`: 72 B -> 72 B
- `cargo fmt --manifest-path /home/dev/projects/tokrim/Cargo.toml --all -- --check`: 68,650 B -> 68,650 B _(exit 1)_

**`rtk` shell calls:**
- `cargo test --manifest-path /home/dev/projects/tokrim/Cargo.toml --locked`: 15,763 B -> 53 B
- `cargo clippy --manifest-path /home/dev/projects/tokrim/Cargo.toml --all-targets --locked -- -D warnings`: 72 B -> 30 B
- `cargo fmt --manifest-path /home/dev/projects/tokrim/Cargo.toml --all -- --check`: 68,650 B -> 68,650 B _(exit 1)_

**`tkr` shell calls:**
- `cargo test --manifest-path /home/dev/projects/tokrim/Cargo.toml --locked`: 15,763 B -> 170 B
- `cargo clippy --manifest-path /home/dev/projects/tokrim/Cargo.toml --all-targets --locked -- -D warnings`: 72 B -> 11 B
- `cargo fmt --manifest-path /home/dev/projects/tokrim/Cargo.toml --all -- --check`: 68,650 B -> 4,039 B _(exit 1)_

</details>

### Search & Filesystem Utilities (`rg`, `grep`, `find`, `ls`, `tree`, 5 commands) (`fs_search_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 14,646 (baseline) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 34,803 B / 34,803 B (**0.0%**) | 2/2 |
| `rtk` | 16,667 (-13.8%) | 6 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 7,623 B / 34,803 B (**78.1%**) | 2/2 |
| `tkr` | 13,964 (4.7%) | 6 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 5,504 B / 34,803 B (**84.2%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `rg -n TargetTool src/`: 15,655 B -> 15,655 B
- `grep -rn TargetTool src/`: 15,655 B -> 15,655 B
- `find src -name '*.rs'`: 1,031 B -> 1,031 B
- `ls -la src/transformer`: 1,142 B -> 1,142 B
- `tree -L 2 src`: 1,320 B -> 1,320 B

**`rtk` shell calls:**
- `rg -n TargetTool src/`: 15,655 B -> 2,665 B
- `grep -rn TargetTool src/`: 15,655 B -> 2,665 B
- `find src -name '*.rs'`: 1,031 B -> 573 B
- `ls -la src/transformer`: 1,142 B -> 425 B
- `tree -L 2 src`: 1,320 B -> 1,295 B

**`tkr` shell calls:**
- `rg -n TargetTool src/`: 15,655 B -> 2,056 B
- `grep -rn TargetTool src/`: 15,655 B -> 2,058 B
- `find src -name '*.rs'`: 1,031 B -> 597 B
- `ls -la src/transformer`: 1,142 B -> 261 B
- `tree -L 2 src`: 1,320 B -> 532 B

</details>

### Repeat-Run Session Dedup Loop (`cargo test --locked` twice) (`dedup_repeat_loop`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 17,341 (baseline) | 3 | 2 (1 / 0) | 0 | 0 / 0 / 0 | 30,774 B / 30,774 B (**0.0%**) | 2/2 |
| `rtk` | 1,899 (89.0%) | 3 | 2 (1 / 0) | 0 | 0 / 0 / 0 | 106 B / 30,774 B (**99.7%**) | 1/2 |
| `tkr` | 2,213 (87.2%) | 3 | 2 (1 / 0) | 0 | 0 / 0 / 0 | 294 B / 30,774 B (**99.0%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `cargo test --locked`: 15,387 B -> 15,387 B
- `cargo test --locked`: 15,387 B -> 15,387 B _(REPEATED)_

**`rtk` shell calls:**
- `cargo test --locked`: 15,387 B -> 53 B
- `cargo test --locked`: 15,387 B -> 53 B _(REPEATED)_
- Missing expected facts: 0 failed

**`tkr` shell calls:**
- `cargo test --locked`: 15,387 B -> 147 B
- `cargo test --locked`: 15,387 B -> 147 B _(REPEATED)_

</details>

### Forced .raw Recall & Fact-Check (local JSON payload) (`raw_recall_middle`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 21,416 (baseline) | 4 | 1 (0 / 0) | 1 | 1 / 1 / 0 | 35,887 B / 35,887 B (**0.0%**) | 3/3 |
| `rtk` | 21,575 (-0.7%) | 4 | 1 (0 / 0) | 1 | 1 / 1 / 0 | 35,888 B / 35,887 B (**-0.0%**) | 3/3 |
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
