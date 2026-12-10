# `tokrim` (`tkr`) Live Benchmark Report

**Environment**: Linux, `target/release/tkr` (`opt-level=3`, `lto="fat"`), live `gh` CLI + `curl`.
**Token estimation**: `~4 bytes/token` (`ceil(bytes / 4)`). All `tkr` runs were piped (`| cat`) to match AI agent `stdout` capture.

---

## 1. Benchmark Results by Source

| Category | Source / Command | Raw Size (Est. Tokens) | `tkr` Size (Est. Tokens) | Cut | Total Time (incl. network) |
| :--- | :--- | ---: | ---: | ---: | ---: |
| `gh-pr` | `gh pr view 2356 -R asyncapi/generator -c` | 6,536 B (~1,634 tok) | 5,132 B (~1,283 tok) | **21%** | 1,662 ms |
| `gh-pr` | `gh pr view 2356 -R asyncapi/generator --json title,body,comments` | 12,167 B (~3,042 tok) | 10,320 B (~2,580 tok) | **15%** | 922 ms |
| `gh-pr` | `gh pr view 15307 -R cli/cli -c` *(0 comments)* | 0 B (~0 tok) | 1 B (~1 tok) | 0% | 1,331 ms |
| `gh-issue` | `gh issue view 2351 -R asyncapi/generator` | 3,303 B (~826 tok) | 3,293 B (~824 tok) | **0%** | 1,042 ms |
| `gh-api` | `gh api repos/asyncapi/generator/pulls/2356` | 26,739 B (~6,685 tok) | 11,792 B (~2,948 tok) | **55%** | 935 ms |
| `gh-api` | `gh api "repos/cli/cli/issues?per_page=5"` | 34,069 B (~8,518 tok) | 20,360 B (~5,090 tok) | **40%** | 821 ms |
| `gh-api` | `gh api repos/BurntSushi/ripgrep` | 5,483 B (~1,371 tok) | 1,658 B (~415 tok) | **69%** | 718 ms |
| `gh-ci` | `gh run view 48542850387 -R asyncapi/generator --log` | 233,466 B (~58,367 tok) | 32,930 B (~8,233 tok) | **85%** | 1,940 ms |
| `gh-ci` | `gh run view 48551266804 -R astral-sh/uv --log-failed` *(no failed step logs)* | 0 B (~0 tok) | 0 B (~0 tok) | 0% | 11,878 ms |
| `curl-doc` | `curl -sL https://docs.rs/memchr/latest/memchr/` | 26,433 B (~6,609 tok) | 9,223 B (~2,306 tok) | **65%** | 101 ms |
| `curl-doc` | `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html` | 62,816 B (~15,704 tok) | 26,049 B (~6,513 tok) | **58%** | 110 ms |
| `curl-web` | `curl -sL https://github.com/asyncapi/generator` | 379,943 B (~94,986 tok) | 21,658 B (~5,415 tok) | **94%** | 314 ms |
| `curl-web` | `curl -sL -A "tokrim-bench/0.1" "https://en.wikipedia.org/wiki/Rust_(programming_language)"` | 1,084,808 B (~271,202 tok) | 17,954 B (~4,489 tok) | **98%** | 749 ms |
| `curl-api` | `curl -sL -A "tokrim-bench/0.1" https://crates.io/api/v1/crates/serde_json` | 289,604 B (~72,401 tok) | 32,827 B (~8,207 tok) | **88%** | 461 ms |
| `curl-sch` | `curl -sL -A "Mozilla/5.0" "https://html.duckduckgo.com/html/?q=rust+memchr"` | 15,116 B (~3,779 tok) | 390 B (~98 tok) | **97%** | 162 ms |

---

## 2. Totals (13 Non-Empty Runs)

- **GitHub CLI (`gh`, 7 non-empty runs)**: `321,763 B` (~80,443 tok) -> `85,485 B` (~21,373 tok) = **73.4% cut** (-59,070 tokens).
  - Without the 233 KB CI log (`6` PR/Issue/API runs): `88,297 B` (~22,076 tok) -> `52,555 B` (~13,140 tok) = **40.5% cut**.
- **HTTPS (`curl`, 6 non-empty runs)**: `1,858,720 B` (~464,681 tok) -> `108,101 B` (~27,028 tok) = **94.2% cut** (-437,653 tokens).
- **Combined (13 non-empty runs)**: `2,180,483 B` (~545,121 tok) -> `193,586 B` (~48,397 tok) = **91.1% cut** (~496,724 tokens saved).

---

## 3. Direct Observations (No Fluff)

- **Where `tkr` saves the most**: HTML pages (`65–98%`), CI logs (`85%`), large REST JSON responses (`40–88%`).
- **Where `tkr` intentionally cuts ~0%**: Clean human prose in issues (`asyncapi_issue_2351`), because stripping natural-language bug reports without an LLM would destroy signal.
- **Spill-to-file recovery**: Every run that dropped >1 KB on a >=4 KB payload or hit the 32 KB soft cap (`asyncapi_run_48542850387`, `github_asyncapi_html`, `wikipedia_rust`, `crates_io_serde_json`, etc.) saved the untouched raw output to `/run/user/<uid>/tokrim/*.raw` (`0600`) and emitted a one-line recovery pointer.
- **Zero-byte upstream edge case**: `gh pr view 15307 -c` returned `0 B` upstream and `tkr` emitted `1 B` (`\n`). Empty input should ideally pass through as `0 B` (minor polish item).
