# Git CLI (`git`) Benchmark Report

**Updated:** 2026-12-24  
**Environment:** Linux (x86_64), `tkr 1.19.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `git-status` | `git status` | 506 B (~127 tok) | 194 B (61%) | 233 B (**53%**) |
| `git-log` | `git log -n 20` | 4,584 B (~1,146 tok) | 1,874 B (59%) | 1,900 B (**58%**) |
| `git-log-p` | `git log -n 5 -p` | 179,158 B (~44,790 tok) | 179,158 B (0%) | 11,419 B (**93%**) |
| `git-show` | `git show HEAD` | 36,988 B (~9,247 tok) | 21,265 B (42%) | 11,416 B (**69%**) |
| `git-diff` | `git diff HEAD~3..HEAD` | 160,398 B (~40,100 tok) | 25,792 B (83%) | 11,418 B (**92%**) |
| `git-branch` | `git branch -a` | 272 B (~68 tok) | 98 B (63%) | 110 B (**59%**) |

---

## Totals

- **All 6 targets**: Raw 381,906 B (~95,477 tok) → `tkr` 36,496 B (~9,124 tok) (**90.4%**) | `rtk` 228,381 B (~57,096 tok) (40.2%)

---

## Full AI Agent Run (Gemini API)

### Git History, Diff & Working Tree Inspection (5 commands) (`git_repo_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 18,768 (baseline) | 2 | 0 | 0 | 2 | 0.0% | 2/2 |
| `rtk` | 17,595 (**6.2%**) | 2 | 0 | 0 | 2 | 70.3% | 2/2 |
| `tkr` | 14,854 (**20.9%**) | 2 | 0 | 0 | 0 | 85.3% | 1/2 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- `git status` strips interactive `(use "git ...")` hint lines while preserving branch state and every modified/untracked file.
- `git log` condenses default multi-line commit stanzas into `<sha10> | <YYYY-MM-DD> | <author> | <subject>` while passing `--oneline` and `--format` through untouched.
- `git diff` and `git show` route to `DiffTransformer`, omitting large lockfile/generated hunks while preserving all source diffs and tiny lockfile-only commits.
