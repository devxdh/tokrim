# GitHub CLI (`gh`) Benchmark Report

**Updated:** 2026-12-24  
**Environment:** Linux (x86_64), `tkr 1.24.0`, `rtk 1.4.0`  
**Back to:** [Full Benchmark Report](../REPORT.md) · [AI Agent Audit Log](./agent_eval.md)

Every command below is piped (`| cat`) to match how AI coding agents read terminal output. Token estimates use `~4 bytes per token`.

---

## Commands Tested

| Group | Command | Raw Size (Est. Tokens) | `rtk` Cut | **`tkr` Cut** |
| :--- | :--- | ---: | ---: | ---: |
| `gh-pr` | `gh pr view 2356 -R asyncapi/generator -c` | 6,608 B (~1,652 tok) | 0 B *(exit 1)* | 4,569 B (**30%**) |
| `gh-pr` | `gh pr view 2356 -R asyncapi/generator --json title,body,comments` | 10,495 B (~2,624 tok) | 10,495 B (0%) | 7,928 B (**24%**) |
| `gh-issue` | `gh issue view 2351 -R asyncapi/generator` | 3,303 B (~826 tok) | 3,363 B (-1%) | 3,185 B (**3%**) |
| `gh-api` | `gh api repos/asyncapi/generator/pulls/2356` | 25,098 B (~6,275 tok) | 25,098 B (0%) | 5,396 B (**78%**) |
| `gh-api` | `gh api repos/BurntSushi/ripgrep` | 5,485 B (~1,372 tok) | 5,485 B (0%) | 1,307 B (**76%**) |
| `gh-diff` | `gh pr diff 2356 -R asyncapi/generator` | 958 B (~240 tok) | 700 B (26%) | 958 B (**0%**) |
| `gh-list` | `gh pr list -R asyncapi/generator --limit 10` | 1,338 B (~335 tok) | 845 B (36%) | 1,198 B (**10%**) |
| `gh-checks` | `gh pr checks 2356 -R asyncapi/generator` | 2,333 B (~584 tok) | 86 B (96%) | 29 B (**98%**) |
| `gh-rel` | `gh release view 14.1.0 -R BurntSushi/ripgrep` | 2,976 B (~744 tok) | 2,976 B (0%) | 1,420 B (**52%**) |
| `gh-ci` | `gh run view 48542850387 -R asyncapi/generator --log` | 233,466 B (~58,367 tok) | 233,466 B (0%) | 20,652 B (**91%**) |

---

## Totals

- **All 10 targets**: Raw 292,060 B (~73,015 tok) → `tkr` 46,642 B (~11,661 tok) (**84.0%**) | `rtk` 282,514 B (~70,629 tok) (3.3%)
- **Targets where both succeeded (9)**: Raw 285,452 B (~71,363 tok) → `tkr` 42,073 B (~10,519 tok) (**85.3%**) | `rtk` 282,514 B (~70,629 tok) (1.0%)



---

## Notes

- `rtk 1.3.0` injects `--json` internally on `gh pr view`, causing `gh pr view -c` to exit 1 (`specify only one of --comments or --json`) and emit `0 B` on `stdout`. `tkr` passes `-c` through and strips bot noise.
- `gh pr list` keeps every column (including branch names) and shortens RFC3339 timestamps to `YYYY-MM-DD`.
- `gh pr checks` summarizes passing and skipped checks into counts while preserving failing, pending, or cancelled rows with their Actions job URLs.
- `gh pr diff` replaces lockfile and generated-bundle hunks with one-line summaries while keeping source diffs intact.
