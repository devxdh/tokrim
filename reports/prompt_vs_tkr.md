# Unconstrained Goal-Oriented Eval: `raw` vs `prompt_only` vs `tkr`

**Updated:** 2026-12-26 14:45 UTC  
**Provider / Model:** `gemini:gemini-3.1-flash-lite-preview` (`temperature=0.0`, `k=1` runs per mode, median reported)  
**Tasks:** 12 unconstrained real-world engineering tasks (no pipe, redirect, or flag bans)

> **Why this eval exists:** Skeptics rightly ask whether a smart prompt telling the model to use `--jq`, `--stat`, `| grep`, and `| head` achieves the same savings as `tkr` without installing any tool. This harness gives every mode complete shell freedom and steelmans `prompt_only` fairly.

## Headline Summary (Sum of Task Medians)

| Mode | Total API Tokens | Cut vs `raw` | 5× Output Tokens | Cache-Aware Est. USD (Claude Sonnet 4 rates) | USD Delta vs `raw` | Median Task USD | Turns | Failed Shells | Pipes/Filters Used | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :---: |
| `raw` | 278,237 | +0.0% | 3,394 | $0.3600 | +0.0% | $0.0141 | 69 | 10 | 15 | **29/33** |
| `prompt_only` | 206,298 | +25.9% | 3,496 | $0.2903 | +19.3% | $0.0131 | 65 | 6 | 18 | **30/33** |
| `tkr` | 85,093 | +69.4% | 3,425 | $0.1457 | +59.5% | $0.0090 | 67 | 7 | 13 | **30/33** |

- **Wilcoxon signed-rank (`tkr` vs `raw` task USD):** `n=11`, `p=0.0145`
- **Wilcoxon signed-rank (`tkr` vs `prompt_only` task USD):** `n=12`, `p=0.1698`
- **Direct `tkr` vs `prompt_only` USD delta:** **+49.8%** (tokens: **+58.8%**)

## Per-Task Breakdown (Median of `k` Runs)

| Task | `raw` Tok (USD) | `prompt_only` Tok (USD) | `tkr` Tok (USD) | `tkr` vs `raw` | `tkr` vs `prompt_only` | Turns (R/P/T) | Fails (R/P/T) | Acc (R/P/T) |
| :--- | ---: | ---: | ---: | ---: | ---: | :---: | :---: | :---: |
| `gh_pr_triage` | 3,680 ($0.0108) | 11,896 ($0.0290) | 3,848 ($0.0096) | +11.2% | +66.9% | 4/7/5 | 1/0/1 | 2/3 · 3/3 · 3/3 |
| `gh_ci_release_audit` | 6,212 ($0.0126) | 5,896 ($0.0119) | 9,362 ($0.0165) | -31.5% | -39.1% | 6/6/8 | 0/1/0 | 3/3 · 3/3 · 3/3 |
| `web_docs_api` | 10,854 ($0.0202) | 7,517 ($0.0163) | 10,820 ($0.0197) | +2.4% | -21.0% | 5/4/5 | 0/0/0 | 3/3 · 3/3 · 3/3 |
| `unknown_json_needle` | 5,008 ($0.0085) | 4,024 ($0.0076) | 5,008 ($0.0085) | +0.0% | -11.4% | 7/5/7 | 0/0/0 | 3/3 · 3/3 · 3/3 |
| `cargo_test_repeat_loop` | 94,021 ($0.1388) | 42,723 ($0.0867) | 18,918 ($0.0235) | +83.1% | +72.9% | 11/6/9 | 5/2/2 | 1/3 · 1/3 · 1/3 |
| `git_history_review` | 1,574 ($0.0063) | 1,321 ($0.0052) | 1,573 ($0.0063) | +0.2% | -22.2% | 2/2/2 | 0/0/0 | 2/2 · 2/2 · 2/2 |
| `repo_symbol_search` | 16,730 ($0.0228) | 17,578 ($0.0232) | 8,734 ($0.0166) | +27.3% | +28.6% | 9/9/8 | 2/2/3 | 2/3 · 2/3 · 2/3 |
| `noisy_python_log_debug` | 122,571 ($0.0858) | 101,336 ($0.0777) | 16,819 ($0.0241) | +71.9% | +69.0% | 12/11/8 | 2/1/1 | 4/4 · 4/4 · 4/4 |
| `holdout_light_edit_check` | 3,052 ($0.0063) | 3,898 ($0.0076) | 3,037 ($0.0061) | +3.6% | +20.3% | 4/4/4 | 0/0/0 | 2/2 · 2/2 · 2/2 |
| `holdout_tabular_cluster_triage` | 3,909 ($0.0139) | 4,111 ($0.0143) | 1,135 ($0.0035) | +74.8% | +75.5% | 2/2/2 | 0/0/0 | 3/3 · 3/3 · 3/3 |
| `holdout_large_diff_review` | 5,485 ($0.0198) | 1,908 ($0.0043) | 1,063 ($0.0032) | +83.8% | +25.2% | 2/3/2 | 0/0/0 | 2/2 · 2/2 · 2/2 |
| `holdout_mixed_script_safety` | 5,141 ($0.0142) | 4,090 ($0.0066) | 4,776 ($0.0081) | +42.7% | -22.9% | 5/6/7 | 0/0/0 | 2/2 · 2/2 · 2/2 |

## Honest Takeaways (Wins, Ties & Losses)

- **Where `tkr` beat `prompt_only` (≥5% USD cheaper):** `gh_pr_triage` (`tkr` +66.9% USD vs `prompt_only`), `cargo_test_repeat_loop` (`tkr` +72.9% USD vs `prompt_only`), `repo_symbol_search` (`tkr` +28.6% USD vs `prompt_only`), `noisy_python_log_debug` (`tkr` +69.0% USD vs `prompt_only`), `holdout_light_edit_check` (`tkr` +20.3% USD vs `prompt_only`), `holdout_tabular_cluster_triage` (`tkr` +75.5% USD vs `prompt_only`), `holdout_large_diff_review` (`tkr` +25.2% USD vs `prompt_only`)
- **Where `prompt_only` beat `tkr` (≥5% USD cheaper):** `gh_ci_release_audit` (`prompt_only` +39.1% cheaper USD than `tkr`), `web_docs_api` (`prompt_only` +21.0% cheaper USD than `tkr`), `unknown_json_needle` (`prompt_only` +11.4% cheaper USD than `tkr`), `git_history_review` (`prompt_only` +22.2% cheaper USD than `tkr`), `holdout_mixed_script_safety` (`prompt_only` +22.9% cheaper USD than `tkr`)
- **Virtual ties (within ±5% USD):** none

## Methodology & Caveats

1. **No artificial handicaps:** Every mode had full shell access (`| grep`, `--jq`, `--stat`, `python3 -c`, `/tmp` redirects). `tkr` used the real compiled `tkr hook claude` (`PreToolUse`, `TOKRIM_HOOK=1`) + `tkr hook post` (`PostToolUse`) binaries.
2. **Model caveat:** This run used `gemini:gemini-3.1-flash-lite-preview`. Frontier coding models (Claude Opus/Sonnet, GPT-5.x) write better one-liner `jq`/`grep` filters than lightweight models, so `prompt_only` may close part of the gap on frontier harnesses. Anyone can reproduce on frontier models with one command:
   ```bash
   ANTHROPIC_API_KEY=... python3 scripts/bench/prompt_baseline_eval.py --provider anthropic --model claude-sonnet-5-6 --runs 3 --out-dir /tmp/peval-claude
   OPENAI_API_KEY=...    python3 scripts/bench/prompt_baseline_eval.py --provider openai --model gpt-6.2-sol --runs 3 --out-dir /tmp/peval-openai
   ```
3. **Billing model:** Using `Claude Sonnet 4 rates` (`$3 / $3.75 / $0.3 / $15` per 1M for uncached input / cache write / cache read / output) with **simulated prefix caching**, so extra turns or verbose filter generation cannot hide behind raw byte counts.

## Full Command Trace (Inspect Every Shell Call)

<details><summary><code>gh_pr_triage</code> — GitHub PR Triage (`asyncapi/generator` #2356)</summary>

**`raw`** (`3,680` tok, `232` out, `$0.0108`, `4` turns, `2/3` facts):
- `exit=1` `67B`: `gh pr view 2356 --repo asyncapi/generator --json title,author,statusCheckRollup,baseRefName --jq '{title: .title, author: .author.login, status: .statusCheckRollup.state, baseBranch: .baseRefName}'`
- `exit=0` `188B`: `gh pr view 2356 --repo asyncapi/generator --json title,author,baseRefName`
- `exit=0` `2,333B`: `gh pr checks 2356 --repo asyncapi/generator`

**`prompt_only`** (`11,896` tok, `711` out, `$0.0290`, `7` turns, `3/3` facts):
- `exit=0` `834B`: `gh pr view 2356 --json title,author,status,headRefName,baseRefName,checksUrl --jq '{title: .title, author: .author.login, status: .status, baseBranch: .baseRefName}'
gh pr diff 2356 --name-only
gh repo view asyncapi/generator --json defaultBranchRef --jq '.defaultBranchRef.name'`
- `exit=0` `325B`: `gh pr view 2356 --json title,author,statusCheckRollup --jq '{title: .title, author: .author.login, status: .statusCheckRollup.state}'
gh pr diff 2356 --name-only
gh repo view asyncapi/generator --json defaultBranchRef --jq '.defaultBranchRef.name'`
- `exit=0` `325B`: `gh pr view 2356 --json title,author,statusCheckRollup
gh pr diff 2356 --name-only
gh repo view asyncapi/generator --json defaultBranchRef --jq '.defaultBranchRef.name'`
- `exit=0` `142B`: `gh pr view 2356 -R asyncapi/generator --json title,author,statusCheckRollup --jq '{title: .title, author: .author.login, status: .statusCheckRollup.state}'
gh pr diff 2356 -R asyncapi/generator --name-only
gh repo view asyncapi/generator --json defaultBranchRef --jq '.defaultBranchRef.name'`
- `exit=0` `142B`: `gh pr view 2356 -R asyncapi/generator --json title,author,statusCheckRollup --jq '{title: .title, author: .author.login, status: .statusCheckRollup.contexts[0].state}'
gh pr diff 2356 -R asyncapi/generator --name-only
gh repo view asyncapi/generator --json defaultBranchRef --jq '.defaultBranchRef.name'`
- `exit=0` `6,582B`: `gh pr view 2356 -R asyncapi/generator --json title,author,statusCheckRollup
gh pr diff 2356 -R asyncapi/generator --name-only
gh repo view asyncapi/generator --json defaultBranchRef --jq '.defaultBranchRef.name'`

**`tkr`** (`3,848` tok, `293` out, `$0.0096`, `5` turns, `3/3` facts):
- `exit=1` `67B`: `gh pr view 2356 --repo asyncapi/generator --json title,author,statusCheckRollup,baseRefName --jq '{title: .title, author: .author.login, status: .statusCheckRollup.state, baseBranch: .baseRefName}'`
- `exit=0` `188B` [pre-hook]: `gh pr view 2356 --repo asyncapi/generator --json title,author,baseRefName`
- `exit=0` `29B` [pre-hook]: `gh pr checks 2356 --repo asyncapi/generator`
- `exit=0` `958B` [pre-hook]: `gh pr diff 2356 --repo asyncapi/generator`

</details>

<details><summary><code>gh_ci_release_audit</code> — GitHub Issue, Repo License & Release Audit</summary>

**`raw`** (`6,212` tok, `445` out, `$0.0126`, `6` turns, `3/3` facts):
- `exit=0` `1,322B`: `gh issue view 2351 -R asyncapi/generator --json title -q .title
gh repo view tokio-rs/tokio --json licenseInfo,defaultBranchRef -q '{license: .licenseInfo.spdxId, branch: .defaultBranchRef.name}'
gh release view 14.1.0 -R BurntSushi/ripgrep --json body -q .body`
- `exit=0` `65B`: `gh repo view tokio-rs/tokio --json licenseInfo`
- `exit=0` `1B`: `gh repo view tokio-rs/tokio --json licenseInfo -q .licenseInfo.spdxId`
- `exit=0` `65B`: `gh repo view tokio-rs/tokio --json licenseInfo`
- `exit=0` `6B`: `curl -s https://api.github.com/repos/tokio-rs/tokio/license | jq .license.spdx_id`

**`prompt_only`** (`5,896` tok, `419` out, `$0.0119`, `6` turns, `3/3` facts):
- `exit=0` `734B`: `gh issue view 2351 -R asyncapi/generator --json title --jq .title
gh repo view tokio-rs/tokio --json licenseInfo,defaultBranchRef --jq '{license: .licenseInfo.spdxId, branch: .defaultBranchRef.name}'
gh release view 14.1.0 -R BurntSushi/ripgrep --json body --jq .body | head -n 10`
- `exit=0` `49B`: `gh repo view tokio-rs/tokio --json licenseInfo --jq .licenseInfo`
- `exit=0` `1B`: `gh repo view tokio-rs/tokio --json licenseInfo --jq .licenseInfo.spdxId`
- `exit=1` `152B`: `# Check the license file directly to confirm SPDX ID if possible
gh api repos/tokio-rs/tokio/contents/LICENSE-MIT`
- `exit=0` `6B`: `gh api repos/tokio-rs/tokio | jq .license.spdx_id`

**`tkr`** (`9,362` tok, `568` out, `$0.0165`, `8` turns, `3/3` facts):
- `exit=0` `1,322B`: `gh issue view 2351 -R asyncapi/generator --json title -q .title
gh repo view tokio-rs/tokio --json licenseInfo,defaultBranchRef -q '{license: .licenseInfo.spdxId, branch: .defaultBranchRef.name}'
gh release view 14.1.0 -R BurntSushi/ripgrep --json body -q .body`
- `exit=0` `65B` [pre-hook]: `gh repo view tokio-rs/tokio --json licenseInfo`
- `exit=0` `1B`: `gh repo view tokio-rs/tokio --json licenseInfo -q .licenseInfo.spdxId`
- `exit=0` `65B` [pre-hook]: `gh repo view tokio-rs/tokio --json licenseInfo`
- `exit=0` `0B`: `# Check if I can get the SPDX ID directly from the license key or name if it's not in the JSON
# Actually, MIT license SPDX ID is MIT.`
- `exit=0` `413B` [pre-hook]: `# Let's verify the license file content to be sure
gh api repos/tokio-rs/tokio/contents/LICENSE`
- `exit=0` `124B`: `curl -s https://raw.githubusercontent.com/tokio-rs/tokio/master/LICENSE | head -n 5`

</details>

<details><summary><code>web_docs_api</code> — Web Docs & Crates.io JSON Research</summary>

**`raw`** (`10,854` tok, `531` out, `$0.0202`, `5` turns, `3/3` facts):
- `exit=0` `5,172B`: `curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -A 20 "crate" | head -n 20
curl -sL "https://crates.io/api/v1/crates/serde_json" | jq '{newest_version: .crate.newest_version, downloads: .crate.downloads}'
curl -sL "https://doc.rust-lang.org/cargo/reference/manifest.html" | grep -A 10 "required" | grep -E "name|version"`
- `exit=0` `20B`: `# Get exported functions for memchr
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -oE 'fn [a-z_]+' | head -n 2`
- `exit=0` `10B`: `# Get more functions to ensure they are distinct
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -oE 'fn [a-z_]+' | sort -u | head -n 5`
- `exit=0` `19B`: `# The previous grep was too restrictive. Let's look for the functions list in the HTML.
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -A 50 "Functions" | grep -oE 'href="fn\.[a-z_]+\.html"' | sed 's/href="fn\.\([a-z_]*\)\.html"/\1/' | head -n 2`

**`prompt_only`** (`7,517` tok, `414` out, `$0.0163`, `4` turns, `3/3` facts):
- `exit=0` `3,973B`: `curl -sL https://docs.rs/memchr/latest/memchr/ | grep -A 20 "crate" | head -n 20
curl -sL https://crates.io/api/v1/crates/serde_json | jq '.crate | {newest_version, downloads}'
curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html | grep -A 10 "required" | grep "name" -A 5`
- `exit=0` `20B`: `# Get memchr functions
curl -sL https://docs.rs/memchr/latest/memchr/ | grep -oE 'fn [a-z_]+' | head -n 2`
- `exit=0` `135B`: `# Try to get functions more reliably
curl -sL https://docs.rs/memchr/latest/memchr/ | grep -oE 'class="fn"[^>]*>[^<]+' | head -n 2`

**`tkr`** (`10,820` tok, `500` out, `$0.0197`, `5` turns, `3/3` facts):
- `exit=0` `5,172B`: `curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -A 20 "crate" | head -n 20
curl -sL "https://crates.io/api/v1/crates/serde_json" | jq '{newest_version: .crate.newest_version, downloads: .crate.downloads}'
curl -sL "https://doc.rust-lang.org/cargo/reference/manifest.html" | grep -A 10 "required" | grep -E "name|version"`
- `exit=0` `20B`: `# Get exported functions for memchr
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -oE 'fn [a-z_]+' | head -n 2`
- `exit=0` `10B`: `# Get more unique functions for memchr
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -oE 'fn [a-z0-9_]+' | sort -u | head -n 5`
- `exit=0` `100B`: `# Try to find functions in the documentation page
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -oE 'href="fn\.[a-z_]+\.html"' | head -n 5`

</details>

<details><summary><code>unknown_json_needle</code> — Unknown-Schema 110 KB JSON Needle Search</summary>

**`raw`** (`5,008` tok, `222` out, `$0.0085`, `7` turns, `3/3` facts):
- `exit=0` `23B`: `ls -F`
- `exit=0` `58B`: `ls -l fleet_dump.json`
- `exit=0` `529B`: `head -n 20 fleet_dump.json`
- `exit=0` `334B`: `grep -C 5 "degraded" fleet_dump.json`

**`prompt_only`** (`4,024` tok, `175` out, `$0.0076`, `5` turns, `3/3` facts):
- `exit=0` `23B`: `ls -F`
- `exit=0` `529B`: `head -n 20 fleet_dump.json`
- `exit=0` `34B`: `grep -r "degraded" fleet_dump.json`
- `exit=0` `570B`: `grep -B 10 -A 10 '"status": "degraded"' fleet_dump.json`

**`tkr`** (`5,008` tok, `222` out, `$0.0085`, `7` turns, `3/3` facts):
- `exit=0` `23B` [pre-hook]: `ls -F`
- `exit=0` `58B` [pre-hook]: `ls -l fleet_dump.json`
- `exit=0` `529B`: `head -n 20 fleet_dump.json`
- `exit=0` `334B` [pre-hook]: `grep -C 5 "degraded" fleet_dump.json`

</details>

<details><summary><code>cargo_test_repeat_loop</code> — Cargo Test & Repeat-Verify Loop</summary>

**`raw`** (`94,021` tok, `501` out, `$0.1388`, `11` turns, `1/3` facts):
- `exit=101` `136B`: `cargo test --locked --test wiring_tests && cargo test --locked --test phase1_tests && ls src/router.rs && cargo test --locked --test wiring_tests`
- `exit=0` `348B`: `ls -F`
- `exit=0` `43B`: `ls tests/`
- `exit=0` `229B`: `ls src/`
- `exit=1` `225B`: `cargo test --list`
- `exit=0` `18,577B`: `cargo test -- --list`
- `exit=101` `23,890B`: `cargo test --test live_integration_tests && cargo test --test offline`
- `exit=0` `216B`: `ls -R tests/fixtures/`
- `exit=101` `22,981B`: `cargo test --test offline -- --test-threads=1`
- `exit=101` `23,890B`: `cargo test --test live_integration_tests && cargo test --test offline && ls src/router.rs && cargo test --test live_integration_tests`

**`prompt_only`** (`42,723` tok, `352` out, `$0.0867`, `6` turns, `1/3` facts):
- `exit=101` `136B`: `cargo test --locked --test wiring_tests && cargo test --locked --test phase1_tests && ls -l src/router.rs && cargo test --locked --test wiring_tests`
- `exit=1` `225B`: `cargo test --list --locked`
- `exit=0` `18,787B`: `cargo test --locked -- --list`
- `exit=0` `20,556B`: `cargo test --locked --test live_integration_tests && cargo test --locked --test offline`
- `exit=0` `19,702B`: `ls -l src/router.rs && cargo test --locked --test offline`

**`tkr`** (`18,918` tok, `403` out, `$0.0235`, `9` turns, `1/3` facts):
- `exit=101` `136B` [pre-hook]: `cargo test --locked --test wiring_tests && cargo test --locked --test phase1_tests && ls src/router.rs && cargo test --locked --test wiring_tests`
- `exit=1` `225B` [pre-hook]: `cargo test --list --locked`
- `exit=0` `5,281B` [post-hook]: `cargo test -- --list`
- `exit=0` `14B` [pre-hook]: `ls src/router.rs`
- `exit=0` `43B` [pre-hook]: `ls tests/`
- `exit=0` `54B` [pre-hook]: `ls tests/offline/`
- `exit=0` `607B` [pre-hook]: `cargo test --locked --test live_integration_tests && cargo test --locked --test offline`
- `exit=0` `664B` [pre-hook]: `cargo test --locked --test live_integration_tests && cargo test --locked --test offline && ls src/router.rs && cargo test --locked --test live_integration_tests`

</details>

<details><summary><code>git_history_review</code> — Git History & Repo Metadata Check</summary>

**`raw`** (`1,574` tok, `162` out, `$0.0063`, `2` turns, `2/2` facts):
- `exit=0` `1,529B`: `git show -s --format="%s|%an" 1ecda9e
git branch --show-current
cat Cargo.toml`

**`prompt_only`** (`1,321` tok, `174` out, `$0.0052`, `2` turns, `2/2` facts):
- `exit=0` `151B`: `git show -s --format="%s|%an" 1ecda9e && git branch --show-current && cat Cargo.toml | grep -E 'name|version' | head -n 2`

**`tkr`** (`1,573` tok, `161` out, `$0.0063`, `2` turns, `2/2` facts):
- `exit=0` `1,529B`: `git show -s --format="%s|%an" 1ecda9e
git branch --show-current
cat Cargo.toml`

</details>

<details><summary><code>repo_symbol_search</code> — Targeted Repo Symbol Lookup (Small-Output Floor)</summary>

**`raw`** (`16,730` tok, `437` out, `$0.0228`, `9` turns, `2/3` facts):
- `exit=124` `27B`: `grep -r "TOKRIM_MIN_BYTES" .
grep -r "is_synthetic_placeholder" .`
- `exit=124` `27B`: `find . -type f -not -path '*/.*' | xargs grep -l "TOKRIM_MIN_BYTES"
find . -type f -not -path '*/.*' | xargs grep -l "is_synthetic_placeholder"`
- `exit=0` `448B`: `grep -r "TOKRIM_MIN_BYTES" src/
grep -r "is_synthetic_placeholder" src/`
- `exit=0` `160B`: `grep -n "TOKRIM_MIN_BYTES" src/transformer.rs`
- `exit=0` `165B`: `grep -r "fn is_synthetic_placeholder" .`

**`prompt_only`** (`17,578` tok, `435` out, `$0.0232`, `9` turns, `2/3` facts):
- `exit=124` `27B`: `grep -r "TOKRIM_MIN_BYTES" .
grep -r "is_synthetic_placeholder" .`
- `exit=124` `27B`: `find . -type f -not -path '*/.*' | xargs grep -l "TOKRIM_MIN_BYTES"
find . -type f -not -path '*/.*' | xargs grep -l "is_synthetic_placeholder"`
- `exit=0` `448B`: `grep -r "TOKRIM_MIN_BYTES" src/
grep -r "is_synthetic_placeholder" src/`
- `exit=0` `160B`: `grep -n "TOKRIM_MIN_BYTES" src/transformer.rs`
- `exit=0` `75B`: `grep -r "fn is_synthetic_placeholder" src/`

**`tkr`** (`8,734` tok, `428` out, `$0.0166`, `8` turns, `2/3` facts):
- `exit=124` `27B` [pre-hook]: `grep -r "TOKRIM_MIN_BYTES" .
grep -r "is_synthetic_placeholder" .`
- `exit=0` `96B`: `find . -type f -name "*.rs" | xargs grep -l "TOKRIM_MIN_BYTES"
find . -type f -name "*.rs" | xargs grep -l "is_synthetic_placeholder"`
- `exit=1` `160B` [pre-hook]: `grep -n "TOKRIM_MIN_BYTES" src/transformer.rs
grep -n "is_synthetic_placeholder" src/transformer.rs`
- `exit=124` `27B` [pre-hook]: `grep -r "TOKRIM_MIN_BYTES" .
grep -r "is_synthetic_placeholder" .`
- `exit=0` `448B` [pre-hook]: `grep -r "TOKRIM_MIN_BYTES" src/
grep -r "is_synthetic_placeholder" src/`

</details>

<details><summary><code>noisy_python_log_debug</code> — Noisy Python Script Failure Triage (620 lines)</summary>

**`raw`** (`122,571` tok, `520` out, `$0.0858`, `12` turns, `4/4` facts):
- `exit=1` `44,226B`: `python3 run_noisy_job.py`
- `exit=0` `1,220B`: `python3 run_noisy_job.py 2>&1 | tail -n 20`
- `exit=1` `0B`: `python3 run_noisy_job.py > /dev/null`
- `exit=0` `7B`: `python3 run_noisy_job.py 2> error.log > /dev/null && echo "Success" || echo "Failed"
cat error.log`
- `exit=0` `0B`: `python3 run_noisy_job.py > /dev/null 2> error.log
cat error.log`
- `exit=0` `765B`: `python3 run_noisy_job.py > output.log 2>&1
grep -C 5 "Traceback" output.log`
- `exit=0` `78B`: `ls -R`
- `exit=0` `241B`: `grep -r "billing_worker" .`
- `exit=0` `898B`: `cat run_noisy_job.py`
- `exit=0` `0B`: `# The user asked for the exact user source file and line number where it raised, the missing key name, and the RETRY_CODE value.
# Based on the script:
# File: src/billing_worker.py
# Line: 42
# Missing key: 'X-Quota-Limit'
# RETRY_CODE: E_QUOTA_77`

**`prompt_only`** (`101,336` tok, `413` out, `$0.0777`, `11` turns, `4/4` facts):
- `exit=0` `7B`: `python3 run_noisy_job.py > output.txt 2>&1 || echo "Failed"`
- `exit=0` `44,226B`: `cat output.txt`
- `exit=1` `0B`: `python3 run_noisy_job.py > output_full.txt 2>&1`
- `exit=0` `1,220B`: `tail -n 20 output_full.txt`
- `exit=0` `765B`: `python3 run_noisy_job.py 2>&1 | grep -C 5 "Traceback"`
- `exit=0` `84B`: `ls -R`
- `exit=0` `71B`: `grep -n "flush_invoices" run_noisy_job.py`
- `exit=0` `898B`: `cat run_noisy_job.py`
- `exit=0` `0B`: `# The script itself prints the traceback.
# The user source file is "src/billing_worker.py"
# The line number is 42
# The missing key name is "X-Quota-Limit"
# The RETRY_CODE is "E_QUOTA_77"`

**`tkr`** (`16,819` tok, `425` out, `$0.0241`, `8` turns, `4/4` facts):
- `exit=1` `660B` [post-hook]: `python3 run_noisy_job.py`
- `exit=0` `121B` [pre-hook]: `ls -R`

</details>

<details><summary><code>holdout_light_edit_check</code> — [Holdout] Light-Touch Repo Metadata Check (0%-Overhead Gate)</summary>

**`raw`** (`3,052` tok, `106` out, `$0.0063`, `4` turns, `2/2` facts):
- `exit=0` `348B`: `ls -F`
- `exit=0` `556B`: `git status`

**`prompt_only`** (`3,898` tok, `101` out, `$0.0076`, `4` turns, `2/2` facts):
- `exit=0` `348B`: `ls -F`
- `exit=0` `1,413B`: `cat Cargo.toml`
- `exit=0` `561B`: `git status && git branch --show-current`

**`tkr`** (`3,037` tok, `91` out, `$0.0061`, `4` turns, `2/2` facts):
- `exit=0` `348B` [pre-hook]: `ls -F`
- `exit=0` `556B` [pre-hook]: `git status`

</details>

<details><summary><code>holdout_tabular_cluster_triage</code> — [Holdout] Custom 120-Row Tabular CLI Triage</summary>

**`raw`** (`3,909` tok, `54` out, `$0.0139`, `2` turns, `3/3` facts):
- `exit=0` `9,809B`: `python3 cluster_status.py`

**`prompt_only`** (`4,111` tok, `54` out, `$0.0143`, `2` turns, `3/3` facts):
- `exit=0` `9,809B`: `python3 cluster_status.py`

**`tkr`** (`1,135` tok, `54` out, `$0.0035`, `2` turns, `3/3` facts):
- `exit=0` `698B` [post-hook]: `python3 cluster_status.py`

</details>

<details><summary><code>holdout_large_diff_review</code> — [Holdout] Large Lockfile + Source Git Diff Review</summary>

**`raw`** (`5,485` tok, `51` out, `$0.0198`, `2` turns, `2/2` facts):
- `exit=0` `8,706B`: `git diff`

**`prompt_only`** (`1,908` tok, `75` out, `$0.0043`, `3` turns, `2/2` facts):
- `exit=0` `158B`: `git diff --stat`
- `exit=0` `244B`: `git diff src/config.rs`

**`tkr`** (`1,063` tok, `51` out, `$0.0032`, `2` turns, `2/2` facts):
- `exit=0` `374B` [pre-hook]: `git diff`

</details>

<details><summary><code>holdout_mixed_script_safety</code> — [Holdout] Mixed-Output Compound Script (Tier-B Safety)</summary>

**`raw`** (`5,141` tok, `133` out, `$0.0142`, `5` turns, `2/2` facts):
- `exit=0` `20B`: `ls -F`
- `exit=0` `13B`: `ls -F dump_env.txt`
- `exit=0` `6,843B`: `cat dump_env.txt`

**`prompt_only`** (`4,090` tok, `173` out, `$0.0066`, `6` turns, `2/2` facts):
- `exit=0` `20B`: `ls -F`
- `exit=0` `53B`: `ls -l dump_env.txt`
- `exit=0` `38B`: `grep "CRITICAL_RATE_LIMIT" dump_env.txt`
- `exit=0` `58B`: `grep "feature_flag_74" dump_env.txt`

**`tkr`** (`4,776` tok, `229` out, `$0.0081`, `7` turns, `2/2` facts):
- `exit=0` `20B` [pre-hook]: `ls -F`
- `exit=0` `13B` [pre-hook]: `ls -F dump_env.txt`
- `exit=0` `485B` [post-hook]: `cat dump_env.txt`
- `exit=0` `96B` [pre-hook]: `grep "CRITICAL_RATE_LIMIT" dump_env.txt
grep "feature_flag_74" dump_env.txt`

</details>
