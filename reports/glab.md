# GitLab CLI (`glab`) Benchmark Report

**Updated:** 2026-12-25  
**Environment:** Linux (x86_64), `tkr 1.27.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `glab-mr` | `glab mr list -R gitlab-org/cli --per-page 10` | 1,459 B (~365 tok) | 895 B (38%) | 1,459 B (**0%**) |
| `glab-issue` | `glab issue list -R gitlab-org/cli --per-page 10` | 2,397 B (~600 tok) | 0 B *(exit 1)* | 2,397 B (**0%**) |
| `glab-rel` | `glab release list -R gitlab-org/cli` | 1,157 B (~290 tok) | 630 B (45%) | 635 B (**45%**) |
| `glab-api` | `glab api projects/gitlab-org%2Fcli` | 970 B (~243 tok) | 970 B (0%) | 970 B (**0%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/merge_requests?per_page=5'` | 34,112 B (~8,528 tok) | 34,112 B (0%) | 14,214 B (**58%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/issues?per_page=5'` | 19,966 B (~4,992 tok) | 19,966 B (0%) | 14,519 B (**27%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=10'` | 3,370 B (~843 tok) | 3,370 B (0%) | 3,250 B (**3%**) |

---

## Totals

- **All 7 targets**: Raw 63,431 B (~15,858 tok) → `tkr` 37,444 B (~9,361 tok) (**41.0%**) | `rtk` 59,943 B (~14,986 tok) (5.5%)
- **Targets where both succeeded (6)**: Raw 61,034 B (~15,259 tok) → `tkr` 35,047 B (~8,762 tok) (**42.6%**) | `rtk` 59,943 B (~14,986 tok) (1.8%)

---

## Full AI Agent Run (Gemini API)

### GitLab CLI Public Project Inspection (6 commands) (`glab_public_repo`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,681 (baseline) | 2 | 0 | 0 | 0 | 0.0% | 3/3 |
| `rtk` | 29,841 (**-346.7%**) | 7 | 2 | 4 | 0 | 36.0% | 3/3 |
| `tkr` | 6,328 (**5.3%**) | 2 | 0 | 0 | 0 | 8.1% | 3/3 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs against public `gitlab-org/cli` (no auth required for public read/API calls).
- `glab mr/issue/release list` deduplicates repeated `Name == Tag` / `!id` prefixes and trims `about ` age prefixes.
- `glab api` and `-F json` use `JsonProfile::GitLab` to strip `avatar_url`, `gravatar_id`, `_links`, zero `time_stats`, zero `task_completion_status`, and default false flags while compacting `description` and `body` Markdown.
