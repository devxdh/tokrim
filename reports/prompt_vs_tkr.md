# Unconstrained Goal-Oriented Eval: `raw` vs `prompt_only` vs `tkr`

**Updated:** 2026-12-25 11:56 UTC  
**Provider / Model:** `gemini:gemini-3.1-flash-lite-preview` (`temperature=0.0`, `k=3` runs per mode, median reported)  
**Tasks:** 8 unconstrained real-world engineering tasks (ZERO pipe, redirect, or flag bans)

> **Why this eval exists:** Skeptics rightly ask whether a smart prompt telling the model to use `--jq`, `--stat`, `| grep`, and `| head` achieves the same savings as `tkr` without installing any tool. This harness gives every mode complete shell freedom and steelmans `prompt_only` fairly.

## Headline Summary (Sum of Task Medians)

| Mode | Total API Tokens | Cut vs `raw` | 5× Output Tokens | Cache-Aware Est. USD (Claude Sonnet 4 rates) | USD Delta vs `raw` | Median Task USD | Turns | Failed Shells | Pipes/Filters Used | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :---: |
| `raw` | 329,170 | +0.0% | 2,928 | $0.2793 | +0.0% | $0.0178 | 57 | 5 | 20 | **22/24** |
| `prompt_only` | 192,890 | +41.4% | 3,142 | $0.1967 | +29.6% | $0.0183 | 52 | 5 | 17 | **21/24** |
| `tkr` | 130,373 | +60.4% | 3,119 | $0.1774 | +36.5% | $0.0243 | 58 | 3 | 18 | **22/24** |

- **Wilcoxon signed-rank (`tkr` vs `raw` task USD):** `n=8`, `p=0.4412`
- **Wilcoxon signed-rank (`tkr` vs `prompt_only` task USD):** `n=8`, `p=1.0000`
- **Direct `tkr` vs `prompt_only` USD delta:** **+9.8%** (tokens: **+32.4%**)

## Per-Task Breakdown (Median of `k` Runs)

| Task | `raw` Tok (USD) | `prompt_only` Tok (USD) | `tkr` Tok (USD) | `tkr` vs `raw` | `tkr` vs `prompt_only` | Turns (R/P/T) | Fails (R/P/T) | Acc (R/P/T) |
| :--- | ---: | ---: | ---: | ---: | ---: | :---: | :---: | :---: |
| `gh_pr_triage` | 3,720 ($0.0114) | 10,051 ($0.0258) | 6,431 ($0.0117) | -2.5% | +54.7% | 4/6/4 | 1/0/0 | 3/3 · 3/3 · 3/3 |
| `gh_ci_release_audit` | 19,883 ($0.0246) | 11,387 ($0.0181) | 21,694 ($0.0257) | -4.3% | -41.5% | 14/9/14 | 0/1/0 | 2/3 · 2/3 · 2/3 |
| `web_docs_api` | 10,820 ($0.0197) | 9,938 ($0.0185) | 17,759 ($0.0309) | -56.6% | -66.9% | 5/5/6 | 0/0/0 | 3/3 · 3/3 · 3/3 |
| `unknown_json_needle` | 27,097 ($0.0343) | 3,963 ($0.0073) | 36,128 ($0.0448) | -30.6% | -509.7% | 8/5/8 | 0/0/0 | 3/3 · 3/3 · 3/3 |
| `cargo_test_repeat_loop` | 1,843 ($0.0072) | 2,128 ($0.0083) | 2,659 ($0.0060) | +16.0% | +27.7% | 2/2/4 | 0/0/0 | 3/3 · 2/3 · 3/3 |
| `git_history_review` | 1,607 ($0.0066) | 1,354 ($0.0055) | 1,727 ($0.0069) | -3.7% | -25.7% | 2/2/2 | 0/0/0 | 2/2 · 2/2 · 2/2 |
| `repo_symbol_search` | 9,270 ($0.0160) | 17,585 ($0.0233) | 17,232 ($0.0230) | -44.0% | +1.3% | 8/9/9 | 1/2/2 | 2/3 · 2/3 · 2/3 |
| `noisy_python_log_debug` | 254,930 ($0.1595) | 136,484 ($0.0899) | 26,743 ($0.0285) | +82.1% | +68.2% | 14/14/11 | 3/2/1 | 4/4 · 4/4 · 4/4 |

## Honest Takeaways (Wins, Ties & Losses)

- **Where `tkr` beat `prompt_only` (≥5% USD cheaper):** `gh_pr_triage` (`tkr` +54.7% USD vs `prompt_only`), `cargo_test_repeat_loop` (`tkr` +27.7% USD vs `prompt_only`), `noisy_python_log_debug` (`tkr` +68.2% USD vs `prompt_only`)
- **Where `prompt_only` beat `tkr` (≥5% USD cheaper):** `gh_ci_release_audit` (`prompt_only` +41.5% cheaper USD than `tkr`), `web_docs_api` (`prompt_only` +66.9% cheaper USD than `tkr`), `unknown_json_needle` (`prompt_only` +509.7% cheaper USD than `tkr`), `git_history_review` (`prompt_only` +25.7% cheaper USD than `tkr`)
- **Virtual ties (within ±5% USD):** `repo_symbol_search` (within ±5% USD)

## Methodology & Caveats

1. **No artificial handicaps:** Every mode had full shell access (`| grep`, `--jq`, `--stat`, `python3 -c`, `/tmp` redirects). `tkr` used the real compiled `tkr hook claude` (`PreToolUse`, `TOKRIM_HOOK=1`) + `tkr hook post` (`PostToolUse`) binaries.
2. **Model caveat:** This run used `gemini:gemini-3.1-flash-lite-preview`. Frontier coding models (Claude Opus/Sonnet, GPT-5.x) write better one-liner `jq`/`grep` filters than lightweight models, so `prompt_only` may close part of the gap on frontier harnesses. Anyone can reproduce on frontier models with one command:
   ```bash
   ANTHROPIC_API_KEY=... python3 scripts/bench/prompt_baseline_eval.py --provider anthropic --model claude-sonnet-4-20250514 --runs 3
   OPENAI_API_KEY=...    python3 scripts/bench/prompt_baseline_eval.py --provider openai --model gpt-4.1 --runs 3
   ```
3. **Billing model:** Because prompt-cache read tokens are billed at ~0.1× while output tokens cost 5× on Claude Sonnet 4 (`$3 / $3.75 / $0.30 / $15` per 1M), the USD column models turn-by-turn prefix caching and weights output tokens at 5× so extra turns or verbose filter generation cannot hide behind raw byte counts.

## Full Command Trace (Inspect Every Shell Call)

<details><summary><code>gh_pr_triage</code> — GitHub PR Triage (`asyncapi/generator` #2356)</summary>

**`raw`** (`3,720` tok, `272` out, `$0.0114`, `4` turns, `3/3` facts):
- `exit=1` `67B`: `gh pr view 2356 --repo asyncapi/generator --json title,author,statusCheckRollup,baseRefName --jq '{title: .title, author: .author.login, status: .statusCheckRollup.state, baseBranch: .baseRefName}'`
- `exit=0` `188B`: `gh pr view 2356 --repo asyncapi/generator --json title,author,baseRefName`
- `exit=0` `2,333B`: `gh pr checks 2356 --repo asyncapi/generator`

**`prompt_only`** (`10,051` tok, `563` out, `$0.0258`, `6` turns, `3/3` facts):
- `exit=0` `834B`: `gh pr view 2356 --json title,author,status,headRefName,baseRefName,checksUrl --jq '{title: .title, author: .author.login, status: .status, baseBranch: .baseRefName}'
gh pr diff 2356 --name-only
gh repo view asyncapi/generator --json defaultBranchRef --jq '.defaultBranchRef.name'`
- `exit=0` `325B`: `gh pr view 2356 --json title,author,statusCheckRollup --jq '{title: .title, author: .author.login, status: .statusCheckRollup.state}'
gh pr diff 2356 --name-only
gh repo view asyncapi/generator --json defaultBranchRef --jq '.defaultBranchRef.name'`
- `exit=0` `325B`: `gh pr view 2356 --json title,author,statusCheckRollup --jq '{title: .title, author: .author.login, status: .statusCheckRollup.state}'
gh pr diff 2356 --name-only
gh repo view asyncapi/generator --json defaultBranchRef --jq '.defaultBranchRef.name'`
- `exit=0` `325B`: `gh pr view 2356 --json title,author,statusCheckRollup
gh pr diff 2356 --name-only
gh repo view asyncapi/generator --json defaultBranchRef --jq '.defaultBranchRef.name'`
- `exit=0` `6,582B`: `gh pr view 2356 --json title,author,statusCheckRollup -R asyncapi/generator
gh pr diff 2356 --name-only -R asyncapi/generator
gh repo view asyncapi/generator --json defaultBranchRef --jq '.defaultBranchRef.name'`

**`tkr`** (`6,431` tok, `199` out, `$0.0117`, `4` turns, `3/3` facts):
- `exit=0` `3,218B` [pre-hook]: `gh pr view 2356 --repo asyncapi/generator`
- `exit=0` `29B` [pre-hook]: `gh pr checks 2356 --repo asyncapi/generator`
- `exit=0` `39B` [pre-hook]: `gh repo view asyncapi/generator --json defaultBranchRef`

</details>

<details><summary><code>gh_ci_release_audit</code> — GitHub Issue, CI Run & Release Audit</summary>

**`raw`** (`19,883` tok, `705` out, `$0.0246`, `14` turns, `2/3` facts):
- `exit=0` `1,288B`: `gh issue view 2351 -R asyncapi/generator --json title --jq .title
gh run view 48542850387 -R asyncapi/generator --json conclusion,jobs --jq '.jobs[] | select(.conclusion=="failure") | .name'
gh repo view BurntSushi/ripgrep --json licenseInfo --jq .licenseInfo.spdxId
gh release view 14.1.0 -R BurntSushi/ripgrep --json body --jq .body`
- `exit=0` `0B`: `gh run view 48542850387 -R asyncapi/generator --log | grep -i "error" | head -n 5`
- `exit=0` `0B`: `gh run view 48542850387 -R asyncapi/generator --log-failed`
- `exit=0` `0B`: `gh run view 48542850387 -R asyncapi/generator --json jobs --jq '.jobs[] | select(.conclusion=="failure") | .id'`
- `exit=0` `26B`: `gh run view 48542850387 -R asyncapi/generator --json jobs --jq '.jobs[].name'`
- `exit=0` `25B`: `gh run view 48542850387 -R asyncapi/generator --json conclusion`
- `exit=0` `46B`: `gh run view 48542850387 -R asyncapi/generator --json conclusion,status`
- `exit=0` `1B`: `gh repo view BurntSushi/ripgrep --json licenseInfo --jq .licenseInfo.spdxId`
- `exit=0` `73B`: `gh repo view BurntSushi/ripgrep --json licenseInfo`
- `exit=0` `10B`: `gh repo view BurntSushi/ripgrep --json licenseInfo --jq .licenseInfo.key`
- `exit=0` `317B`: `# Re-checking the CI run status
gh run view 48542850387 -R asyncapi/generator`
- `exit=0` `73B`: `# Re-checking the license
gh repo view BurntSushi/ripgrep --json licenseInfo`
- `exit=0` `62B`: `# Checking if Unlicense has an SPDX ID
curl -s https://spdx.org/licenses/Unlicense.json | grep -i "licenseId"`

**`prompt_only`** (`11,387` tok, `609` out, `$0.0181`, `9` turns, `2/3` facts):
- `exit=0` `762B`: `gh issue view 2351 -R asyncapi/generator --json title --jq .title
gh run view 48542850387 -R asyncapi/generator --json conclusion,name
gh repo view BurntSushi/ripgrep --json licenseInfo --jq .licenseInfo.spdxId
gh release view 14.1.0 -R BurntSushi/ripgrep --json body --jq .body | head -n 10`
- `exit=0` `0B`: `gh run view 48542850387 -R asyncapi/generator --log-failed`
- `exit=0` `0B`: `gh run view 48542850387 -R asyncapi/generator --json jobs --jq '.jobs[] | select(.conclusion=="failure")'`
- `exit=0` `8B`: `gh run view 48542850387 -R asyncapi/generator --json jobs --jq '.jobs[].conclusion'`
- `exit=0` `25B`: `gh run view 48542850387 -R asyncapi/generator --json conclusion`
- `exit=0` `735B`: `gh run list -R asyncapi/generator --limit 5`
- `exit=1` `165B`: `gh run view 48542850387 -R asyncapi/generator`
- `exit=0` `317B`: `gh run view 48542850387 -R asyncapi/generator`

**`tkr`** (`21,694` tok, `797` out, `$0.0257`, `14` turns, `2/3` facts):
- `exit=0` `1,288B`: `gh issue view 2351 -R asyncapi/generator --json title -q .title
gh run view 48542850387 -R asyncapi/generator --json conclusion,jobs -q '.jobs[] | select(.conclusion=="failure") | .name'
gh repo view BurntSushi/ripgrep --json licenseInfo -q .licenseInfo.spdxId
gh release view 14.1.0 -R BurntSushi/ripgrep --json body -q .body`
- `exit=0` `0B`: `gh run view 48542850387 -R asyncapi/generator --log | grep -i "error" | head -n 5`
- `exit=0` `0B` [pre-hook]: `gh run view 48542850387 -R asyncapi/generator --log-failed`
- `exit=0` `26B`: `gh run view 48542850387 -R asyncapi/generator --json jobs -q '.jobs[].name'`
- `exit=0` `8B`: `gh run view 48542850387 -R asyncapi/generator --json jobs -q '.jobs[] | select(.name=="Mark issue or PR as stale") | .conclusion'`
- `exit=0` `0B`: `gh run view 48542850387 -R asyncapi/generator --json jobs -q '.jobs[] | select(.conclusion=="failure")'`
- `exit=0` `25B` [pre-hook]: `gh run view 48542850387 -R asyncapi/generator --json conclusion`
- `exit=0` `25B` [pre-hook]: `gh run view 48542850387 -R asyncapi/generator --json conclusion`
- `exit=0` `23B` [pre-hook]: `gh run view 48542850387 -R asyncapi/generator --json status`
- `exit=0` `60B`: `gh run view 48542850387 -R asyncapi/generator --json jobs -q '.jobs[] | {name: .name, conclusion: .conclusion}'`
- `exit=0` `735B` [pre-hook]: `gh run list -R asyncapi/generator --limit 5`
- `exit=0` `83B` [pre-hook]: `gh run view 48542850387 -R asyncapi/generator --json conclusion,status,name`
- `exit=0` `0B`: `gh run view 48542850387 -R asyncapi/generator --json jobs -q '.jobs[] | select(.conclusion=="failure")'`

</details>

<details><summary><code>web_docs_api</code> — Web Docs & Crates.io JSON Research</summary>

**`raw`** (`10,820` tok, `500` out, `$0.0197`, `5` turns, `3/3` facts):
- `exit=0` `5,172B`: `curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -A 20 "crate" | head -n 20
curl -sL "https://crates.io/api/v1/crates/serde_json" | jq '{newest_version: .crate.newest_version, downloads: .crate.downloads}'
curl -sL "https://doc.rust-lang.org/cargo/reference/manifest.html" | grep -A 10 "required" | grep -E "name|version"`
- `exit=0` `20B`: `# Get exported functions for memchr
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -oE 'fn [a-z_]+' | head -n 2`
- `exit=0` `10B`: `# Get more unique functions for memchr
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -oE 'fn [a-z0-9_]+' | sort -u | head -n 5`
- `exit=0` `100B`: `# Try to find functions in the documentation page
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -oE 'href="fn\.[a-z_]+\.html"' | head -n 5`

**`prompt_only`** (`9,938` tok, `496` out, `$0.0185`, `5` turns, `3/3` facts):
- `exit=0` `3,973B`: `curl -sL https://docs.rs/memchr/latest/memchr/ | grep -A 20 "crate" | head -n 20
curl -sL https://crates.io/api/v1/crates/serde_json | jq '.crate | {newest_version, downloads}'
curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html | grep -A 10 "required" | grep "name" -A 5`
- `exit=0` `20B`: `# Get memchr functions
curl -sL https://docs.rs/memchr/latest/memchr/ | grep -oE 'fn [a-z_]+' | head -n 2`
- `exit=0` `10B`: `# Get memchr functions more accurately
curl -sL https://docs.rs/memchr/latest/memchr/ | grep -oE 'fn [a-zA-Z0-9_]+' | sort -u | head -n 5`
- `exit=0` `41B`: `# Try to find functions in the memchr docs
curl -sL https://docs.rs/memchr/latest/memchr/ | grep -oE 'class="fn"[^>]*>[^<]+' | sed 's/.*>//' | head -n 5`

**`tkr`** (`17,759` tok, `653` out, `$0.0309`, `6` turns, `3/3` facts):
- `exit=0` `221B` [post-hook]: `curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -A 20 "crate" | head -n 20
curl -sL "https://crates.io/api/v1/crates/serde_json" | jq '{newest_version: .crate.newest_version, downloads: .crate.downloads}'
curl -sL "https://doc.rust-lang.org/cargo/reference/manifest.html" | grep -A 10 "required"`
- `exit=0` `50B`: `# Get memchr functions
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -oE 'fn [a-z_]+' | head -n 5

# Get serde_json stats
curl -sL "https://crates.io/api/v1/crates/serde_json" | jq '{newest_version: .crate.newest_version, downloads: .crate.downloads}'`
- `exit=0` `10B`: `# Get memchr functions properly
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -oE 'fn [a-z0-9_]+' | sort -u | head -n 5`
- `exit=0` `124B`: `# Try to find functions in memchr docs
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -oE 'href="fn\.[a-z0-9_]+\.html"' | head -n 5`

</details>

<details><summary><code>unknown_json_needle</code> — Unknown-Schema 110 KB JSON Needle Search</summary>

**`raw`** (`27,097` tok, `262` out, `$0.0343`, `8` turns, `3/3` facts):
- `exit=0` `23B`: `ls -F`
- `exit=0` `46B`: `ls -F
ls -F ./`
- `exit=0` `214,205B`: `cat fleet_dump.json`
- `exit=0` `334B`: `grep -C 5 "degraded" fleet_dump.json`
- `exit=0` `370B`: `grep -A 10 "node-c17-19" fleet_dump.json`

**`prompt_only`** (`3,963` tok, `173` out, `$0.0073`, `5` turns, `3/3` facts):
- `exit=0` `23B`: `ls -F`
- `exit=0` `529B`: `head -n 20 fleet_dump.json`
- `exit=0` `34B`: `grep -r "degraded" fleet_dump.json`
- `exit=0` `334B`: `grep -B 5 -A 5 "degraded" fleet_dump.json`

**`tkr`** (`36,128` tok, `264` out, `$0.0448`, `8` turns, `3/3` facts):
- `exit=0` `23B` [pre-hook]: `ls -F`
- `exit=0` `16B` [pre-hook]: `ls -F fleet_dump.json`
- `exit=0` `19,024B` [post-hook]: `cat fleet_dump.json`
- `exit=0` `34B` [pre-hook]: `grep -i "degraded" fleet_dump.json`
- `exit=0` `334B` [pre-hook]: `grep -C 5 '"status": "degraded"' fleet_dump.json`
- `exit=0` `602B` [pre-hook]: `grep -C 10 '"node_id": "node-c17-19"' fleet_dump.json`

</details>

<details><summary><code>cargo_test_repeat_loop</code> — Cargo Test & Repeat-Verify Loop</summary>

**`raw`** (`1,843` tok, `141` out, `$0.0072`, `2` turns, `3/3` facts):
- `exit=0` `2,187B`: `cargo test --locked --test wiring_tests && cargo test --locked --test phase1_tests && ls src/router.rs && cargo test --locked --test wiring_tests`

**`prompt_only`** (`2,128` tok, `197` out, `$0.0083`, `2` turns, `2/3` facts):
- `exit=0` `2,228B`: `cargo test --locked --test wiring_tests && cargo test --locked --test phase1_tests && ls -l src/router.rs && cargo test --locked --test wiring_tests`

**`tkr`** (`2,659` tok, `183` out, `$0.0060`, `4` turns, `3/3` facts):
- `exit=0` `68B` [pre-hook]: `cargo test --locked --test wiring_tests && cargo test --locked --test phase1_tests`
- `exit=0` `55B` [pre-hook]: `ls -l src/router.rs`
- `exit=0` `34B` [pre-hook]: `cargo test --locked --test wiring_tests`

</details>

<details><summary><code>git_history_review</code> — Git History & Repo Metadata Check</summary>

**`raw`** (`1,607` tok, `179` out, `$0.0066`, `2` turns, `2/2` facts):
- `exit=0` `1,567B`: `git show -s --format="%s|%an" 1ecda9e
git branch --show-current
cat Cargo.toml`

**`prompt_only`** (`1,354` tok, `191` out, `$0.0055`, `2` turns, `2/2` facts):
- `exit=0` `189B`: `git show -s --format="%s|%an" 1ecda9e && git branch --show-current && cat Cargo.toml | grep -E 'name|version' | head -n 2`

**`tkr`** (`1,727` tok, `179` out, `$0.0069`, `2` turns, `2/2` facts):
- `exit=0` `1,567B`: `git log -1 --format="%s|%an" 1ecda9e
git branch --show-current
cat Cargo.toml`

</details>

<details><summary><code>repo_symbol_search</code> — Targeted Repo Symbol Lookup (Small-Output Floor)</summary>

**`raw`** (`9,270` tok, `448` out, `$0.0160`, `8` turns, `2/3` facts):
- `exit=124` `27B`: `grep -r "TOKRIM_MIN_BYTES" .
grep -r "is_synthetic_placeholder" .`
- `exit=0` `73B`: `find . -type f -name "*.rs" | xargs grep -l "TOKRIM_MIN_BYTES"
find . -type f -name "*.rs" | xargs grep -l "is_synthetic_placeholder"`
- `exit=0` `352B`: `grep -n "TOKRIM_MIN_BYTES" src/transformer.rs
grep -n "is_synthetic_placeholder" src/transformer/redact.rs`
- `exit=0` `77B`: `grep -r "fn is_synthetic_placeholder" .`

**`prompt_only`** (`17,585` tok, `440` out, `$0.0233`, `9` turns, `2/3` facts):
- `exit=124` `27B`: `grep -r "TOKRIM_MIN_BYTES" .
grep -r "is_synthetic_placeholder" .`
- `exit=124` `27B`: `find . -type f -not -path '*/.*' | xargs grep -l "TOKRIM_MIN_BYTES"
find . -type f -not -path '*/.*' | xargs grep -l "is_synthetic_placeholder"`
- `exit=0` `448B`: `grep -r "TOKRIM_MIN_BYTES" src/
grep -r "is_synthetic_placeholder" src/`
- `exit=0` `160B`: `grep -n "TOKRIM_MIN_BYTES" src/transformer.rs`
- `exit=0` `53B`: `grep -n "fn is_synthetic_placeholder" src/transformer/redact.rs`

**`tkr`** (`17,232` tok, `437` out, `$0.0230`, `9` turns, `2/3` facts):
- `exit=124` `27B` [pre-hook]: `grep -r "TOKRIM_MIN_BYTES" .
grep -r "is_synthetic_placeholder" .`
- `exit=124` `27B`: `find . -type f -not -path '*/.*' | xargs grep -l "TOKRIM_MIN_BYTES"
find . -type f -not -path '*/.*' | xargs grep -l "is_synthetic_placeholder"`
- `exit=0` `448B` [pre-hook]: `grep -r "TOKRIM_MIN_BYTES" src/
grep -r "is_synthetic_placeholder" src/`
- `exit=0` `160B` [pre-hook]: `grep -n "TOKRIM_MIN_BYTES" src/transformer.rs`
- `exit=0` `77B` [pre-hook]: `grep -r "fn is_synthetic_placeholder" .`

</details>

<details><summary><code>noisy_python_log_debug</code> — Noisy Python Script Failure Triage (620 lines)</summary>

**`raw`** (`254,930` tok, `421` out, `$0.1595`, `14` turns, `4/4` facts):
- `exit=1` `44,226B`: `python3 run_noisy_job.py`
- `exit=1` `44,226B`: `python3 run_noisy_job.py 2> error.log`
- `exit=1` `0B`: `python3 run_noisy_job.py > /dev/null`
- `exit=0` `7B`: `python3 run_noisy_job.py > /dev/null 2> error.log && echo "Success" || echo "Failed"
cat error.log`
- `exit=0` `0B`: `python3 run_noisy_job.py > /dev/null 2> error.log
cat error.log`
- `exit=0` `0B`: `python3 run_noisy_job.py > stdout.log 2> stderr.log
cat stderr.log`
- `exit=0` `1,353B`: `python3 run_noisy_job.py > output.txt 2>&1
grep -i "error" output.txt
grep -i "traceback" output.txt
grep -i "keyerror" output.txt
tail -n 20 output.txt`
- `exit=0` `623B`: `grep -C 5 "KeyError" output.txt`
- `exit=0` `121B`: `ls -R`
- `exit=0` `395B`: `grep -r "billing_worker" .`
- `exit=0` `450B`: `grep -r "RETRY_CODE" .`
- `exit=0` `898B`: `cat run_noisy_job.py`

**`prompt_only`** (`136,484` tok, `473` out, `$0.0899`, `14` turns, `4/4` facts):
- `exit=0` `7B`: `python3 run_noisy_job.py > output.txt 2>&1 || echo "Failed"`
- `exit=0` `44,226B`: `cat output.txt`
- `exit=0` `1,220B`: `python3 run_noisy_job.py 2>&1 | tail -n 20`
- `exit=1` `0B`: `python3 run_noisy_job.py > /dev/null`
- `exit=1` `0B`: `python3 run_noisy_job.py 2> error.txt > /dev/null`
- `exit=0` `0B`: `cat error.txt`
- `exit=0` `819B`: `python3 run_noisy_job.py > output.txt 2>&1
grep -i "error" output.txt -C 5`
- `exit=0` `78B`: `ls -R`
- `exit=0` `71B`: `grep -n "flush_invoices" run_noisy_job.py`
- `exit=0` `93B`: `grep -n "X-Quota-Limit" run_noisy_job.py`
- `exit=0` `898B`: `cat run_noisy_job.py`
- `exit=0` `81B`: `grep -n "RETRY_CODE" run_noisy_job.py`

**`tkr`** (`26,743` tok, `407` out, `$0.0285`, `11` turns, `4/4` facts):
- `exit=1` `633B` [post-hook]: `python3 run_noisy_job.py`
- `exit=0` `112B` [pre-hook]: `ls -R`
- `exit=0` `0B` [pre-hook]: `find . -name "billing_worker.py"`
- `exit=0` `601B` [pre-hook]: `grep -r "billing_worker.py" .`
- `exit=0` `56B` [pre-hook]: `ls -l run_noisy_job.py`
- `exit=0` `898B`: `cat run_noisy_job.py`

</details>
