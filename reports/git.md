# Git CLI (`git`) Benchmark Report

**Updated:** 2026-12-24  
**Environment:** Linux (x86_64), `tkr 1.24.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `git-status` | `git status` | 637 B (~160 tok) | 246 B (61%) | 291 B (**54%**) |
| `git-log` | `git log -n 20` | 4,644 B (~1,161 tok) | 1,879 B (59%) | 1,957 B (**57%**) |
| `git-log-p` | `git log -n 5 -p` | 134,934 B (~33,734 tok) | 134,934 B (0%) | 11,160 B (**91%**) |
| `git-show` | `git show HEAD` | 18,061 B (~4,516 tok) | 17,706 B (1%) | 17,464 B (**3%**) |
| `git-diff` | `git diff HEAD~3..HEAD` | 85,227 B (~21,307 tok) | 17,779 B (79%) | 10,955 B (**87%**) |
| `git-branch` | `git branch -a` | 145 B (~37 tok) | 39 B (73%) | 57 B (**60%**) |

---

## Totals

- **All 6 targets**: Raw 243,648 B (~60,912 tok) → `tkr` 41,884 B (~10,471 tok) (**82.8%**) | `rtk` 172,583 B (~43,146 tok) (29.2%)



---

## Notes

- `git status` strips interactive `(use "git ...")` hint lines while preserving branch state and every modified/untracked file.
- `git log` condenses default multi-line commit stanzas into `<sha10> | <YYYY-MM-DD> | <author> | <subject>` while passing `--oneline` and `--format` through untouched.
- `git diff` and `git show` route to `DiffTransformer`, omitting large lockfile/generated hunks while preserving all source diffs and tiny lockfile-only commits.
