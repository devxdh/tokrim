# GitLab CLI (`glab`) Benchmark Report

**Updated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.5.0`, `rtk 1.3.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `glab-mr` | `glab mr list -R gitlab-org/cli --per-page 10` | 1,476 B (~369 tok) | 850 B (42%) | 1,454 B (**1%**) |
| `glab-issue` | `glab issue list -R gitlab-org/cli --per-page 10` | 2,279 B (~570 tok) | 0 B *(exit 1)* | 2,279 B (**0%**) |
| `glab-rel` | `glab release list -R gitlab-org/cli` | 1,158 B (~290 tok) | 631 B (45%) | 769 B (**33%**) |
| `glab-api` | `glab api projects/gitlab-org%2Fcli` | 970 B (~243 tok) | 970 B (0%) | 745 B (**23%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/merge_requests?per_page=5'` | 32,001 B (~8,001 tok) | 32,001 B (0%) | 9,702 B (**69%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/issues?per_page=5'` | 26,119 B (~6,530 tok) | 26,119 B (0%) | 19,984 B (**23%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=10'` | 3,452 B (~863 tok) | 3,452 B (0%) | 3,332 B (**3%**) |

---

## Totals

- **All 7 targets**: Raw 67,455 B (~16,864 tok) → `tkr` 38,265 B (~9,567 tok) (**43.3%**) | `rtk` 64,023 B (~16,006 tok) (5.1%)
- **Targets where both succeeded (6)**: Raw 65,176 B (~16,294 tok) → `tkr` 35,986 B (~8,997 tok) (**44.8%**) | `rtk` 64,023 B (~16,006 tok) (1.8%)

---

## Full AI Agent Run (Gemini API)

### GitLab CLI Public Project Inspection (6 commands) (`glab_public_repo`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,614 (baseline) | 2 | 0 | 0 | 0 | 0.0% | 3/3 |
| `rtk` | 78,137 (**-1081.4%**) | 16 | 13 | 16 | 0 | 80.3% | 0/3 |
| `tkr` | 6,325 (**4.4%**) | 2 | 0 | 0 | 0 | 5.9% | 3/3 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs against public `gitlab-org/cli` (no auth required for public read/API calls).
- `glab mr/issue/release list` deduplicates repeated `Name == Tag` / `!id` prefixes and trims `about ` age prefixes.
- `glab api` and `-F json` use `JsonProfile::GitLab` to strip `avatar_url`, `gravatar_id`, `_links`, zero `time_stats`, zero `task_completion_status`, and default false flags while compacting `description` and `body` Markdown.
