<h1 align="center">tokrim (<code>tkr</code>)</h1>

<p align="center">
  <strong>Local DevTools for AI coding.</strong>
  <br>
  One tiny, offline Rust binary to <strong>save tokens on noisy output</strong>, <strong>review AI diffs</strong>, <strong>switch agents without losing context</strong>, <strong>pack code safely</strong>, and <strong>see where your tokens go</strong>.
</p>

<p align="center">
  <a href="https://github.com/devxdh/tokrim/actions/workflows/ci.yml"><img src="https://github.com/devxdh/tokrim/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/devxdh/tokrim/releases"><img src="https://img.shields.io/github/v/release/devxdh/tokrim" alt="Release"></a>
  <a href="https://crates.io/crates/tokrim"><img src="https://img.shields.io/crates/v/tokrim" alt="Crates.io"></a>
  <a href="./LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT"></a>
  <a href="#install"><img src="https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows%20%7C%20Termux-blue" alt="Platforms"></a>
</p>

<p align="center">
  <a href="#is-tkr-for-you">Is it for you?</a> &bull;
  <a href="#install">Install</a> &bull;
  <a href="#standalone-tools">Tools</a> &bull;
  <a href="./docs/README.md">Docs</a> &bull;
  <a href="#benchmarks">Benchmarks</a> &bull;
  <a href="#supported-tools">Supported</a> &bull;
  <a href="#questions">FAQ</a> &bull;
  <a href="https://devxdh.github.io/cli-token-savers/">Writeup</a>
</p>

<p align="center">
  <img src="./assets/demo/tkr-demo.gif" alt="tkr demo in Ghostty Vesper Obsidian: real tkr cargo test trims noisy logs while keeping pass counts and the .raw backup path, tkr stats shows real lifetime savings, tkr review catches a secret, new dependency, and skipped test, tkr handoff switches agents cleanly, and tkr pack bundles target code with outlined neighbors." width="840">
</p>

<p align="center">
  Works for devs, solo builders, and vibe coders. 100% local: no account, no cloud proxy, no extra AI calls, no telemetry. MIT licensed.
</p>

---

## Is `tkr` for you?

You don't need to configure everything at once. Start with the one problem that annoys you most:

| If you... | Run | What happens |
| :--- | :--- | :--- |
| **Burn tokens on noisy test, git, CI, or `gh` output** | `tkr init --hook` | Automatically trims clutter before your AI agent reads it (keeping errors, line numbers, code, and valid JSON). |
| **Trust AI diffs too much** (or skim 500-line PRs) | `tkr review --branch` | In ~11 ms, flags leaked secrets, new deps, skipped/deleted tests, risky code, swallowed errors, and public API changes. |
| **Hit a 5-hour rate limit mid-task** | `tkr handoff --copy` | Copies a short, secret-redacted, git-anchored brief so you can continue in Claude Code, Codex, OpenCode, Antigravity, or web chat in 3 seconds. |
| **Paste code into Claude / ChatGPT / Gemini web** | `tkr pack src --budget 8k --copy` | Bundles target files in full + neighbor outlines (never chops functions in half), skips `.env`/keys, and scrubs secrets. |
| **Want to stop leaking secrets from pipes** | `git diff \| tkr redact --stats` | Strips API keys, GitHub/Slack/AWS tokens, PEM keys, and Bearer headers (add `--check` to fail CI). |
| **Wonder where your tokens & retries actually go** | `tkr xray --days 7` | Scans local logs read-only across 10 agents to show large reads, truncations, edit-mismatch loops, and redacted secrets. |
| **Want to stop agents repeating the same mistakes** | `tkr learn .` | Scans past sessions for recurring errors, command swaps, and bloated or dead `AGENTS.md` paths, then prints up to 5 rules. |
| **Want to see which turn blew up a session** | `tkr autopsy -w --html --open` | Opens a standalone, redacted dark-mode HTML waterfall with clickable error dots and retry hotspots. |
| **Want a Ctrl+Z for agent shell commands** | `tkr undo --list` | Restores files from hidden shadow Git snapshots (even after `rm` or `sed -i`), and blocks irreversible disasters. |

Run `tkr` with no arguments anytime for the full cheat sheet split into **For You (Humans)**, **For Both**, and **For AI Agents**.

---

## What to actually expect

Most token-saving tools headline giant "90% smaller output" numbers. **We don't think that's honest.** Prompt caching already discounts repeated text, and agents spending most of their time reading/editing files barely trigger shell hooks.

<p align="center">
  <img src="./assets/images/what-to-expect.png" alt="Honest expectation card: Shell-heavy work saves roughly 11-20% est. USD in live runs with 36/36 pass and zero extra turns; file-editing work stays roughly flat within variance; context and accuracy hit 20/20 same-action match with 0 cut-offs vs 13 raw." width="840">
</p>

<p align="center">
  <img src="./assets/images/cost_change_chart.png" alt="Measured task cost change vs. baseline: Quesma rtk DeepSeek V4 Pro (+17.0%), JetBrains rtk low (+7.6%), PointFive (+6.8%), Quesma rtk Fable 5.0 (+1.0%), JetBrains rtk high (+0.1%), tokrim Shell-Heavy Low (-11.1%), tokrim Shell-Heavy High (-20.3%)." width="840">
</p>

*How to read the chart honestly:* the top five bars are **independent third-party reports** (Quesma, JetBrains, PointFive across mixed workloads); the bottom two bars are `tokrim`'s **Shell-Heavy** live bucket (`n = 3` tasks/bucket, directional with `p > 0.05`, **not** an apples-to-apples run on identical tasks). On mixed file-reading work, `tokrim` stayed roughly flat inside baseline variance (`+1.6%` to `+2.6%`).

Want the full breakdown, methodology, and raw numbers? Read the writeup: **[devxdh.github.io/cli-token-savers](https://devxdh.github.io/cli-token-savers/)**.

Not sure which camp your workflow falls into? Run `tkr discover --replay` on your past sessions (offline, read-only, free).

---

## Benchmarks

Full results and methodology: [`REPORT.md`](./REPORT.md).

We tested `tkr` against bare commands (`raw`) and telling the agent to filter output itself (`prompt_only`), with no extra prompt instructions for `tkr`:

<!-- BEGIN:TKR_README_BENCH_SUMMARY -->
| Mode (12 coding tasks, 1 runs each) | Total Tokens | Est. Cost | Median / Task | Turns | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `raw` (no tool) | 278,237 | $0.3600 | $0.0141 | 69 | 29/33 |
| `prompt_only` (tell agent to filter) | 206,298 (25.9% saved) | $0.2903 (19.3% cheaper) | $0.0131 | 65 | 30/33 |
| **`tkr`** | **85,093 (69.4% saved)** | **$0.1457 (59.5% cheaper)** | **$0.0090** | **67** | **30/33** |

- **49.8% cheaper than `prompt_only`** (`p=0.0145`, cache-aware Sonnet 4 pricing, [task logs](./reports/prompt_vs_tkr.md)).
- **Same-action check:** **20/20 (100%)** exact match vs `raw` with **55.8%** fewer prompt tokens ([details](./reports/nap_eval.md)).
- **Single-command cuts:** **95.4%** smaller output across 85 commands · **67.2% fewer** tokens than `rtk` ([comparison below](#full-benchmark-and-switching-from-rtk)).
- **Live agent harness runs:** Real sessions in Antigravity (Gemini Neon High, Claude Opus 5.5) ([reports/agents/](./reports/agents/README.md)).
<!-- END:TKR_README_BENCH_SUMMARY -->

**How to read these numbers:**
- **API cost is what matters, not raw byte cuts.** Trimming noise helps most by keeping terminal output below host truncation cliffs (`~10 KB` in Antigravity, `~24–30 KB` in Claude Code) so your agent doesn't lose errors and waste an extra retry turn.
- **Small single runs (`runs = 1`):** On `gemini-3.1-flash-lite-preview`, `tkr` beat `prompt_only` on **7/12** tasks and lost on **5** (`p = 0.1698`).
- **Live sessions depend on workload:** In our **canonical 3-way benchmark** on an independent production repo (`rtk-ai/rtk` @ `71ee8894`, `agy 1.6.7`, `12` tasks x `k = 3` x `3` arms = **`216` live trials** across Gemini Helium High and Low), `tkr` cut **overall post-tool fresh input -11.4%** (`p = 0.0027`, `18/24` wins), **shell-heavy est. USD -10.0% Gem (`p = 0.0108`) / -8.1% S5.6 (`p = 0.0054`)**, eliminated **100% of host truncations (`27 -> 0`, vs `rtk 14`)**, and kept **`72/72` accuracy** (vs `raw 70/72`). Mixed file-reading stayed roughly flat inside baseline variance. See [`reports/agents/`](./reports/agents/README.md) and [devxdh.github.io/cli-token-savers](https://devxdh.github.io/cli-token-savers/).

---

## Install

Pick whichever method you already use:

```bash
# macOS & Linux (Homebrew)
brew install devxdh/tap/tkr

# Rust (Cargo)
cargo install tokrim

# Linux, macOS, & Android/Termux (SHA-256 verified)
curl -fsSL https://raw.githubusercontent.com/devxdh/tokrim/main/install.sh | bash
```

```powershell
# Windows (PowerShell)
irm https://raw.githubusercontent.com/devxdh/tokrim/main/install.ps1 | iex
```

`install.sh`, `install.ps1`, `tkr init`, and `tkr update` automatically install **dynamic Tab completions** (Bash, Zsh, Fish, PowerShell), including live session IDs, pricing presets, and native `git`/`gh`/`ls`/`cargo` delegation (`tkr git checkout <TAB>` works like `git checkout <TAB>`).

<details>
<summary>Build from source</summary>

```bash
git clone https://github.com/devxdh/tokrim.git
cd tokrim
cargo build --release --locked
cp target/release/tkr ~/.local/bin/tkr
```

</details>

### Connect to your agent

Run this once after installing:

```bash
tkr init          # auto-detects installed agents and adds rules
tkr init --hook   # also installs auto-rewrite hooks/plugins (see table below)
```

Restart your agent. When it runs commands like `cargo test`, `git log`, `gh api`, or `curl`, `tkr` cleans the output automatically.

| Agent | Flag | Setup |
| :--- | :--- | :--- |
| **Antigravity (`agy`)** | `--agy` | native plugin + auto-rewrite hook (`conversationId` dedup) |
| **Claude Code** | `--claude` | `CLAUDE.md` + `PreToolUse` (`Bash\|PowerShell`) and `PostToolUse` (`Bash\|PowerShell\|mcp__.*\|WebFetch`) hooks |
| **Cursor** | `--cursor` | `tokrim.mdc` + `beforeShellExecution` + `postToolUse` (`mcp__.*`) hooks |
| **OpenAI Codex CLI** | `--codex` | `AGENTS.md` + `PreToolUse` hook (run `/hooks` once in Codex) |
| **Gemini CLI** | `--gemini-cli` | `GEMINI.md` + `BeforeTool` hook (`~/.gemini/settings.json`) |
| **GitHub Copilot CLI** | `--copilot` | `copilot-instructions.md` + `preToolUse` + `postToolUse` hooks (`~/.copilot/hooks/tokrim.json`) |
| **OpenClaw** | `--openclaw` | `AGENTS.md` + native plugin (`before_tool_call` + synchronous `tool_result_persist`) |
| **Cline CLI** | `--cline` | `AGENTS.md` + `PreToolUse` hint hook (`~/.cline/hooks/PreToolUse`) + MCP |
| **OpenCode** | `--opencode` | `AGENTS.md` + native TS plugin |
| **Pi** | `--pi` | `~/.pi/agent/AGENTS.md` + native TS extension (`tool_call` + `tool_result`, `/reload` in Pi) |
| **Windsurf** | `--windsurf` | `~/.codeium/windsurf/memories/global_rules.md` |

Using **Aider**, **Groq CLI**, or another project-based tool? Run `tkr init --project` inside your repo to write rules to `./AGENTS.md`.

<details>
<summary>More setup options</summary>

```bash
tkr init --all               # configure every supported agent
tkr init --dry-run           # preview changes without writing files
tkr init --code-mode         # add rules for smaller, batched reads
tkr init --exclude-rtk       # tell rtk to skip tools that tkr already handles
tkr init --upgrade-existing  # refresh only the agents you already configured
tkr init --remove            # cleanly remove tkr rules, hooks, and completions
tkr completions --install    # turn on dynamic Tab completion (bash, zsh, fish, PowerShell)
tkr doctor                   # check PATH, hooks, completions, and high recall-rate warnings
tkr doctor --fix             # repair stale rules, rtk exclusions, and completions
tkr discover --replay        # check what tkr would have saved on your past sessions (offline, free)
tkr outline <file...>        # list functions and types with line numbers for targeted reads
tkr map [dir]                # print a compact map of files and symbols in a repo
tkr update                   # upgrade tkr and refresh saved rules and completions
```

</details>

### Hook-less / GUI MCP clients (`tkr mcp`)

Using **Claude Desktop**, **Zed**, **Cline**, or **Windsurf** (clients without `PreToolUse` shell hooks)? Run:

```bash
tkr mcp init      # auto-detects and configures hook-less MCP clients (Claude Desktop, Zed, Cline, Windsurf)
```

`tkr mcp` is a small built-in local server with 4 read-only tools: `run_compact` (allowlisted commands only, no shell), `recall_raw` (reads only from `.raw` backup files), `code_outline` (symbol outlines / bounded repo maps for targeted reads), and `stats`. Agents that already support hooks (Claude Code, Codex, Cursor, OpenCode, Pi, Antigravity) are skipped by default because hooks do not add extra tool text to every message.

```bash
tkr mcp init --dry-run            # preview config changes
tkr mcp init --print              # print JSON snippet for manual setup
tkr mcp init --agent cursor       # explicitly opt in for Cursor (warns if hooks already active)
tkr mcp init --remove             # remove only the `tokrim` MCP entry
```

---

## Standalone tools

No hooks or agent setup required. Every tool below works right in your terminal:

### Review AI diffs before committing (`tkr review`)

```bash
tkr review                    # auto: stdin -> staged -> working tree
tkr review --last 3           # review the last 3 commits combined
tkr review --branch --strict  # check everything ahead of main (exit 1 on High/Critical)
```

<p align="center">
  <img src="./assets/images/review-preview.png" alt="tkr review --branch catching a hardcoded GitHub token (redacted), a new dependency mystery-crate, and a skipped #[ignore] test with a Blast Radius summary." width="840">
</p>

### Switch coding agents without losing context (`tkr session` & `tkr handoff`)

Works read-only across **Antigravity (`agy`), Claude Code, Codex CLI, OpenCode, Copilot CLI, Gemini CLI, Pi, Cursor, OpenClaw, and Cline**:

```bash
tkr session list --no-tmp                # browse recent sessions (agent, updated, id, dir, title)
tkr session resume <id>                  # print (or --exec) the native resume command
tkr handoff --to codex --copy            # copy a redacted, git-anchored brief to your clipboard
tkr handoff <id> --to claude --launch    # save brief and launch Claude in that session's directory
```

### See where tokens and retry turns go (`tkr xray`)

```bash
tkr xray --days 7                        # terminal report (local, no hooks needed)
tkr xray --days 7 --svg --out xray.svg   # export a shareable dark-mode SVG card
```

<p align="center">
  <img src="./assets/images/xray-card.png" alt="tkr xray card showing 691 local sessions across agy and opencode, 538 large reads, 1791 host truncations, 37 edit mismatch loops, 52% shell slice cut, 38 secret lines redacted, and 11 true .raw recalls." width="760">
</p>

### Turn recurring agent mistakes into short rules (`tkr learn`)

Runs offline without hooks or model calls. Scans local logs across all 10 agents, balances the scan across active ones, flags `AGENTS.md` / `CLAUDE.md` bloat (`>150` lines) and dead file paths, keeps generic failure loops out of the rule block, and caps output at 5 rules by default:

```bash
tkr learn                                # scan recent sessions across all agents
tkr learn .                              # scope to the current repo and check AGENTS.md
tkr learn . --apply --dry-run            # preview where rules would be saved
tkr learn . --apply                      # save pure rules to ~/.config/tokrim/learned/<repo>.md
tkr learn . --apply --target AGENTS.md   # opt in to updating a repo file you own
tkr learn . -c                           # copy the rule block to clipboard
tkr learn . -p -c                        # copy a redacted prompt of receipts for your agent
tkr learn --svg --out learn.svg          # export a dark-mode SVG card
```

When `tkr init --hook` is installed (Antigravity, Claude Code, Codex, Gemini CLI), `SessionStart` loads `~/.config/tokrim/learned/<repo>.md` once per session when that file exists and adds nothing when it does not.

### Undo agent shell changes (`tkr undo`)

Built-in `/rewind` usually misses shell edits (`rm`, `mv`, `sed -i`, scripts, formatters). When `tkr init --hook` is active, `tkr` saves a hidden shadow Git snapshot (`refs/tkr/undo/<session>`) before mutating agent shell commands (auto-pruned after 14 days), capturing tracked edits and untracked files without touching `git log`, `git branch`, `git stash`, or `.git/index`. It also pauses 4x identical repeated-command loops (`TOKRIM_RETRY=0` to disable), with an opt-in fallback command guard (`TOKRIM_GUARD=1`) for auto-approve runs without a sandbox. See [docs/undo.md](./docs/undo.md).

```bash
tkr undo --list                          # browse snapshots saved before shell commands
tkr undo --diff                          # inspect line changes since the latest snapshot
tkr undo --dry-run                       # preview files that would change
tkr undo                                 # revert the latest step (saves a backup first)
tkr undo --path src/auth.rs              # restore one file or folder (e.g. src/auth/)
tkr undo --check "git push --force"      # test whether the opt-in guard blocks a command
```

### Inspect any session visually (`tkr autopsy`)

Turns any session (or the highest-waste one with `--worst`) into a redacted terminal report, dark-mode SVG card, or standalone HTML file:

```bash
tkr autopsy -w --html --open              # pick the worst session and open the HTML waterfall
tkr autopsy <id> --svg --out card.svg    # export a dark-mode SVG card
tkr autopsy latest --copy                # copy a redacted Markdown summary for PRs or issues
```

Inside the HTML waterfall: click any red or amber dot on the burn chart to jump to that step, press `e` for the next error, press `/` to filter, and click **Copy summary** for a redacted recap.

### Pack code & scrub secrets (`tkr pack` & `tkr redact`)

```bash
tkr pack src/auth.rs src --budget 8k --copy   # target files full, neighbors outlined, secrets redacted
git diff | tkr redact --stats                 # scrub secrets from any pipe or file
git diff | tkr redact --check                 # exit 1 if any secret is detected (great for CI)
```

---

## What changes when hooks run

Real `cargo test --locked` run on this repo. Clutter is dropped; pass counts and the `.raw` path stay intact:

<p align="center">
  <img src="./assets/demo/before-after.png" alt="Side by side comparison of cargo test --locked raw output versus compact tkr output with raw backup path preserved." width="840">
</p>

And here is a real `tsc --noEmit` run with 40 repeated TypeScript errors collapsed into the unique error, root cause, line numbers, and backup path:

```text
# Without tkr: repeats the full multi-line error 40 times
src/errors.ts(5,10): error TS2345: Argument of type '{ ... }' is not assignable...
  Types of property 'id' are incompatible.
    Type 'string' is not assignable to type 'number'.
... (39 more times)

# With tkr: keeps the unique error, root cause, line numbers, and backup path
src/errors.ts error TS2345 (x20, lines 5, 8, 11, 14, 17, 20, 23, 26, +12 more): ...
  Types of property 'id' are incompatible. -> Type 'string' is not assignable to type 'number'.
tsc: 40 error(s) [TS2345 x40]
[tkr: compacted 8.2KB -> 648B (92% saved, -76 lines) | raw: /run/user/1000/tokrim/tsc-...raw]
```

**Three simple rules `tkr` follows:**
1. **Errors and code stay intact.** Failing tests, stack traces, captured `print()` lines, code blocks, and plain-English descriptions are preserved.
2. **Valid JSON stays valid JSON.** When compacting API responses, `stdout` stays parseable JSON and the backup pointer goes to `stderr`.
3. **Nothing is lost.** Trims within the 32 MB capture cap write a plain `0600` `.raw` file locally (auto-deleted after 24 hours). If your agent needs a missing line, it reads that file directly instead of running the command again.

---

## Try it on your own repo first

Not sure if `tkr` will help your codebase? Run `tkr audit` inside any project before changing your agent setup:

```bash
tkr audit                  # fast read-only check (git, ls, find, rg)
tkr audit --checks         # add static linters/typecheckers (cargo check, ruff, mypy, go vet, tsc, eslint, oxlint, biome)
tkr audit --with-tests     # add test suites (runs repo code; may write caches like target/)
tkr audit --online         # add read-only remote/daemon tools (gh, docker, kubectl)
tkr audit --sample         # also show a before/after snippet of the biggest saver
tkr audit --share                # print a Markdown table you can paste anywhere
tkr audit --share --out audit.md # save the Markdown report to a file
tkr audit --file build.log # score a saved log, JSON, or HTML file without running commands
tkr audit -- cargo test    # test-drive any single command side-by-side
```

It prints raw vs `tkr` size, estimated tokens (`bytes / 4`), rough cost per 100 passes (use `--rate sonnet`, etc.), what stayed intact, and any skipped tools. Default mode does not write `.raw` files, create caches, or touch your `tkr stats` history.

---

## See your own savings

Run `tkr stats` anytime to see real numbers from your own machine:

<p align="center">
  <img src="./assets/images/stats-card.png" alt="tkr stats card showing 39.8M tokens saved (~$79.54 est. at sonnet $2.00/1M), 173.7 MB to 22.0 MB across 7,806 commands, and 1,216 .raw safety backups." width="760">
</p>

Token counts are estimated as `saved bytes / 4`, and dollar estimates use `$1 / 1M input tokens` by default (override with `--rate <preset|$/1M>`, e.g. `sonnet`, `helium`, `opus`, `haiku`). Treat `tkr stats` as a **compression meter** before prompt caching and host truncation caps, not your exact API bill. Supports `--tool <name>`, `--since <window>`, `--rate <preset|$/1M>`, `--share`, `--json`, `--no-color`, and `--reset`.

Export a shareable PNG or SVG card anytime (PNG is default and saves to `tkr-stats.png`, auto-numbering if it already exists; uses local `rsvg-convert`, `magick`, `inkscape`, or `convert`):

```bash
tkr stats --card --rate helium
tkr stats --card --since 24h --rate sonnet --out tokrim-24h.png
tkr stats --card --svg --rate sonnet --out tokrim-card.svg
```

---

## Full benchmark and switching from `rtk`

**How `tokrim` differs from `rtk`:**
- **Single MIT binary, no telemetry:** everything stays local on your machine; nothing is sent anywhere.
- **Filesystem `.raw` recovery:** shortened outputs write plain `0600` `.raw` files that any tool (`rg`, `head`, `read_file`) can inspect directly without an extra wrapper hop, while keeping failing `pytest` `print()` output visible.
- **Focused shell scope:** `tkr` covers 49 common tools (52 commands). If you run both, `tkr init --exclude-rtk` keeps them from wrapping the same commands twice.

<!-- BEGIN:TKR_README_AGENT_EVAL -->
| Mode (14 coding tasks, Gemini API) | Total Tokens | Output Cut | Cut-offs | Repeated Calls | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `raw` (no tool) | 227,167 | 0.0% | 13 | 1 | 32/35 |
| `rtk` | 342,276 (50.7% more) | 13.2% | 12 | 3 | 32/35 |
| **`tkr`** | **112,349 (50.5% saved)** | **91.5%** | **0** | **1** | **32/35** |

- **67.2% fewer total tokens than `rtk`** on the same 14 tasks, with **91.5%** smaller output and 0 cut-off outputs ([run logs](./reports/agent_eval.md)).
<!-- END:TKR_README_AGENT_EVAL -->

- **Canonical 3-way live Antigravity benchmark (`rtk-ai/rtk` @ `71ee8894`, `agy 1.6.7`, `raw` vs `rtk 1.4.0` vs `tkr 1.39.1+fixes`, `12` tasks x `k = 3` = `216` live trials, Latin-square order, zero personal skills):**
  - **Pooled (`n = 24` task x effort medians):** post-tool fresh input **-11.4%** (`p = 0.0027`, `18/24` wins), **0/72** host truncations (vs `rtk 14/72`, `raw 27/72`), **1** `.raw` recall (vs `rtk 4`), **72/72** pass (vs `raw 70/72`).
  - **Pooled Shell-Heavy (`n = 12`):** fresh input **-21.1%** (`p = 0.0054`, `11/12` wins), Gem USD **-10.0%** (`p = 0.0108`, `9/12` wins), Sonnet 5.6 USD **-8.1%** (`p = 0.0054`, `11/12` wins). Head-to-head vs `rtk 1.4.0`: fresh input **-9.8%**, Gem USD **-1.7%**, S5.6 USD **-2.0%**, truncations **0 vs 13**.
  - **Gemini Helium (High) V3 (`108` runs):** Shell-Heavy **-9.3% Gem / -8.0% S5.6 (`p = 0.0312`)** vs `rtk` `-6.7% / -5.7%`, turns `21 -> 20`, `0` truncs; Overall `raw $0.5765` / `rtk $0.5452 (-5.4%)` / `tkr $0.5626 (-2.4%)` ([report](./reports/agents/AGY_GEMINI_HELIUM_HIGH_RTK_REPO_V3_TEST.md) · [log](./reports/agents/AGY_GEMINI_HELIUM_HIGH_RTK_REPO_V3_LOG.md)).
  - **Gemini Helium (Low) V2 (`108` runs):** Shell-Heavy **-10.9% Gem / -8.2% S5.6** vs `rtk` `-10.7% / -6.9%`, fresh input **-21.0% (`p = 0.0312`)**, `0` truncs; Overall fresh input **-11.6% (`p = 0.0073`)**, `raw $0.4678` / `rtk $0.4350 (-7.0%)` / `tkr $0.4435 (-5.2%)` ([report](./reports/agents/AGY_GEMINI_HELIUM_LOW_RTK_REPO_V2_TEST.md) · [log](./reports/agents/AGY_GEMINI_HELIUM_LOW_RTK_REPO_V2_LOG.md)).
  - *Mixed Coding note:* Mixed file-reading stayed inside baseline variance (`tkr` `+0.6%` Low / `+4.8%` High V3 vs `raw`; in High V2 `tkr` beat `rtk` `6/0`, `-9.5%`, `p = 0.0312`). Full progression (before/after baseline V1 -> V2 -> V3): [`reports/agents/README.md`](./reports/agents/README.md).
- **Earlier paired Antigravity sessions (`agy 1.6.4`, `tokrim` repo, `tkr 1.33.0+dev`, `k = 3`, 6 tasks per model):**
  - **Gemini Neon High:** fresh tool-output input **-24.4%** (`p = 0.675`), est. USD **-8.7% / -6.6%** (Shell-Heavy: **-20.3% / -15.5%**; Mixed: `+2.6% / +2.1%`), turns `16 -> 14`, **18/18** pass ([report](./reports/agents/AGY_GEMINI_NEON_HIGH_TEST.md) · [log](./reports/agents/AGY_GEMINI_NEON_HIGH_LOG.md)).
  - **Gemini Neon Low:** fresh tool-output input **-9.3%** (Shell-Heavy: **-30.9%**; Mixed: `+14.7%`), est. USD **-4.6% / -2.8%** (Shell-Heavy: **-11.1% / -8.1%**; Mixed: `+1.6% / +2.4%`), turns `15 -> 14`, **18/18** pass ([report](./reports/agents/AGY_GEMINI_NEON_LOW_TEST.md) · [log](./reports/agents/AGY_GEMINI_NEON_LOW_LOG.md)).

<!-- BEGIN:TKR_README_BENCH_TABLE -->
<details>
<summary>Full 85-command benchmark table (95.4% combined cut vs 12.6% <code>rtk</code>)</summary>

| Tool | Commands | Raw Size | `rtk` Cut | **`tkr` Cut** | Report |
| :--- | ---: | ---: | ---: | ---: | :--- |
| **`gh`** | 10 | 285 KB | 3.3% | **90.4%** | [reports/gh.md](./reports/gh.md) |
| **`curl_wget`** | 7 | 2,154 KB | 0.0% larger | **97.9%** | [reports/curl_wget.md](./reports/curl_wget.md) |
| **`kubectl`** | 8 | 159 KB | 0.6% | **88.0%** | [reports/kubectl.md](./reports/kubectl.md) |
| **`glab`** | 7 | 52 KB | 6.7% | **30.8%** | [reports/glab.md](./reports/glab.md) |
| **`docker`** | 7 | 15 KB | 3.9% | **69.8%** | [reports/docker.md](./reports/docker.md) |
| **`git`** | 6 | 990 KB | 40.9% | **97.3%** | [reports/git.md](./reports/git.md) |
| **`pytest`** | 4 | 1 KB | 53.7% | **93.2%** | [reports/pytest.md](./reports/pytest.md) |
| **`cargo`** | 4 | 112 KB | 22.6% | **95.5%** | [reports/cargo.md](./reports/cargo.md) |
| **`jstest`** | 4 | 5 KB | 34.9% | **82.0%** | [reports/jstest.md](./reports/jstest.md) |
| **`jsdiag`** | 4 | 20 KB | 0.4% larger | **92.5%** | [reports/jsdiag.md](./reports/jsdiag.md) |
| **`jspkg`** | 6 | 3 KB | 3.9% larger | **54.3%** | [reports/jspkg.md](./reports/jspkg.md) |
| **`go`** | 5 | 4 KB | 79.8% | **79.0%** | [reports/go.md](./reports/go.md) |
| **`pytool`** | 5 | 9 KB | 48.1% | **70.7%** | [reports/pytool.md](./reports/pytool.md) |
| **`cpp`** | 3 | 3 KB | 86.4% | **89.0%** | [reports/cpp.md](./reports/cpp.md) |
| **`fs`** | 5 | 35 KB | 77.6% | **82.2%** | [reports/fs.md](./reports/fs.md) |
| **Combined** | **85** | **3,846 KB** | **12.6%** | **95.4%** | [REPORT.md](./REPORT.md) |

Every report records the exact `tkr`/`rtk` version measured. You can reproduce these numbers with `make bench` or run your own agent comparison with `make eval` (see [`.agents/skills/bench-sync/SKILL.md`](./.agents/skills/bench-sync/SKILL.md) and [`reports/agents/`](./reports/agents/README.md)).

</details>
<!-- END:TKR_README_BENCH_TABLE -->

---

## Supported tools

You can run `tkr` automatically via `tkr init`, or put `tkr` in front of any command below:

| Area | Commands | What gets cleaned |
| :--- | :--- | :--- |
| **GitHub & GitLab** | `gh`, `glab` | Bot comments, HTML badges, empty API fields, passing CI steps (keeps failing checks, links, and code blocks). |
| **Web & APIs** | `curl`, `wget -O-` | Navbars, scripts, footers, and empty JSON fields (keeps main content as clean Markdown or valid JSON). |
| **Git** | `status`, `log`, `diff`, `show`, `branch`, `stash` | Beginner hints, long multi-line commit blocks, and giant lockfile diffs. |
| **Rust** | `cargo` (`test`, `build`, `check`, `clippy`, `doc`, `bench`, `fmt --check`) | Long compile lists and passing test noise (keeps suite counts, warnings, and failures). |
| **JS & TypeScript** | `vitest`, `jest`, `playwright test`, `bun`, `bunx`, `node --test`, `tsc`, `eslint`, `oxlint`, `biome`, `prettier --check`, `oxfmt --check`, `npm`, `npx`, `pnpm`, `yarn`, `vite build`, `esbuild`, `next` | Passing tests, funding notices, repeated errors, and long build output lists. |
| **Python** | `pytest`, `ruff`, `mypy`, `pip`/`pip3`, `uv` | Passing tests, gutters, download bars, and repeated lint codes (keeps failures and captured `print()`). |
| **Go** | `go` (`test`, `build`, `vet`, `doc`), `golangci-lint` | Verbose passing logs and no-test packages (keeps `FAIL` logs and exact `file:line:col`). |
| **Infra & Cloud** | `terraform`/`tofu`, `aws`, `gcloud`, `az` | `Refreshing state...` lines, unchanged attributes, and empty cloud JSON fields. |
| **JVM & C/C++** | `mvn`/`mvnw`, `gradle`/`gradlew`, `ctest`, `make`, `ninja` | Download noise, `UP-TO-DATE` lines, passing rows, and build steps (keeps errors and grouped warnings). |
| **Containers** | `docker`, `kubectl` (read-only) | Empty table padding and repeated metadata (keeps names, statuses, and errors). |
| **Any script** | `<cmd> \| tkr pipe` | Auto-detects JSON, HTML, diffs, logs, or Markdown from `stdin`. |

**What `tkr` never touches:** commands that edit or publish (`git commit`, `gh api -X POST`, `eslint --fix`, `oxlint --fix`, `prettier --write`, `oxfmt --write`), custom formatting flags (`--jq`, `--template`, `-o`), redirects to files (`> out.txt`), and binary downloads.

---

## Questions

**Will `tkr` hide an error my agent needs?**  
It is built not to. Error messages, failing tests, stack traces, and captured `print()` lines from failing tests stay in the output, and full logs within the 32 MB cap are saved to `.raw`. If a detail does get trimmed, your agent reads that `.raw` file instead of re-running the command.

**When does `tkr` *not* save money?**  
In sessions spent mostly reading and editing files with built-in `Read`/`Edit`/`Grep` tools, shell hooks rarely fire, so total cost stays roughly flat (within normal model variance). Run `tkr discover --replay` on your local transcripts first to see whether your workflow is shell-heavy enough to benefit.

**Does `tkr` catch hidden telemetry or spyware inside closed-source AI apps?**  
No. `tkr` scans local diffs, files, and session logs, not closed-source binaries or live TLS traffic. For OS-level isolation or egress blocking, use `bubblewrap`, `sandbox-exec`, `OpenSnitch`, or `Little Snitch`.

**Does it slow anything down?**  
Minimal: a single compiled Rust binary (~2.2 ms hook cold start on Linux, ~11 ms for `tkr review`) with no network calls or background processes. Linux release binaries are statically linked (`musl`) so they work in Alpine and older containers without glibc issues.

**What about JavaScript-heavy websites?**  
`curl` only fetches initial HTML. If a page renders exclusively in JavaScript, `tkr` falls back to its title and meta description.

**Can I run `tkr` alongside `rtk`?**  
Yes. Run `tkr init --exclude-rtk` so `rtk` skips the tools that `tkr` handles.

**How do I temporarily bypass `tkr`?**  
Prefix a command with `TOKRIM_BYPASS=1` or run the bare command directly.

<details>
<summary>Settings (optional environment variables)</summary>

| Variable | Default | What it does |
| :--- | :--- | :--- |
| `TOKRIM_BYPASS` | off | Set to `1` to pass raw output through untouched. |
| `TOKRIM_MIN_BYTES` | `1536` (in hook mode) | Minimum output size in bytes before trimming triggers (e.g. `4096` or `0`). |
| `TOKRIM_MAX_BYTES` | `16384` | Soft limit (16 KB) before large outputs are shortened and backed up. |
| `TOKRIM_SPILL_DIR` | system temp dir | Custom folder for `.raw` backup files. |
| `TOKRIM_REDACT` | on | Set to `0` to turn off automatic secret and private-key redaction in proxy mode. |
| `TOKRIM_STRIP_BOT_FOOTERS` | off | Set to `1` to strip repeated promo footers from bots like CodeRabbit and Dosu. |
| `TOKRIM_NO_UPDATE_CHECK` | off | Set to `1` (or `NO_UPDATE_NOTIFIER=1` / `CI=true`) to silence update notices. |

</details>

<details>
<summary>SSH, Devcontainers, and Remote Agents</summary>

- **SSH / Remote Linux:** install `tkr` on the remote host, then run `tkr init --yes --hook`. Hooks save the full path to `tkr` so they work even with a minimal shell `PATH`.
- **Antigravity Remote Control:** works out of the box because commands still run locally.
- **Antigravity Remote Agents (`agy --remote-agent`):** add this to **Project Settings > Environment > Setup script** or `.agents/environment.json`:
  ```json
  {
    "install": "curl -fsSL https://raw.githubusercontent.com/devxdh/tokrim/main/install.sh | sh && \"$HOME/.local/bin/tkr\" init --agy --hook --yes"
  }
  ```
- **Devcontainers / Codespaces:** add the same install command to `postCreateCommand` in `.devcontainer/devcontainer.json`.

</details>

---

## Contributing & License

Bug reports, new tool proposals, and community benchmarks are welcome. Read [CONTRIBUTING.md](./CONTRIBUTING.md), [ARCHITECTURE.md](./ARCHITECTURE.md), and [.agents/skills/add-tool/SKILL.md](./.agents/skills/add-tool/SKILL.md) to get started.

Licensed under [MIT](./LICENSE).
