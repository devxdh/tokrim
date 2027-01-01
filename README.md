<h1 align="center">tokrim (<code>tkr</code>)</h1>

<p align="center">
  <strong>Local DevTools for AI coding.</strong>
  <br>
  One tiny, offline Rust binary for compacting CLI output, handing off sessions, reviewing AI diffs, packing context, and scrubbing secrets across Claude Code, Antigravity, Codex, OpenCode, Cursor, Copilot, and plain terminal pipes.
</p>

<p align="center">
  <a href="https://github.com/devxdh/tokrim/actions/workflows/ci.yml"><img src="https://github.com/devxdh/tokrim/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/devxdh/tokrim/releases"><img src="https://img.shields.io/github/v/release/devxdh/tokrim" alt="Release"></a>
  <a href="https://crates.io/crates/tokrim"><img src="https://img.shields.io/crates/v/tokrim" alt="Crates.io"></a>
  <a href="./LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT"></a>
  <a href="#install"><img src="https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows%20%7C%20Termux-blue" alt="Platforms"></a>
</p>

<p align="center">
  <a href="#install">Install</a> &bull;
  <a href="#benchmarks">Benchmarks</a> &bull;
  <a href="#supported-tools">Tools</a> &bull;
  <a href="#questions">FAQ</a> &bull;
  <a href="./REPORT.md">Reports</a> &bull;
  <a href="https://devxdh.github.io/cli-token-savers/">Writeup</a>
</p>

<p align="center">
  <img src="./assets/demo/tkr-demo.gif" alt="tkr init --hook sets up AI agents, Claude Code runs cargo test, git log, and gh api through tkr automatically, and tkr stats shows 91% output cut across 1,995 real runs." width="820">
</p>

Coding agents waste tokens on noisy logs, lose context when you hit rate limits, and occasionally leak secrets or skip tests in diffs. **tokrim** (`tkr`) gives you fast, offline standalone tools (`handoff`, `review`, `xray`, `pack`, `redact`, `outline`) plus automatic compaction hooks across 49 common CLI tools.

Runs locally on your machine. No account, no proxy server, no extra AI calls, and no telemetry. MIT licensed.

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
- **Byte cuts are not API bills.** A `95.4%` command output cut shrinks terminal text before host truncation (`~10 KB` in Antigravity, `~24–30 KB` in Claude Code) and prompt caching already discount much of the cost.
- **API evals are small single runs (`runs = 1`).** On `gemini-3.1-flash-lite-preview`, `tkr` beat `prompt_only` on **7/12** tasks and lost on **5** (`p = 0.1698`).
- **Live sessions depend on workload.** In paired Antigravity runs (`agy 1.6.4`, `k = 3`, `n = 3` tasks/bucket, directional since total USD stayed above `p = 0.05`), **shell-heavy** tasks cut est. USD **11.1–20.3%** (Gem ref) with zero extra turns (`36/36`), while **mixed file-reading** tasks sat inside baseline variance (details in [`reports/agents/`](./reports/agents/README.md)). Full writeup and limits: [devxdh.github.io/cli-token-savers](https://devxdh.github.io/cli-token-savers/).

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

Using **Aider**, **Cline**, **Groq CLI**, or another project-based tool? Run `tkr init --project` inside your repo to write rules to `./AGENTS.md`.

<details>
<summary>More setup options</summary>

```bash
tkr init --all               # configure every supported agent
tkr init --dry-run           # preview changes without writing files
tkr init --code-mode         # add rules for smaller, batched reads
tkr init --exclude-rtk       # tell rtk to skip tools that tkr already handles
tkr init --upgrade-existing  # refresh only the agents you already configured
tkr init --remove            # cleanly remove tkr rules
tkr completions --install    # turn on Tab completion (bash, zsh, fish, PowerShell)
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

## What changes

Here is a real `cargo test --locked` run on this repo. Raw output is **8.5 KB (162 lines)**. With `tkr`, your agent reads **227 bytes** and still knows the full pass count and where the raw log lives:

<p align="center">
  <img src="./assets/demo/before-after.png" alt="Side by side comparison of cargo test --locked raw output (8.5 KB, 162 lines) versus tkr output (227 B, 97.3% smaller) with raw backup path preserved." width="860">
</p>

And here is a real `tsc --noEmit` run with 40 repeated TypeScript errors (**8,396 bytes down to 648 bytes, 92% smaller**):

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
3. **Shortened outputs are saved locally.** Trims within the 32 MB capture cap write a plain `0600` `.raw` file (deleted after 24 hours). If your agent needs a missing line, it reads that file directly instead of running the command again.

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

It prints raw bytes vs `tkr` bytes, estimated tokens (`bytes / 4`), rough cost savings per 100 passes (use `--rate sonnet`, etc.), a short note on what stayed intact, and any tools it skipped or detected. Default mode does not write `.raw` files, create caches, or touch your `tkr stats` history.

---

## See your own savings

Run `tkr stats` anytime to see real numbers from your own machine:

<p align="center">
  <img src="./assets/images/stats-card.png" alt="tkr stats card showing 23.1M tokens saved (~$46.23 est. at sonnet $2.00/1M), 90.1% average output reduction (97.8 MB to 9.7 MB across 2,663 commands), 274 .raw safety backups, and top savers (pipe, curl, find, gh, wget, cargo)." width="820">
</p>

Token counts are estimated as `saved bytes / 4`, and dollar estimates use `$1 / 1M input tokens` by default (override with `--rate <preset|$/1M>`, e.g. `sonnet`, `helium`, `opus`, `haiku`). These track **raw output reduction before prompt caching, host truncation caps, or model turn choices** — treat them as a compression meter, not your API bill. Supports `--tool <name>`, `--since <window>`, `--rate <preset|$/1M>`, `--share`, `--json`, `--no-color`, and `--reset`.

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

*How to read these numbers:* Cutting command output by 90% does not cut your whole AI bill by 90%. In sessions spent mostly reading and editing files via built-in tools, shell hooks rarely fire—so `tkr` leaves small outputs untouched and session cost stays roughly flat. Run `tkr discover --replay` to check what it would have saved on your own past sessions, offline and free.

<!-- BEGIN:TKR_README_AGENT_EVAL -->
| Mode (14 coding tasks, Gemini API) | Total Tokens | Output Cut | Cut-offs | Repeated Calls | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `raw` (no tool) | 227,167 | 0.0% | 13 | 1 | 32/35 |
| `rtk` | 342,276 (50.7% more) | 13.2% | 12 | 3 | 32/35 |
| **`tkr`** | **112,349 (50.5% saved)** | **91.5%** | **0** | **1** | **32/35** |

- **67.2% fewer total tokens than `rtk`** on the same 14 tasks, with **91.5%** smaller output and 0 cut-off outputs ([run logs](./reports/agent_eval.md)).
<!-- END:TKR_README_AGENT_EVAL -->

- **Live paired Antigravity sessions (`agy 1.6.4`, `tkr 1.33.0+dev`, `k = 3`, 6 tasks per model):**
  - **Gemini Neon High:** fresh tool-output input **-24.4%** (`p = 0.675`), est. USD **-8.7% / -6.6%** (Shell-Heavy: **-20.3% / -15.5%**; Mixed: `+2.6% / +2.1%`), turns `16 → 14`, **18/18** pass ([report](./reports/agents/AGY_GEMINI_NEON_HIGH_TEST.md) · [log](./reports/agents/AGY_GEMINI_NEON_HIGH_LOG.md)).
  - **Gemini Neon Low:** fresh tool-output input **-9.3%** (Shell-Heavy: **-30.9%**; Mixed: `+14.7%`), est. USD **-4.6% / -2.8%** (Shell-Heavy: **-11.1% / -8.1%**; Mixed: `+1.6% / +2.4%`), turns `15 → 14`, **18/18** pass ([report](./reports/agents/AGY_GEMINI_NEON_LOW_TEST.md) · [log](./reports/agents/AGY_GEMINI_NEON_LOW_LOG.md)).
  - *Variance note:* `n = 3` tasks per bucket, so treat live USD deltas as directional (`p > 0.05`). Mixed Coding stayed inside baseline `raw`-only variance (`2.2%` Low / `4.3%` High).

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

## Sessions, handoff, review, pack & xray

Browse local coding-agent sessions across **Antigravity (`agy`), Claude Code, Codex CLI, OpenCode, Copilot CLI, Gemini CLI, Pi, Cursor, OpenClaw, and Cline**, hand off any session cleanly to another agent, or inspect where tokens and retry turns went — all read-only and offline:

```bash
tkr session list -n 20                         # list recent sessions (agent, updated, id, dir, title)
tkr session list --agent claude --here         # filter by harness or current directory
tkr session resume <id-prefix> [--exec]        # print (or exec) the native resume command

tkr handoff <id-prefix> --to codex --copy      # copy a compact, secret-redacted, git-anchored brief
tkr handoff --agent claude --budget 4k --write HANDOFF.md
tkr handoff <id-prefix> --to claude --launch   # save brief and launch the target agent in that dir

tkr xray --days 7                              # show large reads, truncations, edit retries, secrets, and .raw recalls
tkr xray --days 7 --svg --out tkr-xray.svg     # export a shareable dark-mode SVG summary card

tkr review                                     # zero-LLM pre-commit diff check (stdin -> staged -> working tree)
tkr review --last 3                            # review the last 3 commits combined (default: 1)
tkr review --branch --strict                   # review all commits ahead of default branch (exit 1 on high/critical)
git diff HEAD~1 | tkr review --json            # machine-readable report for CI or agent self-checks

tkr pack src/review.rs . --budget 8k --copy    # full target files + outline skeletons for neighbors, secret-redacted
git diff | tkr redact --stats                  # standalone Unix secret scrubber (add --check to exit 1 in CI)
```

All handoff briefs pass through `tkr`'s secret redactor before printing, copying, or writing to disk, and include live `git status` when the session directory still exists. SQLite stores are queried read-only (`sqlite3 -readonly -json` or `python3` stdlib `sqlite3` `mode=ro`).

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

**Does it slow anything down?**  
Minimal overhead — a single compiled Rust binary (~2.2 ms hook cold start on Linux) with no network calls or background processes. Linux release binaries are statically linked (`musl`) so they work in Alpine and older containers without glibc issues.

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
| `TOKRIM_MAX_BYTES` | `20480` | Soft limit (20 KB) before large outputs are shortened and backed up. |
| `TOKRIM_SPILL_DIR` | system temp dir | Custom folder for `.raw` backup files. |
| `TOKRIM_REDACT` | on | Set to `0` to turn off automatic secret and private-key redaction. |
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
