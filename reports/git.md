# Git CLI (`git`) Benchmark Report

**Updated:** 2026-12-25  
**Environment:** Linux (x86_64), `tkr 1.27.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `git-status` | `git status` | 743 B (~186 tok) | 322 B (56%) | 364 B (**51%**) |
| `git-log` | `git log -n 20` | 4,432 B (~1,108 tok) | 1,965 B (55%) | 2,057 B (**53%**) |
| `git-log-p` | `git log -n 5 -p` | 92,441 B (~23,111 tok) | 92,441 B (0%) | 11,184 B (**87%**) |
| `git-show` | `git show HEAD` | 55,321 B (~13,831 tok) | 27,958 B (49%) | 11,184 B (**79%**) |
| `git-diff` | `git diff HEAD~3..HEAD` | 75,787 B (~18,947 tok) | 28,421 B (62%) | 11,184 B (**85%**) |
| `git-branch` | `git branch -a` | 151 B (~38 tok) | 42 B (72%) | 60 B (**60%**) |

---

## Totals

- **All 6 targets**: Raw 228,875 B (~57,219 tok) → `tkr` 36,033 B (~9,009 tok) (**84.3%**) | `rtk` 151,149 B (~37,788 tok) (34.0%)

---

## Full AI Agent Run (Gemini API)

### Git History, Diff & Working Tree Inspection (5 commands) (`git_repo_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 18,401 (baseline) | 2 | 0 | 0 | 2 | 0.0% | 2/2 |
| `rtk` | 16,798 (**8.7%**) | 2 | 0 | 0 | 1 | 72.2% | 2/2 |
| `tkr` | 10,562 (**42.6%**) | 2 | 0 | 0 | 0 | 86.8% | 1/2 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- `git status` strips interactive `(use "git ...")` hint lines while preserving branch state and every modified/untracked file.
- `git log` condenses default multi-line commit stanzas into `<sha10> | <YYYY-MM-DD> | <author> | <subject>` while passing `--oneline` and `--format` through untouched.
- `git diff` and `git show` route to `DiffTransformer`, omitting large lockfile/generated hunks while preserving all source diffs and tiny lockfile-only commits.
