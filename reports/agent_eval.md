# Full AI Agent Benchmark (`raw` vs `rtk` vs `tkr`)

**Updated:** 2026-12-21  
**Model:** `gemini:gemini-3.1-flash-lite-preview` (Google AI Studio Gemini API, `temperature=0.0`)  
**Versions:** `tkr 1.5.1`, `rtk 1.3.0`  
**Size Limit Simulation:** outputs over `24,000` characters are cut off and saved to a temp file in all 3 modes (same as Claude Code and Antigravity).  
**Tasks Run:** 16 (0 skipped)  
**Back to:** [Full Benchmark Report](../REPORT.md) · [README](../README.md)

### Quick Summary

- **Total API tokens:** `tkr` used **176,106** tokens vs `raw` **332,179** (**47.0%** saved) and `rtk` **385,186** (**54.3%** fewer than `rtk`).
- **Reliability:** `tkr` had **21 failed** and **1 repeated** commands, compared to `rtk`'s **35 failed** and **14 repeated** commands.
- **Accuracy:** expected facts matched — `raw` 36/43, `rtk` 35/43, `tkr` 38/43.

---

## 1. Overall Totals (Real Gemini API Tokens)

| Mode | Total API Tokens (vs `raw`) | Turns | Commands | Repeated | Failed | Cut-off Outputs | Lookup Calls (grep / read / recall) | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 332,179 (baseline) | 49 | 89 | 5 | 21 | 14 | 1 / 1 / 0 | 1,906,460 B (0.0%) | 36/43 |
| `rtk` | 385,186 (**-16.0%**) | 63 | 90 | 14 | 35 | 12 | 1 / 1 / 1 | 1,587,394 B (16.7%) | 35/43 |
| `tkr` | 176,106 (**47.0%**) | 43 | 82 | 1 | 21 | 0 | 1 / 2 / 0 | 254,408 B (86.7%) | 38/43 |

---

## 2. What Happened in Each Mode

- **`raw`:** 21 commands exited non-zero; 14 outputs went over the 24,000-char limit and were cut off; 10 commands used pipes or `--jq` directly; the agent ran 1 `grep_file` and 1 `read_file` lookups.
- **`rtk`:** 35 commands exited non-zero; 12 outputs went over the 24,000-char limit and were cut off; the agent ran 1 `grep_file` and 1 `read_file` lookups.
- **`tkr`:** 21 commands exited non-zero; 2 file redirects (`>`) skipped compaction; 5 commands used pipes or `--jq` directly; the agent ran 1 `grep_file` and 2 `read_file` lookups.

---

## 3. Task-by-Task Results

### GitHub PR, Checks, Diff, List & Repo (6 commands) (`gh_pr_workflow`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 18,292 (baseline) | 2 | 6 (0 / 0) | 2 | 0 / 0 / 0 | 61,838 B / 61,838 B (**0.0%**) | 2/2 |
| `rtk` | 36,499 (-99.5%) | 7 | 6 (0 / 0) | 1 | 0 / 0 / 0 | 33,507 B / 61,838 B (**45.8%**) | 2/2 |
| `tkr` | 13,446 (26.5%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 33,450 B / 61,838 B (**45.9%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `gh pr view 2356 -R asyncapi/generator --comments`: 6,608 B -> 6,608 B
- `gh pr checks 2356 -R asyncapi/generator`: 2,333 B -> 2,333 B
- `gh pr diff 2356 -R asyncapi/generator`: 958 B -> 958 B
- `gh pr list -R asyncapi/generator --limit 10`: 1,317 B -> 1,317 B
- `gh api repos/asyncapi/generator/pulls/2356`: 25,100 B -> 25,100 B
- `gh repo view asyncapi/generator`: 25,522 B -> 25,522 B

**`rtk` shell calls:**
- `gh pr view 2356 -R asyncapi/generator --comments`: 6,608 B -> 6,608 B
- `gh pr checks 2356 -R asyncapi/generator`: 2,333 B -> 86 B
- `gh pr diff 2356 -R asyncapi/generator`: 958 B -> 700 B
- `gh pr list -R asyncapi/generator --limit 10`: 1,317 B -> 835 B
- `gh api repos/asyncapi/generator/pulls/2356`: 25,100 B -> 25,100 B
- `gh repo view asyncapi/generator`: 25,522 B -> 178 B

**`tkr` shell calls:**
- `gh pr view 2356 -R asyncapi/generator --comments`: 6,608 B -> 4,572 B
- `gh pr checks 2356 -R asyncapi/generator`: 2,333 B -> 29 B
- `gh pr diff 2356 -R asyncapi/generator`: 958 B -> 958 B
- `gh pr list -R asyncapi/generator --limit 10`: 1,317 B -> 1,297 B
- `gh api repos/asyncapi/generator/pulls/2356`: 25,100 B -> 5,942 B
- `gh repo view asyncapi/generator`: 25,522 B -> 20,652 B

</details>

### GitHub Issue, Workflow, CI Log, API & Release (7 commands) (`gh_ci_api_release`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 16,599 (baseline) | 2 | 7 (0 / 0) | 1 | 0 / 0 / 0 | 249,217 B / 249,217 B (**0.0%**) | 2/3 |
| `rtk` | 16,249 (2.1%) | 2 | 7 (0 / 0) | 1 | 0 / 0 / 0 | 248,140 B / 249,217 B (**0.4%**) | 2/3 |
| `tkr` | 15,946 (3.9%) | 2 | 7 (0 / 0) | 0 | 0 / 0 / 0 | 32,381 B / 249,217 B (**87.0%**) | 2/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,303 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,397 B -> 1,397 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 767 B -> 767 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 233,466 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 5,485 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,976 B
- Missing expected facts: MIT

**`rtk` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,363 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,397 B -> 761 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 767 B -> 266 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 233,466 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 5,485 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,976 B
- Missing expected facts: MIT

**`tkr` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,293 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,397 B -> 1,377 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 767 B -> 767 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 20,655 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 1,514 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,952 B
- Missing expected facts: MIT

</details>

### HTTP Web Docs & JSON API Research (6 commands) (`curl_wget_web_api`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 44,825 (baseline) | 2 | 6 (0 / 0) | 6 | 0 / 0 / 0 | 1,075,648 B / 1,075,648 B (**0.0%**) | 3/3 |
| `rtk` | 154,026 (-243.6%) | 7 | 6 (0 / 0) | 6 | 0 / 0 / 0 | 1,075,639 B / 1,075,646 B (**0.0%**) | 3/3 |
| `tkr` | 35,644 (20.5%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 98,749 B / 1,075,648 B (**90.8%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,816 B -> 62,816 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 289,559 B
- `curl -sL https://github.com/asyncapi/generator`: 380,826 B -> 380,826 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 289,559 B

**`rtk` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,445 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,816 B -> 62,816 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 289,560 B
- `curl -sL https://github.com/asyncapi/generator`: 380,824 B -> 380,815 B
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
| `raw` | 6,614 (baseline) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 12,067 B / 12,067 B (**0.0%**) | 3/3 |
| `rtk` | 78,137 (-1081.4%) | 16 | 21 (13 / 16) | 0 | 0 / 0 / 0 | 8,666 B / 44,023 B (**80.3%**) | 0/3 |
| `tkr` | 6,325 (4.4%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 11,359 B / 12,067 B (**5.9%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,487 B -> 4,487 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,476 B -> 1,476 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,279 B -> 2,279 B
- `glab release list -R gitlab-org/cli`: 1,158 B -> 1,158 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 970 B
- `glab api projects/gitlab-org%2Fcli/pipelines?per_page=5`: 1,697 B -> 1,697 B

**`rtk` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,487 B -> 4,518 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,476 B -> 850 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,279 B -> 0 B _(exit 1)_
- `glab release list -R gitlab-org/cli`: 1,158 B -> 631 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 970 B
- `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=5'`: 1,697 B -> 1,697 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,279 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,279 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,279 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,279 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output-format details`: 2,279 B -> 0 B _(exit 1)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,279 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10 --output-format ids`: 50 B -> 0 B _(exit 1)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,279 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,279 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,279 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,279 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,279 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,279 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,279 B -> 0 B _(exit 1, REPEATED)_
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,279 B -> 0 B _(exit 1, REPEATED)_
- Missing expected facts: 4797, main, public

**`tkr` shell calls:**
- `glab mr view 4797 -R gitlab-org/cli`: 4,487 B -> 4,475 B
- `glab mr list -R gitlab-org/cli --per-page 10`: 1,476 B -> 1,454 B
- `glab issue list -R gitlab-org/cli --per-page 10`: 2,279 B -> 2,279 B
- `glab release list -R gitlab-org/cli`: 1,158 B -> 769 B
- `glab api projects/gitlab-org%2Fcli`: 970 B -> 745 B
- `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=5'`: 1,697 B -> 1,637 B

</details>

### Kubernetes Cluster Inspection (`kubectl`) (`kubectl_cluster_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 12,417 (baseline) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 47,726 B / 47,726 B (**0.0%**) | 0/0 |
| `rtk` | 12,396 (0.2%) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 47,013 B / 48,178 B (**2.4%**) | 0/0 |
| `tkr` | 10,858 (12.6%) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 25,748 B / 48,178 B (**46.6%**) | 0/0 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `kubectl get pods -A`: 1,287 B -> 1,287 B
- `kubectl get deployments -A -o json`: 21,226 B -> 21,226 B
- `kubectl describe node`: 5,189 B -> 5,189 B
- `kubectl get events -A`: 12,470 B -> 12,470 B
- `kubectl api-resources`: 7,554 B -> 7,554 B

**`rtk` shell calls:**
- `kubectl get pods -A`: 1,177 B -> 12 B
- `kubectl get deployments -A -o json`: 21,265 B -> 21,265 B
- `kubectl describe node`: 5,189 B -> 5,189 B
- `kubectl get events -A`: 12,993 B -> 12,993 B
- `kubectl api-resources`: 7,554 B -> 7,554 B

**`tkr` shell calls:**
- `kubectl get pods -A`: 1,177 B -> 763 B
- `kubectl get deployments -A -o json`: 21,265 B -> 6,942 B
- `kubectl describe node`: 5,189 B -> 4,029 B
- `kubectl get events -A`: 12,993 B -> 9,677 B
- `kubectl api-resources`: 7,554 B -> 4,337 B

</details>

### Docker Daemon & Container Runtime Inspection (6 commands) (`docker_runtime_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,147 (baseline) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 13,070 B / 13,070 B (**0.0%**) | 1/2 |
| `rtk` | 6,099 (0.8%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 12,589 B / 13,070 B (**3.7%**) | 1/2 |
| `tkr` | 3,731 (39.3%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 5,201 B / 13,070 B (**60.2%**) | 1/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `docker info`: 1,552 B -> 1,552 B
- `docker info --format json`: 10,422 B -> 10,422 B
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
| `raw` | 18,626 (baseline) | 2 | 5 (0 / 0) | 2 | 0 / 0 / 0 | 285,408 B / 285,408 B (**0.0%**) | 1/2 |
| `rtk` | 16,478 (11.5%) | 2 | 5 (0 / 0) | 2 | 0 / 0 / 0 | 61,196 B / 285,408 B (**78.6%**) | 1/2 |
| `tkr` | 11,066 (40.6%) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 25,537 B / 285,408 B (**91.1%**) | 1/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `git -C /home/dev/projects/dens status`: 1,301 B -> 1,301 B
- `git -C /home/dev/projects/dens log -n 15`: 4,006 B -> 4,006 B
- `git -C /home/dev/projects/dens show 1ecda9e`: 94,130 B -> 94,130 B
- `git -C /home/dev/projects/dens diff HEAD~3..HEAD`: 185,882 B -> 185,882 B
- `git -C /home/dev/projects/dens branch -a`: 89 B -> 89 B
- Missing expected facts: tokrim

**`rtk` shell calls:**
- `git -C /home/dev/projects/dens status`: 1,301 B -> 772 B
- `git -C /home/dev/projects/dens log -n 15`: 4,006 B -> 1,477 B
- `git -C /home/dev/projects/dens show 1ecda9e`: 94,130 B -> 31,211 B
- `git -C /home/dev/projects/dens diff HEAD~3..HEAD`: 185,882 B -> 27,706 B
- `git -C /home/dev/projects/dens branch -a`: 89 B -> 30 B
- Missing expected facts: tokrim

**`tkr` shell calls:**
- `git -C /home/dev/projects/dens status`: 1,301 B -> 1,101 B
- `git -C /home/dev/projects/dens log -n 15`: 4,006 B -> 1,551 B
- `git -C /home/dev/projects/dens show 1ecda9e`: 94,130 B -> 11,161 B
- `git -C /home/dev/projects/dens diff HEAD~3..HEAD`: 185,882 B -> 11,641 B
- `git -C /home/dev/projects/dens branch -a`: 89 B -> 83 B
- Missing expected facts: tokrim

</details>

### Pytest Pass & Failure Debugging (2 commands) (`pytest_suite_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 4,726 (baseline) | 2 | 2 (0 / 1) | 0 | 0 / 0 / 0 | 11,089 B / 11,089 B (**0.0%**) | 3/3 |
| `rtk` | 2,862 (39.4%) | 3 | 3 (0 / 1) | 0 | 0 / 0 / 1 | 428 B / 11,089 B (**96.1%**) | 3/3 |
| `tkr` | 6,683 (-41.4%) | 3 | 2 (0 / 1) | 0 | 0 / 1 / 0 | 753 B / 11,089 B (**93.2%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `pytest -v /tmp/pytest-sample/test_pass.py`: 9,496 B -> 9,496 B
- `pytest -v /tmp/pytest-sample/test_fail.py`: 1,593 B -> 1,593 B _(exit 1)_

**`rtk` shell calls:**
- `pytest -v /tmp/pytest-sample/test_pass.py`: 9,496 B -> 27 B
- `pytest -v /tmp/pytest-sample/test_fail.py`: 1,593 B -> 401 B _(exit 1)_
- `rtk recall 12671d4547276160`: 989 B -> 989 B _(RECALL)_

**`tkr` shell calls:**
- `pytest -v /tmp/pytest-sample/test_pass.py`: 9,496 B -> 311 B
- `pytest -v /tmp/pytest-sample/test_fail.py`: 1,593 B -> 442 B _(exit 1)_
- Recovery calls: 0 `grep_file`, 1 `read_file`

</details>

### Cargo Workspace Test & Lint Checks (3 commands) (`cargo_workspace_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 11,036 (baseline) | 2 | 3 (0 / 1) | 1 | 0 / 0 / 0 | 40,016 B / 40,016 B (**0.0%**) | 2/3 |
| `rtk` | 7,868 (28.7%) | 2 | 3 (0 / 1) | 1 | 0 / 0 / 0 | 32,259 B / 40,016 B (**19.4%**) | 2/3 |
| `tkr` | 2,924 (73.5%) | 2 | 3 (0 / 1) | 0 | 0 / 0 / 0 | 2,486 B / 40,016 B (**93.8%**) | 2/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `cargo test --manifest-path /home/dev/projects/dens/Cargo.toml --locked`: 7,839 B -> 7,839 B
- `cargo clippy --manifest-path /home/dev/projects/dens/Cargo.toml --all-targets --locked -- -D warnings`: 0 B -> 0 B
- `cargo fmt --manifest-path /home/dev/projects/dens/Cargo.toml --all -- --check`: 32,177 B -> 32,177 B _(exit 1)_
- Missing expected facts: 93

**`rtk` shell calls:**
- `cargo test --manifest-path /home/dev/projects/dens/Cargo.toml --locked`: 7,839 B -> 52 B
- `cargo clippy --manifest-path /home/dev/projects/dens/Cargo.toml --all-targets --locked -- -D warnings`: 0 B -> 30 B
- `cargo fmt --manifest-path /home/dev/projects/dens/Cargo.toml --all -- --check`: 32,177 B -> 32,177 B _(exit 1)_
- Missing expected facts: 93

**`tkr` shell calls:**
- `cargo test --manifest-path /home/dev/projects/dens/Cargo.toml --locked`: 7,839 B -> 226 B
- `cargo clippy --manifest-path /home/dev/projects/dens/Cargo.toml --all-targets --locked -- -D warnings`: 0 B -> 0 B
- `cargo fmt --manifest-path /home/dev/projects/dens/Cargo.toml --all -- --check`: 32,177 B -> 2,260 B _(exit 1)_
- Missing expected facts: 93

</details>

### JS/TS Test Runners (`bun test` & `node --test`, 4 commands) (`jstest_suite_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 4,087 (baseline) | 2 | 4 (0 / 2) | 0 | 0 / 0 / 0 | 2,915 B / 2,915 B (**0.0%**) | 3/3 |
| `rtk` | 3,376 (17.4%) | 2 | 4 (0 / 2) | 0 | 0 / 0 / 0 | 3,325 B / 2,911 B (**-14.2%**) | 3/3 |
| `tkr` | 2,598 (36.4%) | 2 | 4 (0 / 2) | 0 | 0 / 0 / 0 | 768 B / 2,912 B (**73.6%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `node --test /tmp/jstest-sample/pass.test.mjs`: 1,228 B -> 1,228 B
- `node --test /tmp/jstest-sample/fail.test.mjs`: 1,611 B -> 1,611 B _(exit 1)_
- `bun test /tmp/jstest-sample/bun_pass.test.js`: 28 B -> 28 B
- `bun test /tmp/jstest-sample/bun_fail.test.js`: 48 B -> 48 B _(exit 1)_

**`rtk` shell calls:**
- `node --test /tmp/jstest-sample/pass.test.mjs`: 1,226 B -> 1,224 B
- `node --test /tmp/jstest-sample/fail.test.mjs`: 1,609 B -> 1,609 B _(exit 1)_
- `bun test /tmp/jstest-sample/bun_pass.test.js`: 28 B -> 70 B
- `bun test /tmp/jstest-sample/bun_fail.test.js`: 48 B -> 422 B _(exit 1)_

**`tkr` shell calls:**
- `node --test /tmp/jstest-sample/pass.test.mjs`: 1,225 B -> 26 B
- `node --test /tmp/jstest-sample/fail.test.mjs`: 1,611 B -> 694 B _(exit 1)_
- `bun test /tmp/jstest-sample/bun_pass.test.js`: 28 B -> 28 B
- `bun test /tmp/jstest-sample/bun_fail.test.js`: 48 B -> 20 B _(exit 1)_

</details>

### JS/TS Diagnostics (`tsc`, `eslint`, `biome`, `prettier`, 4 commands) (`jsdiag_suite_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 153,125 (baseline) | 16 | 22 (5 / 9) | 1 | 0 / 0 / 0 | 54,959 B / 54,959 B (**0.0%**) | 0/3 |
| `rtk` | 18,695 (87.8%) | 5 | 7 (1 / 7) | 0 | 0 / 0 / 0 | 21,131 B / 10,168 B (**-107.8%**) | 2/3 |
| `tkr` | 44,522 (70.9%) | 10 | 15 (1 / 9) | 0 | 0 / 0 / 0 | 1,886 B / 19,117 B (**90.1%**) | 2/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `tsc --noEmit`: 0 B -> 0 B _(exit 127)_
- `eslint src/noisy.js`: 0 B -> 0 B _(exit 127)_
- `biome check src/noisy2.js`: 0 B -> 0 B _(exit 127)_
- `prettier --check src/`: 0 B -> 0 B _(exit 127)_
- `ls -F`: 92 B -> 92 B
- `cat package.json`: 289 B -> 289 B
- `npx tsc --noEmit`: 8,396 B -> 8,396 B _(exit 2)_
- `npx eslint src/noisy.js`: 10,168 B -> 10,168 B _(exit 1)_
- `npx @biomejs/biome check src/noisy2.js`: 0 B -> 0 B _(exit 1)_
- `npx prettier --check src/`: 23 B -> 23 B _(exit 1)_
- `npx eslint src/noisy.js --format json | jq 'map(.messages) | flatten | map(.ruleId) | group_by(.) | map({rule: .[0], count: length})'`: 209 B -> 209 B
- `npx @biomejs/biome check src/noisy2.js --format=json | jq '.diagnostics | map(.code) | group_by(.) | map({rule: .[0], count: length})'`: 0 B -> 0 B
- `npx @biomejs/biome check src/noisy2.js --json | jq '.diagnostics | map(.code) | group_by(.) | map({rule: .[0], count: length})'`: 0 B -> 0 B
- `npx @biomejs/biome check src/noisy2.js`: 0 B -> 0 B _(exit 1, REPEATED)_
- `npx @biomejs/biome check src/noisy2.js | grep "lint/" | awk '{print $2}' | sort | uniq -c`: 0 B -> 0 B
- `npx @biomejs/biome check src/noisy2.js --apply-unsafe | grep "lint/" | awk '{print $2}' | sort | uniq -c`: 0 B -> 0 B
- `npx @biomejs/biome check src/noisy2.js --fix | grep "lint/" | awk '{print $2}' | sort | uniq -c`: 0 B -> 0 B
- `npx @biomejs/biome check src/noisy2.js --fix | grep "lint/" | awk '{print $2}' | sort | uniq -c`: 0 B -> 0 B _(REPEATED)_
- `npx @biomejs/biome check src/noisy2.js | grep "lint/" | awk '{print $2}' | sort | uniq -c`: 0 B -> 0 B _(REPEATED)_
- `npx @biomejs/biome check src/noisy2.js | grep "lint/" | awk '{print $2}' | sort | uniq -c`: 0 B -> 0 B _(REPEATED)_
- `npx @biomejs/biome check src/noisy2.js --json | jq '.diagnostics | map(.code) | group_by(.) | map({rule: .[0], count: length})'`: 0 B -> 0 B _(REPEATED)_
- `npx @biomejs/biome check src/noisy2.js --help`: 35,782 B -> 35,782 B
- Missing expected facts: TS2345, no-unused-vars, useConst

**`rtk` shell calls:**
- `tsc --noEmit`: 0 B -> 8,472 B _(exit 2)_
- `eslint src/noisy.js`: 0 B -> 0 B _(exit 127)_
- `biome check src/noisy2.js`: 0 B -> 0 B _(exit 127)_
- `prettier --check src/`: 0 B -> 23 B _(exit 1)_
- `eslint src/noisy.js`: 0 B -> 0 B _(exit 127, REPEATED)_
- `npx eslint src/noisy.js`: 10,168 B -> 280 B _(exit 1)_
- `npx biome check src/noisy2.js`: 0 B -> 12,356 B _(exit 1)_
- Missing expected facts: useConst

**`tkr` shell calls:**
- `tsc --noEmit`: 0 B -> 0 B _(exit 127)_
- `eslint src/noisy.js`: 0 B -> 0 B _(exit 127)_
- `biome check src/noisy2.js`: 0 B -> 0 B _(exit 127)_
- `prettier --check src/`: 0 B -> 0 B _(exit 127)_
- `ls -F`: 114 B -> 114 B
- `cat package.json`: 289 B -> 289 B
- `npx tsc --noEmit`: 8,396 B -> 648 B _(exit 2)_
- `npx eslint src/noisy.js`: 10,168 B -> 708 B _(exit 1)_
- `npx @biomejs/biome check src/noisy2.js`: 0 B -> 0 B _(exit 1)_
- `npx prettier --check src/`: 23 B -> 0 B _(exit 1)_
- `npx @biomejs/biome check src/noisy2.js | grep "lint/" | sort | uniq -c`: 0 B -> 0 B
- `npx @biomejs/biome check src/noisy2.js | grep -o "lint/[a-z]*/[a-zA-Z]*" | sort | uniq -c`: 0 B -> 0 B
- `npx @biomejs/biome check src/noisy2.js | grep -o "lint/[a-z]*/[a-zA-Z]*" | sort | uniq -c`: 0 B -> 0 B _(REPEATED)_
- `npx @biomejs/biome check src/noisy2.js > biome_out.txt 2>&1 && grep -o "lint/[a-z]*/[a-zA-Z]*" biome_out.txt | sort | uniq -c`: 0 B -> 0 B _(exit 1)_
- `npx @biomejs/biome check src/noisy2.js > biome_out.txt 2>&1; grep -o "lint/[a-z]*/[a-zA-Z]*" biome_out.txt | sort | uniq -c`: 127 B -> 127 B
- Missing expected facts: useConst

</details>

### JS/TS Runners, Package Ops & Bundlers (`npm`, `vite`, `esbuild`, 5 commands) (`jspkg_suite_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 3,128 (baseline) | 2 | 5 (0 / 1) | 0 | 0 / 0 / 0 | 1,449 B / 1,449 B (**0.0%**) | 3/3 |
| `rtk` | 3,185 (-1.8%) | 2 | 5 (0 / 1) | 0 | 0 / 0 / 0 | 2,690 B / 1,447 B (**-85.9%**) | 3/3 |
| `tkr` | 2,308 (26.2%) | 2 | 5 (0 / 1) | 0 | 0 / 0 / 0 | 379 B / 1,452 B (**73.9%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `npm test`: 666 B -> 666 B
- `npm install --dry-run`: 87 B -> 87 B
- `npx vite build`: 696 B -> 696 B
- `npx esbuild src/main.ts --bundle --splitting --format=esm --outdir=dist-esbuild`: 0 B -> 0 B
- `npx esbuild src/broken.ts --bundle --outdir=dist-err`: 0 B -> 0 B _(exit 1)_

**`rtk` shell calls:**
- `npm test`: 664 B -> 635 B
- `npm install --dry-run`: 87 B -> 548 B
- `npx vite build`: 696 B -> 879 B
- `npx esbuild src/main.ts --bundle --splitting --format=esm --outdir=dist-esbuild`: 0 B -> 436 B
- `npx esbuild src/broken.ts --bundle --outdir=dist-err`: 0 B -> 192 B _(exit 1)_

**`tkr` shell calls:**
- `npm test`: 669 B -> 86 B
- `npm install --dry-run`: 87 B -> 20 B
- `npx vite build`: 696 B -> 273 B
- `npx esbuild src/main.ts --bundle --splitting --format=esm --outdir=dist-esbuild`: 0 B -> 0 B
- `npx esbuild src/broken.ts --bundle --outdir=dist-err`: 0 B -> 0 B _(exit 1)_

</details>

### Go Tooling (`go test`, `go vet`, `go build`, 5 commands) (`go_suite_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 3,406 (baseline) | 2 | 5 (0 / 4) | 0 | 0 / 0 / 0 | 3,931 B / 3,931 B (**0.0%**) | 3/3 |
| `rtk` | 2,087 (38.7%) | 2 | 5 (0 / 4) | 0 | 0 / 0 / 0 | 1,032 B / 3,931 B (**73.7%**) | 3/3 |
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
| `raw` | 4,236 (baseline) | 2 | 4 (0 / 2) | 0 | 0 / 0 / 0 | 7,679 B / 7,679 B (**0.0%**) | 4/4 |
| `rtk` | 3,600 (15.0%) | 2 | 4 (0 / 2) | 0 | 0 / 0 / 0 | 3,640 B / 7,679 B (**52.6%**) | 4/4 |
| `tkr` | 3,024 (28.6%) | 2 | 4 (0 / 2) | 0 | 0 / 0 / 0 | 2,305 B / 7,679 B (**70.0%**) | 4/4 |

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

### C/C++ Build & Test (`ninja`, `ctest`, 2 commands) (`cpp_build_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 3,496 (baseline) | 3 | 2 (0 / 1) | 0 | 0 / 0 / 0 | 3,561 B / 3,561 B (**0.0%**) | 3/3 |
| `rtk` | 2,057 (41.2%) | 3 | 2 (0 / 1) | 0 | 0 / 0 / 0 | 251 B / 2,779 B (**91.0%**) | 3/3 |
| `tkr` | 1,570 (55.1%) | 2 | 2 (0 / 1) | 0 | 0 / 0 / 0 | 359 B / 2,779 B (**87.1%**) | 3/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `ninja -C build`: 838 B -> 838 B
- `ctest --test-dir build --output-on-failure`: 2,723 B -> 2,723 B _(exit 8)_

**`rtk` shell calls:**
- `ninja -C build`: 56 B -> 56 B
- `ctest --test-dir build --output-on-failure`: 2,723 B -> 195 B _(exit 8)_

**`tkr` shell calls:**
- `ninja -C build`: 56 B -> 22 B
- `ctest --test-dir build --output-on-failure`: 2,723 B -> 337 B _(exit 8)_

</details>

### Forced .raw Recall & Fact-Check (local JSON payload) (`raw_recall_middle`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 21,419 (baseline) | 4 | 1 (0 / 0) | 1 | 1 / 1 / 0 | 35,887 B / 35,887 B (**0.0%**) | 3/3 |
| `rtk` | 21,572 (-0.7%) | 4 | 1 (0 / 0) | 1 | 1 / 1 / 0 | 35,888 B / 35,887 B (**-0.0%**) | 3/3 |
| `tkr` | 13,354 (37.7%) | 4 | 1 (0 / 0) | 0 | 1 / 1 / 0 | 12,577 B / 35,887 B (**65.0%**) | 3/3 |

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
