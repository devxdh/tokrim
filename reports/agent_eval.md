# Full AI Agent Benchmark (`raw` vs `rtk` vs `tkr`)

**Updated:** 2026-12-22  
**Model:** `gemini:gemini-3.1-flash-lite-preview` (Google AI Studio Gemini API, `temperature=0.0`)  
**Versions:** `tkr 1.13.0`, `rtk 1.4.0`  
**Size Limit Simulation:** outputs over `24,000` characters are cut off and saved to a temp file in all 3 modes (same as Claude Code and Antigravity).  
**Tasks Run:** 5 (1 skipped)  
**Back to:** [Full Benchmark Report](../REPORT.md) · [README](../README.md)

### Quick Summary

- **Total API tokens:** `tkr` used **92,178** tokens vs `raw` **118,746** (**22.4%** saved) and `rtk` **244,782** (**62.3%** fewer than `rtk`).
- **Reliability:** `tkr` had **0 failed** and **0 repeated** commands, compared to `rtk`'s **0 failed** and **0 repeated** commands.
- **Accuracy:** expected facts matched — `raw` 11/13, `rtk` 12/13, `tkr` 11/13.

---

## 1. Overall Totals (Real Gemini API Tokens)

| Mode | Total API Tokens (vs `raw`) | Turns | Commands | Repeated | Failed | Cut-off Outputs | Lookup Calls (grep / read / recall) | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 118,746 (baseline) | 12 | 25 | 0 | 0 | 12 | 1 / 1 / 0 | 1,554,140 B (0.0%) | 11/13 |
| `rtk` | 244,782 (**-106.1%**) | 22 | 25 | 0 | 0 | 10 | 1 / 1 / 0 | 1,448,833 B (6.8%) | 12/13 |
| `tkr` | 92,178 (**22.4%**) | 12 | 25 | 0 | 0 | 0 | 1 / 1 / 0 | 211,379 B (86.4%) | 11/13 |

---

## 2. What Happened in Each Mode

- **`raw`:** 12 outputs went over the 24,000-char limit and were cut off; the agent ran 1 `grep_file` and 1 `read_file` lookups.
- **`rtk`:** 10 outputs went over the 24,000-char limit and were cut off; the agent ran 1 `grep_file` and 1 `read_file` lookups.
- **`tkr`:** the agent ran 1 `grep_file` and 1 `read_file` lookups.

---

## 3. Task-by-Task Results

### GitHub PR, Checks, Diff, List & Repo (6 commands) (`gh_pr_workflow`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 18,293 (baseline) | 2 | 6 (0 / 0) | 2 | 0 / 0 / 0 | 61,857 B / 61,857 B (**0.0%**) | 2/2 |
| `rtk` | 36,510 (-99.6%) | 7 | 6 (0 / 0) | 1 | 0 / 0 / 0 | 33,515 B / 61,857 B (**45.8%**) | 2/2 |
| `tkr` | 13,285 (27.4%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 33,111 B / 61,857 B (**46.5%**) | 2/2 |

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
| `raw` | 16,584 (baseline) | 2 | 7 (0 / 0) | 1 | 0 / 0 / 0 | 249,250 B / 249,250 B (**0.0%**) | 2/3 |
| `rtk` | 16,283 (1.8%) | 2 | 7 (0 / 0) | 1 | 0 / 0 / 0 | 248,149 B / 249,250 B (**0.4%**) | 2/3 |
| `tkr` | 15,957 (3.8%) | 2 | 7 (0 / 0) | 0 | 0 / 0 / 0 | 32,410 B / 249,250 B (**87.0%**) | 2/3 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,303 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,402 B -> 1,402 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 795 B -> 795 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 233,466 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 5,485 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,976 B
- Missing expected facts: MIT

**`rtk` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,363 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,402 B -> 761 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 795 B -> 275 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 233,466 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 5,485 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,976 B
- Missing expected facts: MIT

**`tkr` shell calls:**
- `gh issue view 2351 -R asyncapi/generator`: 3,303 B -> 3,293 B
- `gh issue list -R asyncapi/generator --limit 10`: 1,402 B -> 1,382 B
- `gh workflow list -R asyncapi/generator`: 1,823 B -> 1,823 B
- `gh run list -R asyncapi/generator --limit 5`: 795 B -> 795 B
- `gh run view 48542850387 -R asyncapi/generator --log`: 233,466 B -> 20,655 B
- `gh api repos/BurntSushi/ripgrep`: 5,485 B -> 1,510 B
- `gh release view 14.1.0 -R BurntSushi/ripgrep`: 2,976 B -> 2,952 B
- Missing expected facts: MIT

</details>

### HTTP Web Docs & JSON API Research (6 commands) (`curl_wget_web_api`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 44,821 (baseline) | 2 | 6 (0 / 0) | 6 | 0 / 0 / 0 | 1,075,466 B / 1,075,466 B (**0.0%**) | 3/3 |
| `rtk` | 153,936 (-243.4%) | 7 | 6 (0 / 0) | 6 | 0 / 0 / 0 | 1,075,459 B / 1,075,461 B (**0.0%**) | 3/3 |
| `tkr` | 35,646 (20.5%) | 2 | 6 (0 / 0) | 0 | 0 / 0 / 0 | 98,929 B / 1,075,466 B (**90.8%**) | 3/3 |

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
- `curl -sL https://github.com/asyncapi/generator`: 380,639 B -> 380,635 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 26,444 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 289,559 B

**`tkr` shell calls:**
- `curl -sL https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 8,937 B
- `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`: 62,816 B -> 20,655 B
- `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 19,872 B
- `curl -sL https://github.com/asyncapi/generator`: 380,644 B -> 20,656 B
- `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`: 26,444 B -> 8,937 B
- `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`: 289,559 B -> 19,872 B

</details>

### Git History, Diff & Working Tree Inspection (5 commands) (`git_repo_ops`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 17,632 (baseline) | 2 | 5 (0 / 0) | 2 | 0 / 0 / 0 | 131,680 B / 131,680 B (**0.0%**) | 1/2 |
| `rtk` | 16,484 (6.5%) | 2 | 5 (0 / 0) | 1 | 0 / 0 / 0 | 55,822 B / 131,680 B (**57.6%**) | 2/2 |
| `tkr` | 13,935 (21.0%) | 2 | 5 (0 / 0) | 0 | 0 / 0 / 0 | 34,248 B / 131,680 B (**74.0%**) | 1/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `git -C /home/dev/projects/dens status`: 696 B -> 696 B
- `git -C /home/dev/projects/dens log -n 15`: 3,732 B -> 3,732 B
- `git -C /home/dev/projects/dens show 1ecda9e`: 94,130 B -> 94,130 B
- `git -C /home/dev/projects/dens diff HEAD~3..HEAD`: 32,062 B -> 32,062 B
- `git -C /home/dev/projects/dens branch -a`: 1,060 B -> 1,060 B
- Missing expected facts: tokrim

**`rtk` shell calls:**
- `git -C /home/dev/projects/dens status`: 696 B -> 314 B
- `git -C /home/dev/projects/dens log -n 15`: 3,732 B -> 1,458 B
- `git -C /home/dev/projects/dens show 1ecda9e`: 94,130 B -> 31,211 B
- `git -C /home/dev/projects/dens diff HEAD~3..HEAD`: 32,062 B -> 22,282 B
- `git -C /home/dev/projects/dens branch -a`: 1,060 B -> 557 B

**`tkr` shell calls:**
- `git -C /home/dev/projects/dens status`: 696 B -> 375 B
- `git -C /home/dev/projects/dens log -n 15`: 3,732 B -> 1,526 B
- `git -C /home/dev/projects/dens show 1ecda9e`: 94,130 B -> 11,161 B
- `git -C /home/dev/projects/dens diff HEAD~3..HEAD`: 32,062 B -> 20,654 B
- `git -C /home/dev/projects/dens branch -a`: 1,060 B -> 532 B
- Missing expected facts: tokrim

</details>

### Forced .raw Recall & Fact-Check (local JSON payload) (`raw_recall_middle`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 21,416 (baseline) | 4 | 1 (0 / 0) | 1 | 1 / 1 / 0 | 35,887 B / 35,887 B (**0.0%**) | 3/3 |
| `rtk` | 21,569 (-0.7%) | 4 | 1 (0 / 0) | 1 | 1 / 1 / 0 | 35,888 B / 35,887 B (**-0.0%**) | 3/3 |
| `tkr` | 13,355 (37.6%) | 4 | 1 (0 / 0) | 0 | 1 / 1 / 0 | 12,681 B / 35,887 B (**64.7%**) | 3/3 |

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

- `pytest_suite_ops` (Pytest Pass & Failure Debugging (2 commands)): preflight failed: test -d /tmp/pytest-sample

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
