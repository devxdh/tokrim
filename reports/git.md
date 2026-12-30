# Git CLI (`git`) Benchmark Report

**Updated:** 2026-12-27  
**Environment:** Linux (x86_64), `tkr 1.33.1`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `git-status` | `git status` | 478 B (~120 tok) | 166 B (65%) | 205 B (**57%**) |
| `git-log` | `git log -n 20` | 4,522 B (~1,131 tok) | 1,938 B (57%) | 2,072 B (**54%**) |
| `git-log-p` | `git log -n 5 -p` | 553,233 B (~138,309 tok) | 553,233 B (0%) | 9,305 B (**98%**) |
| `git-show` | `git show HEAD` | 6,597 B (~1,650 tok) | 6,245 B (5%) | 6,075 B (**7%**) |
| `git-diff` | `git diff HEAD~3..HEAD` | 447,637 B (~111,910 tok) | 37,341 B (91%) | 9,141 B (**97%**) |
| `git-branch` | `git branch -a` | 1,334 B (~334 tok) | 608 B (54%) | 592 B (**55%**) |

---

## Totals

- **All 6 targets**: Raw 1,013,801 B (~253,451 tok) → `tkr` 27,390 B (~6,848 tok) (**97.3%**) | `rtk` 599,531 B (~149,883 tok) (40.9%)

---

## Full AI Agent Run (Gemini API)

### Git History, Diff & Working Tree Inspection (5 commands) (`git_repo_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 19,852 (baseline) | 2 | 0 | 0 | 2 | 0.0% | 2/2 |
| `rtk` | 17,315 (**12.8%**) | 2 | 0 | 0 | 2 | 58.9% | 2/2 |
| `tkr` | 13,510 (**31.9%**) | 2 | 0 | 0 | 0 | 85.0% | 2/2 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- `git status` strips interactive `(use "git ...")` hint lines while preserving branch state and every modified/untracked file.
- `git log` condenses default multi-line commit stanzas into `<sha10> | <YYYY-MM-DD> | <author> | <subject>` while passing `--oneline` and `--format` through untouched.
- `git diff` and `git show` route to `DiffTransformer`, omitting large lockfile/generated hunks while preserving all source diffs and tiny lockfile-only commits.
