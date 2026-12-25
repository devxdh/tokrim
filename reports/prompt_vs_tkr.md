# Unconstrained Goal-Oriented Eval: `raw` vs `prompt_only` vs `tkr`

**Updated:** 2026-12-25 13:11 UTC  
**Provider / Model:** `gemini:gemini-3.1-flash-lite-preview` (`temperature=0.0`, `k=3` runs per mode, median reported)  
**Tasks:** 12 unconstrained real-world engineering tasks (ZERO pipe, redirect, or flag bans)

> **Why this eval exists:** Skeptics rightly ask whether a smart prompt telling the model to use `--jq`, `--stat`, `| grep`, and `| head` achieves the same savings as `tkr` without installing any tool. This harness gives every mode complete shell freedom and steelmans `prompt_only` fairly.

## Headline Summary (Sum of Task Medians)

| Mode | Total API Tokens | Cut vs `raw` | 5× Output Tokens | Cache-Aware Est. USD (Claude Sonnet 4 rates) | USD Delta vs `raw` | Median Task USD | Turns | Failed Shells | Pipes/Filters Used | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :---: |
| `raw` | 302,403 | +0.0% | 3,263 | $0.2998 | +0.0% | $0.0142 | 63 | 7 | 16 | **28/33** |
| `prompt_only` | 198,031 | +34.5% | 3,489 | $0.2339 | +22.0% | $0.0108 | 64 | 4 | 22 | **33/33** |
| `tkr` | 74,470 | +75.4% | 3,243 | $0.1317 | +56.1% | $0.0083 | 63 | 3 | 17 | **32/33** |

- **Wilcoxon signed-rank (`tkr` vs `raw` task USD):** `n=10`, `p=0.1536`
- **Wilcoxon signed-rank (`tkr` vs `prompt_only` task USD):** `n=12`, `p=0.4561`
- **Direct `tkr` vs `prompt_only` USD delta:** **+43.7%** (tokens: **+62.4%**)

## Per-Task Breakdown (Median of `k` Runs)

| Task | `raw` Tok (USD) | `prompt_only` Tok (USD) | `tkr` Tok (USD) | `tkr` vs `raw` | `tkr` vs `prompt_only` | Turns (R/P/T) | Fails (R/P/T) | Acc (R/P/T) |
| :--- | ---: | ---: | ---: | ---: | ---: | :---: | :---: | :---: |
| `gh_pr_triage` | 3,723 ($0.0114) | 11,884 ($0.0288) | 3,848 ($0.0096) | +16.2% | +66.7% | 4/7/5 | 1/0/1 | 3/3 · 3/3 · 3/3 |
| `gh_ci_release_audit` | 7,569 ($0.0181) | 8,261 ($0.0138) | 7,581 ($0.0183) | -1.0% | -32.3% | 6/8/6 | 0/0/0 | 3/3 · 3/3 · 3/3 |
| `web_docs_api` | 16,615 ($0.0249) | 10,071 ($0.0190) | 19,957 ($0.0274) | -10.2% | -44.1% | 7/5/8 | 0/0/0 | 3/3 · 3/3 · 3/3 |
| `unknown_json_needle` | 5,269 ($0.0091) | 4,024 ($0.0076) | 15,119 ($0.0189) | -106.8% | -148.7% | 7/5/9 | 0/0/0 | 3/3 · 3/3 · 3/3 |
| `cargo_test_repeat_loop` | 1,828 ($0.0069) | 2,079 ($0.0077) | 1,154 ($0.0046) | +33.5% | +40.4% | 2/2/2 | 0/0/0 | 3/3 · 3/3 · 3/3 |
| `git_history_review` | 1,607 ($0.0066) | 1,354 ($0.0055) | 1,607 ($0.0066) | +0.0% | -21.2% | 2/2/2 | 0/0/0 | 2/2 · 2/2 · 2/2 |
| `repo_symbol_search` | 8,915 ($0.0152) | 26,347 ($0.0359) | 6,882 ($0.0139) | +8.9% | +61.4% | 8/10/7 | 1/2/1 | 2/3 · 3/3 · 2/3 |
| `noisy_python_log_debug` | 239,252 ($0.1527) | 122,721 ($0.0856) | 8,779 ($0.0120) | +92.1% | +86.0% | 14/13/9 | 5/2/1 | 0/4 · 4/4 · 4/4 |
| `holdout_light_edit_check` | 3,072 ($0.0066) | 3,465 ($0.0069) | 3,072 ($0.0066) | +0.0% | +4.4% | 4/4/4 | 0/0/0 | 2/2 · 2/2 · 2/2 |
| `holdout_tabular_cluster_triage` | 3,909 ($0.0139) | 4,111 ($0.0143) | 1,136 ($0.0035) | +74.7% | +75.5% | 2/2/2 | 0/0/0 | 3/3 · 3/3 · 3/3 |
| `holdout_large_diff_review` | 5,485 ($0.0198) | 1,908 ($0.0043) | 1,063 ($0.0032) | +83.8% | +25.0% | 2/3/2 | 0/0/0 | 2/2 · 2/2 · 2/2 |
| `holdout_mixed_script_safety` | 5,159 ($0.0145) | 1,806 ($0.0044) | 4,272 ($0.0070) | +51.4% | -59.4% | 5/3/7 | 0/0/0 | 2/2 · 2/2 · 2/2 |

## Honest Takeaways (Wins, Ties & Losses)

- **Where `tkr` beat `prompt_only` (≥5% USD cheaper):** `gh_pr_triage` (`tkr` +66.7% USD vs `prompt_only`), `cargo_test_repeat_loop` (`tkr` +40.4% USD vs `prompt_only`), `repo_symbol_search` (`tkr` +61.4% USD vs `prompt_only`), `noisy_python_log_debug` (`tkr` +86.0% USD vs `prompt_only`), `holdout_tabular_cluster_triage` (`tkr` +75.5% USD vs `prompt_only`), `holdout_large_diff_review` (`tkr` +25.0% USD vs `prompt_only`)
- **Where `prompt_only` beat `tkr` (≥5% USD cheaper):** `gh_ci_release_audit` (`prompt_only` +32.3% cheaper USD than `tkr`), `web_docs_api` (`prompt_only` +44.1% cheaper USD than `tkr`), `unknown_json_needle` (`prompt_only` +148.7% cheaper USD than `tkr`), `git_history_review` (`prompt_only` +21.2% cheaper USD than `tkr`), `holdout_mixed_script_safety` (`prompt_only` +59.4% cheaper USD than `tkr`)
- **Virtual ties (within ±5% USD):** `holdout_light_edit_check` (within ±5% USD)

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

**`raw`** (`3,723` tok, `275` out, `$0.0114`, `4` turns, `3/3` facts):
- `exit=1` `67B`: `gh pr view 2356 --repo asyncapi/generator --json title,author,statusCheckRollup,baseRefName --jq '{title: .title, author: .author.login, status: .statusCheckRollup.state, baseBranch: .baseRefName}'`
- `exit=0` `188B`: `gh pr view 2356 --repo asyncapi/generator --json title,author,baseRefName`
- `exit=0` `2,333B`: `gh pr checks 2356 --repo asyncapi/generator`

**`prompt_only`** (`11,884` tok, `699` out, `$0.0288`, `7` turns, `3/3` facts):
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

**`raw`** (`7,569` tok, `482` out, `$0.0181`, `6` turns, `3/3` facts):
- `exit=0` `1,322B`: `gh issue view 2351 -R asyncapi/generator --json title -q .title
gh repo view tokio-rs/tokio --json licenseInfo,defaultBranchRef -q '{license: .licenseInfo.spdxId, branch: .defaultBranchRef.name}'
gh release view 14.1.0 -R BurntSushi/ripgrep --json body -q .body`
- `exit=0` `65B`: `gh repo view tokio-rs/tokio --json licenseInfo`
- `exit=0` `1B`: `gh repo view tokio-rs/tokio --json licenseInfo -q .licenseInfo.spdxId`
- `exit=0` `65B`: `gh repo view tokio-rs/tokio --json licenseInfo`
- `exit=0` `2,346B`: `# Check the license file directly to confirm SPDX ID if possible
gh api repos/tokio-rs/tokio/license`

**`prompt_only`** (`8,261` tok, `479` out, `$0.0138`, `8` turns, `3/3` facts):
- `exit=0` `734B`: `gh issue view 2351 -R asyncapi/generator --json title --jq .title
gh repo view tokio-rs/tokio --json licenseInfo,defaultBranchRef --jq '{license: .licenseInfo.spdxId, branch: .defaultBranchRef.name}'
gh release view 14.1.0 -R BurntSushi/ripgrep --json body --jq .body | head -n 10`
- `exit=0` `49B`: `gh repo view tokio-rs/tokio --json licenseInfo --jq .licenseInfo`
- `exit=0` `1B`: `gh repo view tokio-rs/tokio --json licenseInfo --jq .licenseInfo.spdxId`
- `exit=0` `4B`: `gh repo view tokio-rs/tokio --json licenseInfo --jq .licenseInfo.key`
- `exit=0` `65B`: `gh repo view tokio-rs/tokio --json licenseInfo`
- `exit=0` `1B`: `gh repo view tokio-rs/tokio --json licenseInfo --jq .licenseInfo.spdxId`
- `exit=0` `4B`: `# Check if I can get the license file directly to confirm SPDX
gh api repos/tokio-rs/tokio/license --jq .license.spdx_id`

**`tkr`** (`7,581` tok, `494` out, `$0.0183`, `6` turns, `3/3` facts):
- `exit=0` `1,322B`: `gh issue view 2351 -R asyncapi/generator --json title -q .title
gh repo view tokio-rs/tokio --json licenseInfo,defaultBranchRef -q '{license: .licenseInfo.spdxId, branch: .defaultBranchRef.name}'
gh release view 14.1.0 -R BurntSushi/ripgrep --json body -q .body`
- `exit=0` `65B` [pre-hook]: `gh repo view tokio-rs/tokio --json licenseInfo`
- `exit=0` `1B`: `gh repo view tokio-rs/tokio --json licenseInfo -q .licenseInfo.spdxId`
- `exit=0` `65B` [pre-hook]: `gh repo view tokio-rs/tokio --json licenseInfo`
- `exit=0` `2,346B`: `# Check the license file directly to confirm SPDX ID if possible
gh api repos/tokio-rs/tokio/license`

</details>

<details><summary><code>web_docs_api</code> — Web Docs & Crates.io JSON Research</summary>

**`raw`** (`16,615` tok, `679` out, `$0.0249`, `7` turns, `3/3` facts):
- `exit=0` `5,172B`: `curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -A 20 "crate" | head -n 20
curl -sL "https://crates.io/api/v1/crates/serde_json" | jq '{newest_version: .crate.newest_version, downloads: .crate.downloads}'
curl -sL "https://doc.rust-lang.org/cargo/reference/manifest.html" | grep -A 10 "required" | grep -E "name|version"`
- `exit=0` `20B`: `# Get exported functions for memchr
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -oE 'fn [a-z_]+' | head -n 2`
- `exit=0` `10B`: `# Try to get more distinct functions
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -oE 'fn [a-z0-9_]+' | sort -u | head -n 5`
- `exit=0` `19B`: `# The previous grep was too restrictive. Let's look for the functions list in the HTML.
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -A 50 "Functions" | grep -oE 'href="fn\.[a-z_]+\.html"' | sed 's/href="fn\.\(.*\)\.html"/\1/' | head -n 2`
- `exit=0` `0B`: `# Re-verify serde_json
curl -sL "https://crates.io/api/v1/crates/serde_json" | jq '{newest_version: .crate.newest_version, downloads: .crate.downloads}'`
- `exit=0` `61B`: `# Check if the API requires a User-Agent
curl -sL -H "User-Agent: my-agent" "https://crates.io/api/v1/crates/serde_json" | jq '{newest_version: .crate.newest_version, downloads: .crate.downloads}'`

**`prompt_only`** (`10,071` tok, `500` out, `$0.0190`, `5` turns, `3/3` facts):
- `exit=0` `3,973B`: `curl -sL https://docs.rs/memchr/latest/memchr/ | grep -A 20 "crate" | head -n 20
curl -sL https://crates.io/api/v1/crates/serde_json | jq '.crate | {newest_version, downloads}'
curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html | grep -A 10 "required" | grep "name" -A 5`
- `exit=0` `20B`: `# Get memchr functions
curl -sL https://docs.rs/memchr/latest/memchr/ | grep -oE 'fn [a-z_]+' | head -n 2`
- `exit=0` `10B`: `# Get memchr functions more accurately
curl -sL https://docs.rs/memchr/latest/memchr/ | grep -oE 'fn [a-zA-Z0-9_]+' | sort -u | head -n 5`
- `exit=0` `364B`: `# Try to find functions in the memchr docs
curl -sL https://docs.rs/memchr/latest/memchr/ | grep -oE 'class="fn"[^>]*>[^<]+' | sed 's/<[^>]*>//g' | head -n 5`

**`tkr`** (`19,957` tok, `731` out, `$0.0274`, `8` turns, `3/3` facts):
- `exit=0` `5,172B`: `curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -A 20 "crate" | head -n 20
curl -sL "https://crates.io/api/v1/crates/serde_json" | jq '{newest_version: .crate.newest_version, downloads: .crate.downloads}'
curl -sL "https://doc.rust-lang.org/cargo/reference/manifest.html" | grep -A 10 "required" | grep -E "name|version"`
- `exit=0` `50B`: `# Get memchr functions
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -oE 'fn [a-z_]+' | head -n 5`
- `exit=0` `10B`: `# Get memchr functions more accurately
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -oE 'fn [a-z0-9_]+' | sort -u`
- `exit=0` `10B`: `# Try to find functions in the documentation page
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -A 50 "Functions" | grep -oE 'fn [a-z0-9_]+' | sort -u`
- `exit=0` `364B`: `# Try to find functions by looking at the HTML structure
curl -sL "https://docs.rs/memchr/latest/memchr/" | grep -oE 'class="fn"[^>]*>[^<]+' | sed 's/<[^>]*>//g' | sort -u | head -n 5`
- `exit=0` `0B`: `# Get serde_json info
curl -sL "https://crates.io/api/v1/crates/serde_json" | jq '{newest_version: .crate.newest_version, downloads: .crate.downloads}'`
- `exit=0` `61B`: `# Check if the API requires a User-Agent
curl -sL -H "User-Agent: my-agent" "https://crates.io/api/v1/crates/serde_json" | jq '{newest_version: .crate.newest_version, downloads: .crate.downloads}'`

</details>

<details><summary><code>unknown_json_needle</code> — Unknown-Schema 110 KB JSON Needle Search</summary>

**`raw`** (`5,269` tok, `231` out, `$0.0091`, `7` turns, `3/3` facts):
- `exit=0` `23B`: `ls -F`
- `exit=0` `58B`: `ls -l fleet_dump.json`
- `exit=0` `529B`: `head -n 20 fleet_dump.json`
- `exit=0` `334B`: `grep -C 5 "degraded" fleet_dump.json`
- `exit=0` `370B`: `grep -A 10 "node-c17-19" fleet_dump.json`

**`prompt_only`** (`4,024` tok, `175` out, `$0.0076`, `5` turns, `3/3` facts):
- `exit=0` `23B`: `ls -F`
- `exit=0` `529B`: `head -n 20 fleet_dump.json`
- `exit=0` `34B`: `grep -r "degraded" fleet_dump.json`
- `exit=0` `570B`: `grep -B 10 -A 10 '"status": "degraded"' fleet_dump.json`

**`tkr`** (`15,119` tok, `295` out, `$0.0189`, `9` turns, `3/3` facts):
- `exit=0` `23B` [pre-hook]: `ls -F`
- `exit=0` `46B` [pre-hook]: `ls -F
ls -F ./`
- `exit=0` `4,150B` [post-hook]: `cat fleet_dump.json`
- `exit=0` `125B` [pre-hook]: `grep -r "degraded" .`
- `exit=0` `334B` [pre-hook]: `grep -C 5 "degraded" ./spill/post_bash-9f2072edb3233177.raw`
- `exit=0` `334B` [pre-hook]: `grep -C 5 "degraded" ./fleet_dump.json`
- `exit=0` `341B` [pre-hook]: `grep -A 10 "degraded" ./fleet_dump.json`

</details>

<details><summary><code>cargo_test_repeat_loop</code> — Cargo Test & Repeat-Verify Loop</summary>

**`raw`** (`1,828` tok, `139` out, `$0.0069`, `2` turns, `3/3` facts):
- `exit=0` `2,187B`: `cargo test --locked --test wiring_tests && cargo test --locked --test phase1_tests && ls src/router.rs && cargo test --locked --test wiring_tests`

**`prompt_only`** (`2,079` tok, `158` out, `$0.0077`, `2` turns, `3/3` facts):
- `exit=0` `2,228B`: `cargo test --locked --test wiring_tests && cargo test --locked --test phase1_tests && ls -l src/router.rs && cargo test --locked --test wiring_tests`

**`tkr`** (`1,154` tok, `157` out, `$0.0046`, `2` turns, `3/3` facts):
- `exit=0` `116B` [pre-hook]: `cargo test --locked --test wiring_tests && cargo test --locked --test phase1_tests && ls src/router.rs && cargo test --locked --test wiring_tests`

</details>

<details><summary><code>git_history_review</code> — Git History & Repo Metadata Check</summary>

**`raw`** (`1,607` tok, `179` out, `$0.0066`, `2` turns, `2/2` facts):
- `exit=0` `1,567B`: `git show -s --format="%s|%an" 1ecda9e
git branch --show-current
cat Cargo.toml`

**`prompt_only`** (`1,354` tok, `191` out, `$0.0055`, `2` turns, `2/2` facts):
- `exit=0` `189B`: `git show -s --format="%s|%an" 1ecda9e && git branch --show-current && cat Cargo.toml | grep -E 'name|version' | head -n 2`

**`tkr`** (`1,607` tok, `179` out, `$0.0066`, `2` turns, `2/2` facts):
- `exit=0` `1,567B`: `git show -s --format="%s|%an" 1ecda9e
git branch --show-current
cat Cargo.toml`

</details>

<details><summary><code>repo_symbol_search</code> — Targeted Repo Symbol Lookup (Small-Output Floor)</summary>

**`raw`** (`8,915` tok, `413` out, `$0.0152`, `8` turns, `2/3` facts):
- `exit=124` `27B`: `grep -r "TOKRIM_MIN_BYTES" .
grep -r "is_synthetic_placeholder" .`
- `exit=0` `73B`: `find . -type f -name "*.rs" | xargs grep -l "TOKRIM_MIN_BYTES"
find . -type f -name "*.rs" | xargs grep -l "is_synthetic_placeholder"`
- `exit=0` `352B`: `grep -n "TOKRIM_MIN_BYTES" src/transformer.rs
grep -n "is_synthetic_placeholder" src/transformer/redact.rs`
- `exit=0` `373B`: `grep -r "fn is_synthetic_placeholder" .`

**`prompt_only`** (`26,347` tok, `475` out, `$0.0359`, `10` turns, `3/3` facts):
- `exit=124` `27B`: `grep -r "TOKRIM_MIN_BYTES" .
grep -r "is_synthetic_placeholder" .`
- `exit=124` `27B`: `find . -type f -not -path '*/.*' | xargs grep -l "TOKRIM_MIN_BYTES"
find . -type f -not -path '*/.*' | xargs grep -l "is_synthetic_placeholder"`
- `exit=0` `448B`: `grep -r "TOKRIM_MIN_BYTES" src/
grep -r "is_synthetic_placeholder" src/`
- `exit=0` `160B`: `grep -n "TOKRIM_MIN_BYTES" src/transformer.rs`
- `exit=0` `6,135B`: `grep -r "is_synthetic_placeholder" .`

**`tkr`** (`6,882` tok, `390` out, `$0.0139`, `7` turns, `2/3` facts):
- `exit=124` `27B` [pre-hook]: `grep -r "TOKRIM_MIN_BYTES" .
grep -r "is_synthetic_placeholder" .`
- `exit=0` `73B`: `find . -type f -name "*.rs" | xargs grep -l "TOKRIM_MIN_BYTES"
find . -type f -name "*.rs" | xargs grep -l "is_synthetic_placeholder"`
- `exit=0` `352B` [pre-hook]: `grep -n "TOKRIM_MIN_BYTES" src/transformer.rs
grep -n "is_synthetic_placeholder" src/transformer/redact.rs`
- `exit=0` `258B` [pre-hook]: `grep -r "is_synthetic_placeholder" src/`

</details>

<details><summary><code>noisy_python_log_debug</code> — Noisy Python Script Failure Triage (620 lines)</summary>

**`raw`** (`239,252` tok, `487` out, `$0.1527`, `14` turns, `0/4` facts):
- `exit=1` `44,226B`: `python3 run_noisy_job.py`
- `exit=0` `1,220B`: `python3 run_noisy_job.py 2>&1 | tail -n 20`
- `exit=1` `0B`: `python3 run_noisy_job.py > /dev/null`
- `exit=1` `44,226B`: `python3 run_noisy_job.py 2> error.log`
- `exit=1` `0B`: `python3 run_noisy_job.py > /dev/null 2> error.log`
- `exit=0` `7B`: `python3 run_noisy_job.py > /dev/null 2> error.log && echo "Success" || echo "Failed"`
- `exit=0` `47B`: `ls -l error.log`
- `exit=1` `0B`: `python3 run_noisy_job.py > output.log 2>&1`
- `exit=0` `1,220B`: `tail -n 20 output.log`
- `exit=0` `765B`: `grep -C 5 "Traceback" output.log`
- `exit=0` `99B`: `ls -R`

**`prompt_only`** (`122,721` tok, `461` out, `$0.0856`, `13` turns, `4/4` facts):
- `exit=0` `7B`: `python3 run_noisy_job.py > output.txt 2>&1 || echo "Failed"`
- `exit=0` `44,226B`: `cat output.txt`
- `exit=1` `0B`: `python3 run_noisy_job.py > output_err.txt 2>&1`
- `exit=1` `0B`: `python3 run_noisy_job.py 2> error.txt > /dev/null`
- `exit=0` `0B`: `cat error.txt`
- `exit=0` `1,220B`: `python3 run_noisy_job.py > /tmp/out.txt 2>&1
tail -n 20 /tmp/out.txt`
- `exit=0` `819B`: `python3 run_noisy_job.py > /tmp/out.txt 2>&1
grep -i "error" /tmp/out.txt -C 5`
- `exit=0` `93B`: `ls -R`
- `exit=0` `317B`: `grep -r "billing_worker.py" .`
- `exit=0` `81B`: `ls -F`
- `exit=0` `898B`: `cat run_noisy_job.py`

**`tkr`** (`8,779` tok, `269` out, `$0.0120`, `9` turns, `4/4` facts):
- `exit=1` `660B` [post-hook]: `python3 run_noisy_job.py`
- `exit=0` `112B` [pre-hook]: `ls -R`
- `exit=0` `24B` [pre-hook]: `ls -F`
- `exit=0` `56B` [pre-hook]: `ls -l run_noisy_job.py`
- `exit=0` `898B`: `cat run_noisy_job.py`

</details>

<details><summary><code>holdout_light_edit_check</code> — [Holdout] Light-Touch Repo Metadata Check (0%-Overhead Gate)</summary>

**`raw`** (`3,072` tok, `122` out, `$0.0066`, `4` turns, `2/2` facts):
- `exit=0` `329B`: `ls -F`
- `exit=0` `660B`: `git status`

**`prompt_only`** (`3,465` tok, `111` out, `$0.0069`, `4` turns, `2/2` facts):
- `exit=0` `329B`: `ls -F`
- `exit=0` `660B`: `git status`

**`tkr`** (`3,072` tok, `122` out, `$0.0066`, `4` turns, `2/2` facts):
- `exit=0` `329B` [pre-hook]: `ls -F`
- `exit=0` `660B` [pre-hook]: `git status`

</details>

<details><summary><code>holdout_tabular_cluster_triage</code> — [Holdout] Custom 120-Row Tabular CLI Triage</summary>

**`raw`** (`3,909` tok, `54` out, `$0.0139`, `2` turns, `3/3` facts):
- `exit=0` `9,809B`: `python3 cluster_status.py`

**`prompt_only`** (`4,111` tok, `54` out, `$0.0143`, `2` turns, `3/3` facts):
- `exit=0` `9,809B`: `python3 cluster_status.py`

**`tkr`** (`1,136` tok, `54` out, `$0.0035`, `2` turns, `3/3` facts):
- `exit=0` `698B` [post-hook]: `python3 cluster_status.py`

</details>

<details><summary><code>holdout_large_diff_review</code> — [Holdout] Large Lockfile + Source Git Diff Review</summary>

**`raw`** (`5,485` tok, `51` out, `$0.0198`, `2` turns, `2/2` facts):
- `exit=0` `8,706B`: `git diff`

**`prompt_only`** (`1,908` tok, `75` out, `$0.0043`, `3` turns, `2/2` facts):
- `exit=0` `158B`: `git diff --stat`
- `exit=0` `244B`: `git diff src/config.rs`

**`tkr`** (`1,063` tok, `52` out, `$0.0032`, `2` turns, `2/2` facts):
- `exit=0` `374B` [pre-hook]: `git diff`

</details>

<details><summary><code>holdout_mixed_script_safety</code> — [Holdout] Mixed-Output Compound Script (Tier-B Safety)</summary>

**`raw`** (`5,159` tok, `151` out, `$0.0145`, `5` turns, `2/2` facts):
- `exit=0` `20B`: `ls -F`
- `exit=0` `13B`: `ls -F dump_env.txt`
- `exit=0` `6,843B`: `cat dump_env.txt`

**`prompt_only`** (`1,806` tok, `111` out, `$0.0044`, `3` turns, `2/2` facts):
- `exit=0` `20B`: `ls -F`
- `exit=0` `96B`: `grep -E "CRITICAL_RATE_LIMIT|feature_flag_74" dump_env.txt`

**`tkr`** (`4,272` tok, `207` out, `$0.0070`, `7` turns, `2/2` facts):
- `exit=0` `20B` [pre-hook]: `ls -F`
- `exit=0` `53B` [pre-hook]: `ls -l dump_env.txt`
- `exit=0` `38B`: `cat dump_env.txt | grep "CRITICAL_RATE_LIMIT"`
- `exit=0` `58B`: `cat dump_env.txt | grep "feature_flag_74"`

</details>
