# GitLab CLI (`glab`) Benchmark Report

**Generated:** 2026-12-20  
**Environment:** Linux (x86_64), `tkr 1.1.0`, `rtk 1.3.0`  
**Token estimate:** `~4 bytes/token` (`ceil(bytes / 4)`). Every run is piped (`| cat`) to match how AI agents capture `stdout`.

---

## Results

| Category | Command | Raw (Est. Tok) | `rtk` (Cut) | `tkr` (Cut) |
| :--- | :--- | ---: | ---: | ---: |
| `glab-mr` | `glab mr list -R gitlab-org/cli --per-page 10` | 1,476 B (~369 tok) | 850 B (42%) | 1,454 B (**1%**) |
| `glab-issue` | `glab issue list -R gitlab-org/cli --per-page 10` | 2,281 B (~571 tok) | 0 B *(exit 1)* | 2,281 B (**0%**) |
| `glab-rel` | `glab release list -R gitlab-org/cli` | 1,158 B (~290 tok) | 631 B (45%) | 769 B (**33%**) |
| `glab-api` | `glab api projects/gitlab-org%2Fcli` | 970 B (~243 tok) | 970 B (0%) | 745 B (**23%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/merge_requests?per_page=5'` | 32,001 B (~8,001 tok) | 32,001 B (0%) | 9,702 B (**69%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/issues?per_page=5'` | 26,119 B (~6,530 tok) | 26,119 B (0%) | 19,984 B (**23%**) |
| `glab-api` | `glab api 'projects/gitlab-org%2Fcli/pipelines?per_page=10'` | 3,452 B (~863 tok) | 3,452 B (0%) | 3,332 B (**3%**) |

---

## Totals

- **All 7 targets**: Raw 67,457 B (~16,865 tok) → `tkr` 38,267 B (~9,567 tok) (**43.3%**) | `rtk` 64,023 B (~16,006 tok) (5.1%)
- **Targets where both succeeded (6)**: Raw 65,176 B (~16,294 tok) → `tkr` 35,986 B (~8,997 tok) (**44.8%**) | `rtk` 64,023 B (~16,006 tok) (1.8%)

---

## End-to-End Agent Eval (Real Gemini API Tokens)

### GitLab CLI Public Project Inspection (6 commands) (`glab_public_repo`)

| Mode | API Tokens (vs `raw`) | Turns | Repeated | Failed | Harness Spills | Isolated Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 6,637 (baseline) | 2 | 0 | 0 | 0 | 0.0% | 3/3 |
| `rtk` | 78,616 (**-1084.5%**) | 16 | 9 | 16 | 0 | 77.4% | 0/3 |
| `tkr` | 6,326 (**4.7%**) | 2 | 0 | 0 | 0 | 5.9% | 3/3 |

Full trace: [`reports/agent_eval.md`](./agent_eval.md).

---

## Notes

- Runs against public `gitlab-org/cli` (no auth required for public read/API calls).
- `glab mr/issue/release list` deduplicates repeated `Name == Tag` / `!id` prefixes and trims `about ` age prefixes.
- `glab api` and `-F json` use `JsonProfile::GitLab` to strip `avatar_url`, `gravatar_id`, `_links`, zero `time_stats`, zero `task_completion_status`, and default false flags while compacting `description` and `body` Markdown.
