# Git CLI (`git`) Benchmark Report

**Updated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.5.0`, `rtk 1.3.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `git-status` | `git status` | 551 B (~138 tok) | 232 B (57%) | 351 B (**36%**) |
| `git-log` | `git log -n 20` | 5,305 B (~1,327 tok) | 2,012 B (62%) | 2,219 B (**58%**) |
| `git-log-p` | `git log -n 5 -p` | 284,390 B (~71,098 tok) | 284,390 B (0%) | 11,043 B (**96%**) |
| `git-show` | `git show HEAD` | 1,858 B (~465 tok) | 1,448 B (22%) | 1,661 B (**10%**) |
| `git-diff` | `git diff HEAD~3..HEAD` | 185,882 B (~46,471 tok) | 27,706 B (85%) | 11,641 B (**93%**) |
| `git-branch` | `git branch -a` | 89 B (~23 tok) | 30 B (66%) | 83 B (**6%**) |

---

## Totals

- **All 6 targets**: Raw 478,075 B (~119,519 tok) → `tkr` 26,998 B (~6,750 tok) (**94.4%**) | `rtk` 315,818 B (~78,955 tok) (33.9%)

---

## Full AI Agent Run (Gemini API)

### Git History, Diff & Working Tree Inspection (5 commands) (`git_repo_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 18,626 (baseline) | 2 | 0 | 0 | 2 | 0.0% | 1/2 |
| `rtk` | 16,478 (**11.5%**) | 2 | 0 | 0 | 2 | 78.6% | 1/2 |
| `tkr` | 11,066 (**40.6%**) | 2 | 0 | 0 | 0 | 91.1% | 1/2 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- `git status` strips interactive `(use "git ...")` hint lines while preserving branch state and every modified/untracked file.
- `git log` condenses default multi-line commit stanzas into `<sha10> | <YYYY-MM-DD> | <author> | <subject>` while passing `--oneline` and `--format` through untouched.
- `git diff` and `git show` route to `DiffTransformer`, omitting large lockfile/generated hunks while preserving all source diffs and tiny lockfile-only commits.
