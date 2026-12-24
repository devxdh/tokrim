# GitLab CLI (`glab`) Benchmark Report

**Updated:** 2026-12-24  
**Environment:** Linux (x86_64), `tkr 1.24.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `glab-mr` | `glab mr list -R gitlab-org/cli --per-page 10` | 1,359 B (~340 tok) | 922 B (32%) | 1,337 B (**1%**) |
| `glab-issue` | `glab issue list -R gitlab-org/cli --per-page 10` | 2,487 B (~622 tok) | 0 B *(exit 1)* | 2,451 B (**1%**) |
| `glab-rel` | `glab release list -R gitlab-org/cli` | 1,156 B (~289 tok) | 629 B (45%) | 635 B (**45%**) |
| `glab-api` | `glab api projects/gitlab-org%2Fcli` | 970 B (~243 tok) | 970 B (0%) | 632 B (**34%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/merge_requests?per_page=5'` | 26,227 B (~6,557 tok) | 26,227 B (0%) | 19,080 B (**27%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/issues?per_page=5'` | 19,782 B (~4,946 tok) | 19,782 B (0%) | 14,269 B (**27%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=10'` | 3,388 B (~847 tok) | 3,388 B (0%) | 3,268 B (**3%**) |

---

## Totals

- **All 7 targets**: Raw 55,369 B (~13,843 tok) → `tkr` 41,672 B (~10,418 tok) (**24.7%**) | `rtk` 51,918 B (~12,980 tok) (6.2%)
- **Targets where both succeeded (6)**: Raw 52,882 B (~13,221 tok) → `tkr` 39,221 B (~9,806 tok) (**25.8%**) | `rtk` 51,918 B (~12,980 tok) (1.8%)



---

## Notes

- Runs against public `gitlab-org/cli` (no auth required for public read/API calls).
- `glab mr/issue/release list` deduplicates repeated `Name == Tag` / `!id` prefixes and trims `about ` age prefixes.
- `glab api` and `-F json` use `JsonProfile::GitLab` to strip `avatar_url`, `gravatar_id`, `_links`, zero `time_stats`, zero `task_completion_status`, and default false flags while compacting `description` and `body` Markdown.
