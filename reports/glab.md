# GitLab CLI (`glab`) Benchmark Report

**Updated:** 2026-12-27  
**Environment:** Linux (x86_64), `tkr 1.33.1`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `glab-mr` | `glab mr list -R gitlab-org/cli --per-page 10` | 1,583 B (~396 tok) | 966 B (38%) | 1,330 B (**15%**) |
| `glab-issue` | `glab issue list -R gitlab-org/cli --per-page 10` | 2,399 B (~600 tok) | 0 B *(exit 1)* | 2,297 B (**4%**) |
| `glab-rel` | `glab release list -R gitlab-org/cli` | 1,159 B (~290 tok) | 632 B (45%) | 526 B (**54%**) |
| `glab-api` | `glab api projects/gitlab-org%2Fcli` | 970 B (~243 tok) | 970 B (0%) | 970 B (**0%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/merge_requests?per_page=5'` | 23,493 B (~5,874 tok) | 23,493 B (0%) | 14,461 B (**38%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/issues?per_page=5'` | 19,966 B (~4,992 tok) | 19,966 B (0%) | 13,787 B (**30%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=10'` | 3,377 B (~845 tok) | 3,377 B (0%) | 3,257 B (**3%**) |

---

## Totals

- **All 7 targets**: Raw 52,947 B (~13,237 tok) → `tkr` 36,628 B (~9,157 tok) (**30.8%**) | `rtk` 49,404 B (~12,351 tok) (6.7%)
- **Targets where both succeeded (6)**: Raw 50,548 B (~12,637 tok) → `tkr` 34,331 B (~8,583 tok) (**32.1%**) | `rtk` 49,404 B (~12,351 tok) (2.3%)

---

## Full AI Agent Run (Gemini API)

### GitLab CLI Public Project Inspection (6 commands) (`glab_public_repo`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,686 (baseline) | 2 | 0 | 0 | 0 | 0.0% | 3/3 |
| `rtk` | 30,516 (**-356.4%**) | 7 | 2 | 5 | 0 | 38.4% | 3/3 |
| `tkr` | 6,195 (**7.3%**) | 2 | 0 | 0 | 0 | 8.1% | 3/3 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs against public `gitlab-org/cli` (no auth required for public read/API calls).
- `glab mr/issue/release list` deduplicates repeated `Name == Tag` / `!id` prefixes and trims `about ` age prefixes.
- `glab api` and `-F json` use `JsonProfile::GitLab` to strip `avatar_url`, `gravatar_id`, `_links`, zero `time_stats`, zero `task_completion_status`, and default false flags while compacting `description` and `body` Markdown.
