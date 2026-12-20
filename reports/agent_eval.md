# Full AI Agent Benchmark (`raw` vs `rtk` vs `tkr`)

**Updated:** 2026-12-20  
**Model:** `gemini:gemini-3.1-flash-lite-preview` (Google AI Studio Gemini API, `temperature=0.0`)  
**Versions:** `tkr 1.3.0`, `rtk 1.3.0`  
**Size Limit Simulation:** outputs over `24,000` characters are cut off and saved to a temp file in all 3 modes (same as Claude Code and Antigravity).  
**Tasks Run:** 15 (0 skipped)  
**Back to:** [Full Benchmark Report](../REPORT.md) · [README](../README.md)

### Quick Summary

- **Total API tokens:** `tkr` used **128,925** tokens vs `raw` **180,509** (**28.6%** saved) and `rtk` **369,602** (**65.1%** fewer than `rtk`).
- **Reliability:** `tkr` had **15 failed** and **0 repeated** commands, compared to `rtk`'s **31 failed** and **9 repeated** commands.
- **Accuracy:** expected facts matched — `raw` 36/40, `rtk` 30/40, `tkr` 33/40.

---

## 1. Overall Totals (Real Gemini API Tokens)

| Mode | Total API Tokens (vs `raw`) | Turns | Commands | Repeated | Failed | Cut-off Outputs | Lookup Calls (grep / read / recall) | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 180,509 (baseline) | 32 | 69 | 0 | 15 | 13 | 1 / 1 / 0 | 1,761,165 B (0.0%) | 36/40 |
| `rtk` | 369,602 (**-104.8%**) | 57 | 85 | 9 | 31 | 12 | 1 / 1 / 1 | 1,571,992 B (10.7%) | 30/40 |
| `tkr` | 128,925 (**28.6%**) | 32 | 69 | 0 | 15 | 0 | 1 / 1 / 0 | 257,196 B (85.4%) | 33/40 |

---

## 2. What Happened in Each Mode

- **`raw`:** 15 commands exited non-zero; 13 outputs went over the 24,000-char limit and were cut off; the agent ran 1 `grep_file` and 1 `read_file` lookups.
- **`rtk`:** 31 commands exited non-zero; 12 outputs went over the 24,000-char limit and were cut off; the agent ran 1 `grep_file` and 1 `read_file` lookups.
- **`tkr`:** 15 commands exited non-zero; the agent ran 1 `grep_file` and 1 `read_file` lookups.

---

## 3. Task-by-Task Results

### GitHub PR, Checks, Diff, List & Repo (6 commands) (`gh_pr_workflow`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 18,288 (baseline) | 2 | 6 (0 / 0) | 2 | 0 / 0 / 0 | 61,857 B / 61,857 B (**0.0%**) | 2/2 |
| `rtk` | 36,520 (-99.7%) | 7 | 6 (0 / 0) | 1 | 0 / 0 / 0 | 33,523 B / 61,857 B (**45.8%**) | 2/2 |
| `tkr` | 13,450 (26.5%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 33,469 B / 61,857 B (**45.9%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `gh pr view 2356 -R asyncapi/generator --comments`: 6,608 B -> 6,608 B
- `gh pr checks 2356 -R asyncapi/generator`: 2,333 B -> 2,333 B
- `gh pr diff 2356 -R asyncapi/generator`: 958 B -> 958 B
- `gh pr list -R asyncapi/generator --limit 10`: 1,336 B -> 1,336 B
- `gh api repos/asyncapi/generator/pulls/2356`: 25,100 B -> 25,100 B
- `gh repo view asyncapi/generator`: 25,522 B -> 25,522 B

**`rtk` shell calls:**
- `gh pr view 2356 -R asyncapi/generator --comments`: 6,608 B -> 6,608 B
- `gh pr checks 2356 -R asyncapi/generator`: 2,333 B -> 86 B
- `gh pr diff 2356 -R asyncapi/generator`: 958 B -> 700 B
- `gh pr list -R asyncapi/generator --limit 10`: 1,336 B -> 851 B
- `gh api repos/asyncapi/generator/pulls/2356`: 25,100 B -> 25,100 B
- `gh repo view asyncapi/generator`: 25,522 B -> 178 B

**`tkr` shell calls:**
- `gh pr view 2356 -R asyncapi/generator --comments`: 6,608 B -> 4,572 B
- `gh pr checks 2356 -R asyncapi/generator`: 2,333 B -> 29 B
- `gh pr diff 2356 -R asyncapi/generator`: 958 B -> 958 B
- `gh pr list -R asyncapi/generator --limit 10`: 1,336 B -> 1,316 B
- `gh api repos/asyncapi/generator/pulls/2356`: 25,100 B -> 5,942 B
- `gh repo view asyncapi/generator`: 25,522 B -> 20,652 B

</details>

### GitHub Issue, Workflow, CI Log, API & Release (7 commands) (`gh_ci_api_release`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 16,569 (baseline) | 2 | 7 (0 / 0) | 1 | 0 / 0 / 0 | 249,255 B / 249,255 B (**0.0%**) | 2/3 |
| `rtk` | 16,257 (1.9%) | 2 | 7 (0 / 0) | 1 | 0 / 0 / 0 | 248,134 B / 249,255 B (**0.4%**) | 2/3 |
| `tkr` | 15,905 (4.0%) | 2 | 7 (0 / 0) | 0 | 0 / 0 / 0 | 32,419 B / 249,255 B (**87.0%**) | 2/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,303 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,341 B -> 1,341 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 861 B -> 861 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 233,466 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 5,485 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,976 B
- Missing expected facts: MIT

**`rtk` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,363 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,341 B -> 755 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 861 B -> 266 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 233,466 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 5,485 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,976 B
- Missing expected facts: MIT

**`tkr` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,293 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,341 B -> 1,321 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 861 B -> 861 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 20,655 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 1,514 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,952 B
- Missing expected facts: MIT

</details>

### HTTP Web Docs & JSON API Research (6 commands) (`curl_wget_web_api`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 44,834 (baseline) | 2 | 6 (0 / 0) | 6 | 0 / 0 / 0 | 1,075,652 B / 1,075,652 B (**0.0%**) | 3/3 |
| `rtk` | 153,890 (-243.2%) | 7 | 6 (0 / 0) | 6 | 0 / 0 / 0 | 1,075,641 B / 1,075,648 B (**0.0%**) | 3/3 |
| `tkr` | 35,579 (20.6%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 98,749 B / 1,075,648 B (**90.8%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,816 B -> 62,816 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 289,559 B
- `curl -sL https://github.com/asyncapi/generator`: 380,830 B -> 380,830 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 289,559 B

**`rtk` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,445 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,816 B -> 62,816 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 289,560 B
- `curl -sL https://github.com/asyncapi/generator`: 380,826 B -> 380,817 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 289,559 B

**`tkr` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 8,952 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,816 B -> 20,655 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 19,767 B
- `curl -sL https://github.com/asyncapi/generator`: 380,826 B -> 20,656 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 8,952 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 19,767 B

</details>

### GitLab CLI Public Project Inspection (6 commands) (`glab_public_repo`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,637 (baseline) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 12,069 B / 12,069 B (**0.0%**) | 3/3 |
| `rtk` | 78,616 (-1084.5%) | 16 | 21 (9 / 16) | 0 | 0 / 0 / 0 | 8,666 B / 38,300 B (**77.4%**) | 0/3 |
| `tkr` | 6,326 (4.7%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 11,361 B / 12,069 B (**5.9%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,487 B -> 4,487 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,476 B -> 1,476 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,281 B -> 2,281 B
- `glab release list -R gitlab-org/cli`: 1,158 B -> 1,158 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 970 B
- `glab api projects/gitlab-org%2Fcli/pipelines?per_page=5`: 1,697 B -> 1,697 B

**`rtk` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,487 B -> 4,518 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,476 B -> 850 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,281 B -> 0 B _(exit 1)_
- `glab release list -R gitlab-org/cli`: 1,158 B -> 631 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 970 B
- `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=5'`: 1,697 B -> 1,697 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,281 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output-format details`: 2,281 B -> 0 B _(exit 1)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,281 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output-format ids`: 50 B -> 0 B _(exit 1)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output-format urls`: 520 B -> 0 B _(exit 1)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output-format=details`: 2,281 B -> 0 B _(exit 1)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output-format details`: 2,281 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output-format=ids`: 50 B -> 0 B _(exit 1)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output-format=urls`: 520 B -> 0 B _(exit 1)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output-format=details`: 2,281 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output-format details`: 2,281 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output-format=details`: 2,281 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output-format=details`: 2,281 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output-format=details`: 2,281 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output-format=details`: 2,281 B -> 0 B _(exit 1, REPEATED)_
- Missing expected facts: 4797, main, public

**`tkr` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,487 B -> 4,475 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,476 B -> 1,454 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,281 B -> 2,281 B
- `glab release list -R gitlab-org/cli`: 1,158 B -> 769 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 745 B
- `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=5'`: 1,697 B -> 1,637 B

</details>

### Kubernetes Cluster Inspection (`kubectl`) (`kubectl_cluster_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 10,708 (baseline) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 39,782 B / 39,782 B (**0.0%**) | 0/0 |
| `rtk` | 10,445 (2.5%) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 38,752 B / 39,782 B (**2.6%**) | 0/0 |
| `tkr` | 9,249 (13.6%) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 20,890 B / 39,782 B (**47.5%**) | 0/0 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `kubectl get pods -A`: 1,040 B -> 1,040 B
- `kubectl get deployments -A -o json`: 17,943 B -> 17,943 B
- `kubectl describe node`: 4,985 B -> 4,985 B
- `kubectl get events -A`: 8,260 B -> 8,260 B
- `kubectl api-resources`: 7,554 B -> 7,554 B

**`rtk` shell calls:**
- `kubectl get pods -A`: 1,040 B -> 10 B
- `kubectl get deployments -A -o json`: 17,943 B -> 17,943 B
- `kubectl describe node`: 4,985 B -> 4,985 B
- `kubectl get events -A`: 8,260 B -> 8,260 B
- `kubectl api-resources`: 7,554 B -> 7,554 B

**`tkr` shell calls:**
- `kubectl get pods -A`: 1,040 B -> 694 B
- `kubectl get deployments -A -o json`: 17,943 B -> 5,477 B
- `kubectl describe node`: 4,985 B -> 3,917 B
- `kubectl get events -A`: 8,260 B -> 6,465 B
- `kubectl api-resources`: 7,554 B -> 4,337 B

</details>

### Docker Daemon & Container Runtime Inspection (6 commands) (`docker_runtime_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,142 (baseline) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 13,069 B / 13,069 B (**0.0%**) | 1/2 |
| `rtk` | 6,098 (0.7%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 12,589 B / 13,070 B (**3.7%**) | 1/2 |
| `tkr` | 3,747 (39.0%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 5,201 B / 13,070 B (**60.2%**) | 1/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `docker info`: 1,552 B -> 1,552 B
- `docker info --format json`: 10,421 B -> 10,421 B
- `docker ps -a`: 71 B -> 71 B
- `docker images`: 544 B -> 544 B
- `docker network ls`: 205 B -> 205 B
- `docker system df`: 276 B -> 276 B
- Missing expected facts: Server

**`rtk` shell calls:**
- `docker info`: 1,552 B -> 1,552 B
- `docker info --format json`: 10,422 B -> 10,422 B
- `docker ps -a`: 71 B -> 20 B
- `docker images`: 544 B -> 114 B
- `docker network ls`: 205 B -> 205 B
- `docker system df`: 276 B -> 276 B
- Missing expected facts: Server

**`tkr` shell calls:**
- `docker info`: 1,552 B -> 1,535 B
- `docker info --format json`: 10,422 B -> 2,594 B
- `docker ps -a`: 71 B -> 71 B
- `docker images`: 544 B -> 520 B
- `docker network ls`: 205 B -> 205 B
- `docker system df`: 276 B -> 276 B
- Missing expected facts: Server

</details>

### Git History, Diff & Working Tree Inspection (5 commands) (`git_repo_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 17,162 (baseline) | 2 | 5 (0 / 0) | 2 | 0 / 0 / 0 | 193,176 B / 193,176 B (**0.0%**) | 1/2 |
| `rtk` | 14,432 (15.9%) | 2 | 5 (0 / 0) | 2 | 0 / 0 / 0 | 61,175 B / 193,176 B (**68.3%**) | 1/2 |
| `tkr` | 13,880 (19.1%) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 34,460 B / 193,252 B (**82.2%**) | 1/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `git -C /home/dev/projects/dens status`: 572 B -> 572 B
- `git -C /home/dev/projects/dens log -n 15`: 3,318 B -> 3,318 B
- `git -C /home/dev/projects/dens show 1ecda9e`: 94,130 B -> 94,130 B
- `git -C /home/dev/projects/dens diff HEAD~3..HEAD`: 94,351 B -> 94,351 B
- `git -C /home/dev/projects/dens branch -a`: 805 B -> 805 B
- Missing expected facts: tokrim

**`rtk` shell calls:**
- `git -C /home/dev/projects/dens status`: 572 B -> 159 B
- `git -C /home/dev/projects/dens log -n 15`: 3,318 B -> 1,365 B
- `git -C /home/dev/projects/dens show 1ecda9e`: 94,130 B -> 31,211 B
- `git -C /home/dev/projects/dens diff HEAD~3..HEAD`: 94,351 B -> 28,082 B
- `git -C /home/dev/projects/dens branch -a`: 805 B -> 358 B
- Missing expected facts: tokrim

**`tkr` shell calls:**
- `git -C /home/dev/projects/dens status`: 648 B -> 383 B
- `git -C /home/dev/projects/dens log -n 15`: 3,318 B -> 1,426 B
- `git -C /home/dev/projects/dens show 1ecda9e`: 94,130 B -> 11,161 B
- `git -C /home/dev/projects/dens diff HEAD~3..HEAD`: 94,351 B -> 20,685 B
- `git -C /home/dev/projects/dens branch -a`: 805 B -> 805 B
- Missing expected facts: tokrim

</details>

### Pytest Pass & Failure Debugging (2 commands) (`pytest_suite_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 4,758 (baseline) | 2 | 2 (0 / 1) | 0 | 0 / 0 / 0 | 11,017 B / 11,017 B (**0.0%**) | 2/3 |
| `rtk` | 2,843 (40.2%) | 3 | 3 (0 / 1) | 0 | 0 / 0 / 1 | 426 B / 11,017 B (**96.1%**) | 2/3 |
| `tkr` | 1,874 (60.6%) | 2 | 2 (0 / 1) | 0 | 0 / 0 / 0 | 751 B / 11,017 B (**93.2%**) | 2/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `pytest -v /tmp/pytest-sample/test_pass.py`: 9,426 B -> 9,426 B
- `pytest -v /tmp/pytest-sample/test_fail.py`: 1,591 B -> 1,591 B _(exit 1)_
- Missing expected facts: 35 passed

**`rtk` shell calls:**
- `pytest -v /tmp/pytest-sample/test_pass.py`: 9,426 B -> 27 B
- `pytest -v /tmp/pytest-sample/test_fail.py`: 1,591 B -> 399 B _(exit 1)_
- `rtk recall 59deb02ba45634a0`: 987 B -> 987 B _(RECALL)_
- Missing expected facts: 35 passed

**`tkr` shell calls:**
- `pytest -v /tmp/pytest-sample/test_pass.py`: 9,426 B -> 311 B
- `pytest -v /tmp/pytest-sample/test_fail.py`: 1,591 B -> 440 B _(exit 1)_
- Missing expected facts: 35 passed

</details>

### Cargo Workspace Test & Lint Checks (3 commands) (`cargo_workspace_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 10,541 (baseline) | 2 | 3 (0 / 1) | 1 | 0 / 0 / 0 | 34,845 B / 34,845 B (**0.0%**) | 3/3 |
| `rtk` | 7,878 (25.3%) | 2 | 3 (0 / 1) | 1 | 0 / 0 / 0 | 28,652 B / 34,845 B (**17.8%**) | 0/3 |
| `tkr` | 2,747 (73.9%) | 2 | 3 (0 / 1) | 0 | 0 / 0 / 0 | 2,037 B / 34,911 B (**94.2%**) | 0/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `cargo test --manifest-path /home/dev/projects/dens/Cargo.toml --locked`: 6,274 B -> 6,274 B
- `cargo clippy --manifest-path /home/dev/projects/dens/Cargo.toml --all-targets --locked -- -D warnings`: 0 B -> 0 B
- `cargo fmt --manifest-path /home/dev/projects/dens/Cargo.toml --all -- --check`: 28,571 B -> 28,571 B _(exit 1)_

**`rtk` shell calls:**
- `cargo test --manifest-path /home/dev/projects/dens/Cargo.toml --locked`: 6,274 B -> 51 B
- `cargo clippy --manifest-path /home/dev/projects/dens/Cargo.toml --all-targets --locked -- -D warnings`: 0 B -> 30 B
- `cargo fmt --manifest-path /home/dev/projects/dens/Cargo.toml --all -- --check`: 28,571 B -> 28,571 B _(exit 1)_
- Missing expected facts: 20 passed, 24 passed, ok

**`tkr` shell calls:**
- `cargo test --manifest-path /home/dev/projects/dens/Cargo.toml --locked`: 6,340 B -> 204 B
- `cargo clippy --manifest-path /home/dev/projects/dens/Cargo.toml --all-targets --locked -- -D warnings`: 0 B -> 0 B
- `cargo fmt --manifest-path /home/dev/projects/dens/Cargo.toml --all -- --check`: 28,571 B -> 1,833 B _(exit 1)_
- Missing expected facts: 20 passed, 24 passed, ok

</details>

### JS/TS Test Runners (`bun test` & `node --test`, 4 commands) (`jstest_suite_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 4,049 (baseline) | 2 | 4 (0 / 2) | 0 | 0 / 0 / 0 | 2,909 B / 2,909 B (**0.0%**) | 3/3 |
| `rtk` | 3,340 (17.5%) | 2 | 4 (0 / 2) | 0 | 0 / 0 / 0 | 3,330 B / 2,908 B (**-14.5%**) | 3/3 |
| `tkr` | 2,601 (35.8%) | 2 | 4 (0 / 2) | 0 | 0 / 0 / 0 | 770 B / 2,913 B (**73.6%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `node --test /tmp/jstest-sample/pass.test.mjs`: 1,222 B -> 1,222 B
- `node --test /tmp/jstest-sample/fail.test.mjs`: 1,611 B -> 1,611 B _(exit 1)_
- `bun test /tmp/jstest-sample/bun_pass.test.js`: 28 B -> 28 B
- `bun test /tmp/jstest-sample/bun_fail.test.js`: 48 B -> 48 B _(exit 1)_

**`rtk` shell calls:**
- `node --test /tmp/jstest-sample/pass.test.mjs`: 1,223 B -> 1,227 B
- `node --test /tmp/jstest-sample/fail.test.mjs`: 1,609 B -> 1,611 B _(exit 1)_
- `bun test /tmp/jstest-sample/bun_pass.test.js`: 28 B -> 70 B
- `bun test /tmp/jstest-sample/bun_fail.test.js`: 48 B -> 422 B _(exit 1)_

**`tkr` shell calls:**
- `node --test /tmp/jstest-sample/pass.test.mjs`: 1,226 B -> 26 B
- `node --test /tmp/jstest-sample/fail.test.mjs`: 1,611 B -> 696 B _(exit 1)_
- `bun test /tmp/jstest-sample/bun_pass.test.js`: 28 B -> 28 B
- `bun test /tmp/jstest-sample/bun_fail.test.js`: 48 B -> 20 B _(exit 1)_

</details>

### JS/TS Diagnostics (`tsc`, `eslint`, `biome`, `prettier`, 4 commands) (`jsdiag_suite_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 8,626 (baseline) | 2 | 4 (0 / 4) | 0 | 0 / 0 / 0 | 18,587 B / 18,587 B (**0.0%**) | 3/3 |
| `rtk` | 8,753 (-1.5%) | 2 | 4 (0 / 4) | 0 | 0 / 0 / 0 | 18,663 B / 18,587 B (**-0.4%**) | 3/3 |
| `tkr` | 2,786 (67.7%) | 2 | 4 (0 / 4) | 0 | 0 / 0 / 0 | 1,359 B / 18,587 B (**92.7%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `tsc --noEmit`: 8,396 B -> 8,396 B _(exit 2)_
- `eslint src/noisy.js`: 10,168 B -> 10,168 B _(exit 1)_
- `biome check src/noisy2.js`: 0 B -> 0 B _(exit 1)_
- `prettier --check src/`: 23 B -> 23 B _(exit 1)_

**`rtk` shell calls:**
- `tsc --noEmit`: 8,396 B -> 8,472 B _(exit 2)_
- `eslint src/noisy.js`: 10,168 B -> 10,168 B _(exit 1)_
- `biome check src/noisy2.js`: 0 B -> 0 B _(exit 1)_
- `prettier --check src/`: 23 B -> 23 B _(exit 1)_

**`tkr` shell calls:**
- `tsc --noEmit`: 8,396 B -> 648 B _(exit 2)_
- `eslint src/noisy.js`: 10,168 B -> 711 B _(exit 1)_
- `biome check src/noisy2.js`: 0 B -> 0 B _(exit 1)_
- `prettier --check src/`: 23 B -> 0 B _(exit 1)_

</details>

### JS/TS Runners, Package Ops & Bundlers (`npm`, `vite`, `esbuild`, 5 commands) (`jspkg_suite_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 3,097 (baseline) | 2 | 5 (0 / 1) | 0 | 0 / 0 / 0 | 1,450 B / 1,450 B (**0.0%**) | 3/3 |
| `rtk` | 3,259 (-5.2%) | 2 | 5 (0 / 1) | 0 | 0 / 0 / 0 | 1,881 B / 1,452 B (**-29.5%**) | 3/3 |
| `tkr` | 2,295 (25.9%) | 2 | 5 (0 / 1) | 0 | 0 / 0 / 0 | 378 B / 1,452 B (**74.0%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `npm test`: 668 B -> 668 B
- `npm install --dry-run`: 87 B -> 87 B
- `vite build`: 695 B -> 695 B
- `esbuild src/main.ts --bundle --splitting --format=esm --outdir=dist-esbuild`: 0 B -> 0 B
- `esbuild src/broken.ts --bundle --outdir=dist-err`: 0 B -> 0 B _(exit 1)_

**`rtk` shell calls:**
- `npm test`: 669 B -> 637 B
- `npm install --dry-run`: 87 B -> 548 B
- `vite build`: 696 B -> 696 B
- `esbuild src/main.ts --bundle --splitting --format=esm --outdir=dist-esbuild`: 0 B -> 0 B
- `esbuild src/broken.ts --bundle --outdir=dist-err`: 0 B -> 0 B _(exit 1)_

**`tkr` shell calls:**
- `npm test`: 669 B -> 86 B
- `npm install --dry-run`: 87 B -> 20 B
- `vite build`: 696 B -> 272 B
- `esbuild src/main.ts --bundle --splitting --format=esm --outdir=dist-esbuild`: 0 B -> 0 B
- `esbuild src/broken.ts --bundle --outdir=dist-err`: 0 B -> 0 B _(exit 1)_

</details>

### Go Tooling (`go test`, `go vet`, `go build`, 5 commands) (`go_suite_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 3,406 (baseline) | 2 | 5 (0 / 4) | 0 | 0 / 0 / 0 | 3,931 B / 3,931 B (**0.0%**) | 3/3 |
| `rtk` | 2,096 (38.5%) | 2 | 5 (0 / 4) | 0 | 0 / 0 / 0 | 1,032 B / 3,931 B (**73.7%**) | 3/3 |
| `tkr` | 2,107 (38.1%) | 2 | 5 (0 / 4) | 0 | 0 / 0 / 0 | 470 B / 3,931 B (**88.0%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `go test -v ./passpkg/...`: 3,220 B -> 3,220 B
- `go test -v ./failpkg/...`: 303 B -> 303 B _(exit 1)_
- `go test ./...`: 408 B -> 408 B _(exit 1)_
- `go vet ./vetpkg/...`: 0 B -> 0 B _(exit 1)_
- `go build ./builderr/...`: 0 B -> 0 B _(exit 1)_

**`rtk` shell calls:**
- `go test -v ./passpkg/...`: 3,220 B -> 33 B
- `go test -v ./failpkg/...`: 303 B -> 272 B _(exit 1)_
- `go test ./...`: 408 B -> 515 B _(exit 1)_
- `go vet ./vetpkg/...`: 0 B -> 86 B _(exit 1)_
- `go build ./builderr/...`: 0 B -> 126 B _(exit 1)_

**`tkr` shell calls:**
- `go test -v ./passpkg/...`: 3,220 B -> 24 B
- `go test -v ./failpkg/...`: 303 B -> 189 B _(exit 1)_
- `go test ./...`: 408 B -> 257 B _(exit 1)_
- `go vet ./vetpkg/...`: 0 B -> 0 B _(exit 1)_
- `go build ./builderr/...`: 0 B -> 0 B _(exit 1)_

</details>

### Python Lint & Env (`ruff`, `pip`, `uv`, 4 commands) (`pytool_suite_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 4,279 (baseline) | 2 | 4 (0 / 2) | 0 | 0 / 0 / 0 | 7,679 B / 7,679 B (**0.0%**) | 4/4 |
| `rtk` | 3,600 (15.9%) | 2 | 4 (0 / 2) | 0 | 0 / 0 / 0 | 3,640 B / 7,679 B (**52.6%**) | 4/4 |
| `tkr` | 3,024 (29.3%) | 2 | 4 (0 / 2) | 0 | 0 / 0 / 0 | 2,305 B / 7,679 B (**70.0%**) | 4/4 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `ruff check .`: 3,989 B -> 3,989 B _(exit 1)_
- `ruff format --check .`: 370 B -> 370 B _(exit 1)_
- `pip list`: 3,320 B -> 3,320 B
- `uv pip install --python /tmp/py-bench/.venv/bin/python --dry-run ruff`: 0 B -> 0 B

**`rtk` shell calls:**
- `ruff check .`: 3,989 B -> 1,087 B _(exit 1)_
- `ruff format --check .`: 370 B -> 370 B _(exit 1)_
- `pip list`: 3,320 B -> 2,183 B
- `uv pip install --python /tmp/py-bench/.venv/bin/python --dry-run ruff`: 0 B -> 0 B

**`tkr` shell calls:**
- `ruff check .`: 3,989 B -> 503 B _(exit 1)_
- `ruff format --check .`: 370 B -> 40 B _(exit 1)_
- `pip list`: 3,320 B -> 1,762 B
- `uv pip install --python /tmp/py-bench/.venv/bin/python --dry-run ruff`: 0 B -> 0 B

</details>

### Forced .raw Recall & Fact-Check (local JSON payload) (`raw_recall_middle`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 21,413 (baseline) | 4 | 1 (0 / 0) | 1 | 1 / 1 / 0 | 35,887 B / 35,887 B (**0.0%**) | 3/3 |
| `rtk` | 21,575 (-0.8%) | 4 | 1 (0 / 0) | 1 | 1 / 1 / 0 | 35,888 B / 35,887 B (**-0.0%**) | 3/3 |
| `tkr` | 13,355 (37.6%) | 4 | 1 (0 / 0) | 0 | 1 / 1 / 0 | 12,577 B / 35,887 B (**65.0%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `curl -sL file:///tmp/tkr_recall_fixture.json`: 35,887 B -> 35,887 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`rtk` shell calls:**
- `curl -sL file:///tmp/tkr_recall_fixture.json`: 35,887 B -> 35,888 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

**`tkr` shell calls:**
- `curl -sL file:///tmp/tkr_recall_fixture.json`: 35,887 B -> 12,577 B
- Recovery calls: 1 `grep_file`, 1 `read_file`

</details>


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
