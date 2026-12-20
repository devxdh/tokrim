# Git CLI (`git`) Benchmark Report

**Updated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.2.0`, `rtk 1.3.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `git-status` | `git status` | 556 B (~139 tok) | 200 B (64%) | 307 B (**44%**) |
| `git-log` | `git log -n 20` | 5,316 B (~1,329 tok) | 2,234 B (57%) | 2,397 B (**54%**) |
| `git-log-p` | `git log -n 5 -p` | 143,572 B (~35,893 tok) | 143,572 B (0%) | 20,656 B (**85%**) |
| `git-show` | `git show HEAD` | 20,715 B (~5,179 tok) | 19,426 B (6%) | 20,651 B (**0%**) |
| `git-diff` | `git diff HEAD~3..HEAD` | 80,792 B (~20,198 tok) | 27,655 B (65%) | 20,655 B (**74%**) |
| `git-branch` | `git branch -a` | 1,256 B (~314 tok) | 554 B (55%) | 1,182 B (**5%**) |

---

## Totals

- **All 6 targets**: Raw 252,207 B (~63,052 tok) → `tkr` 65,848 B (~16,462 tok) (**73.9%**) | `rtk` 193,641 B (~48,411 tok) (23.2%)

---

## Full AI Agent Run (Gemini API)

### Git History, Diff & Working Tree Inspection (5 commands) (`git_repo_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 17,162 (baseline) | 2 | 0 | 0 | 2 | 0.0% | 1/2 |
| `rtk` | 14,432 (**15.9%**) | 2 | 0 | 0 | 2 | 68.3% | 1/2 |
| `tkr` | 13,880 (**19.1%**) | 2 | 0 | 0 | 0 | 82.2% | 1/2 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- `git status` strips interactive `(use "git ...")` hint lines while preserving branch state and every modified/untracked file.
- `git log` condenses default multi-line commit stanzas into `<sha10> | <YYYY-MM-DD> | <author> | <subject>` while passing `--oneline` and `--format` through untouched.
- `git diff` and `git show` route to `DiffTransformer`, omitting large lockfile/generated hunks while preserving all source diffs and tiny lockfile-only commits.
