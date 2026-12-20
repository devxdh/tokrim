# Git CLI (`git`) Benchmark Report

**Generated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.1.0`, `rtk 1.3.0`  
**Token estimate:** `~4 bytes/token` (`ceil(bytes / 4)`). Every run is piped (`| cat`) to match how AI agents capture `stdout`.

---

## Results

| Category | Command | Raw (Est. Tok) | `rtk` (Cut) | `tkr` (Cut) |
| :--- | :--- | ---: | ---: | ---: |
| `git-status` | `git status` | 246 B (~62 tok) | 47 B (80%) | 103 B (**58%**) |
| `git-log` | `git log -n 20` | 4,422 B (~1,106 tok) | 1,813 B (59%) | 2,012 B (**54%**) |
| `git-log-p` | `git log -n 5 -p` | 82,629 B (~20,658 tok) | 82,629 B (0%) | 10,857 B (**86%**) |
| `git-show` | `git show HEAD` | 275 B (~69 tok) | 276 B (0%) | 275 B (**0%**) |
| `git-diff` | `git diff HEAD~3..HEAD` | 94,351 B (~23,588 tok) | 28,082 B (70%) | 20,685 B (**78%**) |
| `git-branch` | `git branch -a` | 805 B (~202 tok) | 358 B (55%) | 757 B (**5%**) |

---

## Totals

- **All 6 targets**: Raw 182,728 B (~45,682 tok) → `tkr` 34,689 B (~8,673 tok) (**81.0%**) | `rtk` 113,205 B (~28,302 tok) (38.0%)

---

## End-to-End Agent Eval (Real Gemini API Tokens)

### Git History, Diff & Working Tree Inspection (5 commands) (`git_repo_ops`)

| Mode | API Tokens (vs `raw`) | Turns | Repeated | Failed | Harness Spills | Isolated Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 17,162 (baseline) | 2 | 0 | 0 | 2 | 0.0% | 1/2 |
| `rtk` | 14,432 (**15.9%**) | 2 | 0 | 0 | 2 | 68.3% | 1/2 |
| `tkr` | 13,880 (**19.1%**) | 2 | 0 | 0 | 0 | 82.2% | 1/2 |

Full trace: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- `git status` strips interactive `(use "git ...")` hint lines while preserving branch state and every modified/untracked file.
- `git log` condenses default multi-line commit stanzas into `<sha10> | <YYYY-MM-DD> | <author> | <subject>` while passing `--oneline` and `--format` through untouched.
- `git diff` and `git show` route to `DiffTransformer`, omitting large lockfile/generated hunks while preserving all source diffs and tiny lockfile-only commits.
