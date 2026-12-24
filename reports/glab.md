# GitLab CLI (`glab`) Benchmark Report

**Updated:** 2026-12-24  
**Environment:** Linux (x86_64), `tkr 1.19.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `glab-mr` | `glab mr list -R gitlab-org/cli --per-page 10` | 1,359 B (~340 tok) | 922 B (32%) | 1,337 B (**1%**) |
| `glab-issue` | `glab issue list -R gitlab-org/cli --per-page 10` | 2,486 B (~622 tok) | 0 B *(exit 1)* | 2,451 B (**1%**) |
| `glab-rel` | `glab release list -R gitlab-org/cli` | 1,156 B (~289 tok) | 629 B (45%) | 635 B (**45%**) |
| `glab-api` | `glab api projects/gitlab-org%2Fcli` | 970 B (~243 tok) | 970 B (0%) | 632 B (**34%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/merge_requests?per_page=5'` | 26,227 B (~6,557 tok) | 26,227 B (0%) | 19,080 B (**27%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/issues?per_page=5'` | 19,782 B (~4,946 tok) | 19,782 B (0%) | 14,269 B (**27%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=10'` | 3,336 B (~834 tok) | 3,336 B (0%) | 3,216 B (**3%**) |

---

## Totals

- **All 7 targets**: Raw 55,316 B (~13,829 tok) → `tkr` 41,620 B (~10,405 tok) (**24.8%**) | `rtk` 51,866 B (~12,967 tok) (6.2%)
- **Targets where both succeeded (6)**: Raw 52,830 B (~13,208 tok) → `tkr` 39,169 B (~9,793 tok) (**25.9%**) | `rtk` 51,866 B (~12,967 tok) (1.8%)

---

## Full AI Agent Run (Gemini API)

### GitLab CLI Public Project Inspection (6 commands) (`glab_public_repo`)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Cut-off Outputs | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,647 (baseline) | 2 | 0 | 0 | 0 | 0.0% | 3/3 |
| `rtk` | 40,121 (**-503.6%**) | 9 | 3 | 7 | 0 | 68.3% | 3/3 |
| `tkr` | 6,333 (**4.7%**) | 2 | 0 | 0 | 0 | 5.9% | 3/3 |

Full command-by-command log: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs against public `gitlab-org/cli` (no auth required for public read/API calls).
- `glab mr/issue/release list` deduplicates repeated `Name == Tag` / `!id` prefixes and trims `about ` age prefixes.
- `glab api` and `-F json` use `JsonProfile::GitLab` to strip `avatar_url`, `gravatar_id`, `_links`, zero `time_stats`, zero `task_completion_status`, and default false flags while compacting `description` and `body` Markdown.
