# Git CLI (`git`) Benchmark Report

**Updated:** 2026-12-22  
**Environment:** Linux (x86_64), `tkr 1.13.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `git-status` | `git status` | 386 B (~97 tok) | 94 B (75%) | 164 B (**57%**) |
| `git-log` | `git log -n 20` | 5,044 B (~1,261 tok) | 1,940 B (61%) | 2,136 B (**57%**) |
| `git-log-p` | `git log -n 5 -p` | 65,127 B (~16,282 tok) | 65,127 B (0%) | 20,655 B (**68%**) |
| `git-show` | `git show HEAD` | 2,071 B (~518 tok) | 1,788 B (13%) | 1,638 B (**20%**) |
| `git-diff` | `git diff HEAD~3..HEAD` | 32,062 B (~8,016 tok) | 22,282 B (30%) | 20,654 B (**35%**) |
| `git-branch` | `git branch -a` | 1,060 B (~265 tok) | 557 B (47%) | 532 B (**49%**) |

---

## Totals

- **All 6 targets**: Raw 105,750 B (~26,438 tok) → `tkr` 45,779 B (~11,445 tok) (**56.7%**) | `rtk` 91,788 B (~22,947 tok) (13.2%)

---

## Full AI Agent Run (Gemini API)

### Git History, Diff & Working Tree Inspection (5 commands) (`git_repo_ops`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 17,632 (baseline) | 2 | 0 | 0 | 2 | 0.0% | 1/2 |
| `rtk` | 16,484 (**6.5%**) | 2 | 0 | 0 | 1 | 57.6% | 2/2 |
| `tkr` | 13,935 (**21.0%**) | 2 | 0 | 0 | 0 | 74.0% | 1/2 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- `git status` strips interactive `(use "git ...")` hint lines while preserving branch state and every modified/untracked file.
- `git log` condenses default multi-line commit stanzas into `<sha10> | <YYYY-MM-DD> | <author> | <subject>` while passing `--oneline` and `--format` through untouched.
- `git diff` and `git show` route to `DiffTransformer`, omitting large lockfile/generated hunks while preserving all source diffs and tiny lockfile-only commits.
