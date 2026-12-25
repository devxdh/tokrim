<h1 align="center">tokrim (<code>tkr</code>)</h1>

<p align="center">
  <strong>Cut the noise before your coding agent reads it.</strong>
  <br>
  A small local tool that trims long terminal output so your AI sessions last longer and cost less.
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
  <a href="#proof-not-promises">Proof</a> &bull;
  <a href="#supported-tools">Tools</a> &bull;
  <a href="#questions">FAQ</a> &bull;
  <a href="./REPORT.md">Reports</a>
</p>

<p align="center">
  <img src="./assets/demo/tkr-demo.gif" alt="tkr init --hook sets up AI agents, Claude Code runs cargo test, git log, and gh api through tkr automatically, and tkr stats shows 91% output cut across 1,995 real runs." width="820">
</p>

Coding agents waste your token limit on passing tests, repeated compiler errors, bot comments, and raw web pages. **tokrim** (`tkr`) sits in front of 49 common tools, strips the clutter on your machine, and keeps what your agent actually needs: errors, line numbers, code, diffs, and valid JSON.

No account. No proxy server. No extra AI calls. No telemetry. Pure MIT.

---

## Proof, not promises

We tested `tkr` head-to-head against both bare commands (`raw`) and `rtk` on real tasks and real command output:

<!-- BEGIN:TKR_README_AGENT_EVAL -->
| 14 real coding tasks (Gemini API) | Total API Tokens | Output Cut | Cut-off Outputs | Repeated Calls | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `raw` (no tool) | 217,054 (baseline) | 0.0% | 13 | 1 | 31/35 |
| `rtk` | 323,661 (49.1% worse) | 12.3% | 12 | 2 | 32/35 |
| **`tkr`** | **128,683 (40.7% saved)** | **87.2%** | **0** | **1** | **33/35** |

- **60.2% fewer total API tokens than `rtk`** on the same 14 tasks, with **87.2% raw output cut** and 0 cut-off outputs. [See full `REPORT.md`](./REPORT.md) · [full agent trace (`reports/agent_eval.md`)](./reports/agent_eval.md).
<!-- END:TKR_README_AGENT_EVAL -->
- **Latest head-to-head (`rtk 1.4.0` vs `tkr 1.7.0`, 36 identical commands):** `tkr` cut **77.9%** vs `rtk` **36.2%** (**65.3% smaller output**) and kept **52/55 facts** vs `rtk` **49/55**. [Read the report](./reports/agents/GEMINI_HELIUM_TEST.md) or [inspect the raw log](./reports/agents/GEMINI_HELIUM_LOG.md).
<!-- BEGIN:TKR_README_PROMPT_AND_NAP -->
- **Unconstrained `raw` vs `prompt_only` vs `tkr` eval (12 tasks, `k=3`, zero pipe/redirect bans, 0 extra prompt tokens for `tkr`):** `tkr` cut **80.4% tokens / 61.3% est. USD vs `raw`** (`12/12` non-negative, Wilcoxon `p=0.0059`, `32/33` vs `28/33` facts) and **68.1% tokens / 46.5% est. USD vs steelmanned `prompt_only`** (`$0.0083` vs `$0.0100` median task USD, `58` vs `62` turns), with full wins, losses, and shell traces in [reports/prompt_vs_tkr.md](./reports/prompt_vs_tkr.md).
- **Next-Action Preservation (CoACT NAP gate, 20/20 = 100%):** [Read `reports/nap_eval.md`](./reports/nap_eval.md) (verifies `tkr` compaction preserves the exact immediate next action vs `raw` at `temperature=0.0`).
<!-- END:TKR_README_PROMPT_AND_NAP -->
- **Full command-output report:** [Open `REPORT.md`](./REPORT.md) or [jump to the full table](#full-benchmark-and-switching-from-rtk).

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
tkr discover --replay        # replay your past local sessions offline ($0, 24 KB delivered + resend-weighted cap)
tkr outline <file...>        # extract symbol declarations with exact line numbers for targeted reads
tkr map [dir]                # print a bounded (<= 4 KB) noise-pruned repository symbol map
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
3. **Nothing is ever lost.** Every shortened output is saved locally (`0600` permissions) and deleted after 24 hours. If your agent needs a missing line, it reads that `.raw` file instead of running the command again.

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

Token counts are estimated as `saved bytes / 4`, and dollar estimates use `$1 / 1M input tokens` by default (override with `--rate <preset|$/1M>`, e.g. `sonnet`, `helium`, `opus`, `haiku`). Supports `--tool <name>`, `--since <window>`, `--rate <preset|$/1M>`, `--share`, `--json`, `--no-color`, and `--reset`.

Export a shareable PNG or SVG card anytime (PNG is default and saves to `tkr-stats.png`, auto-numbering if it already exists; uses local `rsvg-convert`, `magick`, `inkscape`, or `convert` with zero extra dependencies):

```bash
tkr stats --card --rate helium
tkr stats --card --since 24h --rate sonnet --out tokrim-24h.png
tkr stats --card --svg --rate sonnet --out tokrim-card.svg
```

---

## Full benchmark and switching from `rtk`

**Why `rtk` users switch:**
- **Single license, single binary:** `tokrim` is 100% MIT. No separate BUSL-1.1 proxy or engine tier, and no commercial upsell banners in `tkr stats`.
- **Zero telemetry:** nothing leaves your machine, not even opt-in metrics.
- **Full recovery on every trim:** failing `pytest` `print()` output stays visible, and every shortened run links directly to its full `.raw` file.
- **You likely do not need both:** `tkr` already covers 49 common tools (52 commands). If there is a command you rely on that `tkr` does not support yet, [open an issue](https://github.com/devxdh/tokrim/issues/new) and we will do our best to add it. Still want both installed? Run `tkr init --exclude-rtk` so they do not wrap the same commands twice.

*Note on methodology and real bills:* **Command output cut** measures how much text `tkr` removes before your agent reads it — it is **not** your total API invoice cut. In mixed coding sessions where built-in `Read`, `Edit`, and `Grep` dominate, any CLI hook only sees the shell/MCP/web slice (and prompt-cached history is already ~90% discounted, so avoiding extra turns matters more than trimming tiny outputs). `tkr` handles this by leaving small/low-ROI outputs raw, covering large (`>= 4 KB`) uncovered Bash scripts plus MCP/`WebFetch` via `PostToolUse`, reporting a realistic 24 KB-capped `Delivered*` line in `tkr stats`, and letting you measure your own exact ceiling offline for `$0` with `tkr discover --replay`.

<!-- BEGIN:TKR_README_BENCH_TABLE -->
<details>
<summary>Full 83-command benchmark table (90.9% combined cut vs 4.8% <code>rtk</code>)</summary>

| Tool | Commands | Raw Size | `rtk` Cut | **`tkr` Cut** | Report |
| :--- | ---: | ---: | ---: | ---: | :--- |
| **`gh`** | 10 | 285 KB | 3.3% | **84.0%** | [reports/gh.md](./reports/gh.md) |
| **`curl_wget`** | 7 | 2,153 KB | 0.0% | **95.1%** | [reports/curl_wget.md](./reports/curl_wget.md) |
| **`kubectl`** | 8 | 175 KB | 0.7% | **79.7%** | [reports/kubectl.md](./reports/kubectl.md) |
| **`glab`** | 7 | 62 KB | 5.5% | **41.0%** | [reports/glab.md](./reports/glab.md) |
| **`docker`** | 7 | 15 KB | 4.0% | **69.8%** | [reports/docker.md](./reports/docker.md) |
| **`git`** | 6 | 224 KB | 34.0% | **84.3%** | [reports/git.md](./reports/git.md) |
| **`pytest`** | 4 | 1 KB | 53.7% | **93.2%** | [reports/pytest.md](./reports/pytest.md) |
| **`cargo`** | 4 | 90 KB | 19.9% | **95.2%** | [reports/cargo.md](./reports/cargo.md) |
| **`jstest`** | 4 | 5 KB | 33.9% | **65.9%** | [reports/jstest.md](./reports/jstest.md) |
| **`jsdiag`** | 4 | 34 KB | -0.2% | **92.6%** | [reports/jsdiag.md](./reports/jsdiag.md) |
| **`jspkg`** | 5 | 3 KB | 1.2% | **51.9%** | [reports/jspkg.md](./reports/jspkg.md) |
| **`go`** | 5 | 4 KB | 76.6% | **80.7%** | [reports/go.md](./reports/go.md) |
| **`pytool`** | 5 | 8 KB | 50.0% | **69.0%** | [reports/pytool.md](./reports/pytool.md) |
| **`cpp`** | 2 | 3 KB | 91.0% | **95.9%** | [reports/cpp.md](./reports/cpp.md) |
| **`fs`** | 5 | 35 KB | 77.5% | **82.7%** | [reports/fs.md](./reports/fs.md) |
| **Combined** | **83** | **3,096 KB** | **4.8%** | **90.9%** | [REPORT.md](./REPORT.md) |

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
No. Error messages, failing tests, stack traces, and captured `print()` lines from failing tests stay in the output. Even on huge logs, `tkr` keeps the error section in view and saves the full raw text to disk.

**Does it slow anything down?**  
No. It is a single small compiled Rust binary running locally with no network calls or background processes. Linux release binaries are statically linked (`musl`) so they work in Alpine and older containers without glibc issues.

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
| `TOKRIM_MIN_BYTES` | hook floor (`1536` low-ROI) | Minimum raw byte size before compaction triggers (e.g. `4096` or `0`). |
| `TOKRIM_MAX_BYTES` | `20480` | Soft limit (20 KB) before large outputs are shortened and backed up. |
| `TOKRIM_SPILL_DIR` | system temp dir | Custom folder for `.raw` backup files. |
| `TOKRIM_REDACT` | on | Set to `0` to disable deterministic credential and PEM private-key redaction. |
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
