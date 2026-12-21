<h1 align="center">tokrim (<code>tkr</code>)</h1>

<p align="center">
  <strong>Spend fewer AI tokens on terminal output.</strong>
  <br>
  A small local tool that shortens long command results before your coding agent reads them.
</p>

<p align="center">
  <a href="https://github.com/devxdh/tokrim/actions/workflows/ci.yml"><img src="https://github.com/devxdh/tokrim/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/devxdh/tokrim/releases"><img src="https://img.shields.io/github/v/release/devxdh/tokrim" alt="Release"></a>
  <a href="https://crates.io/crates/tokrim"><img src="https://img.shields.io/crates/v/tokrim" alt="Crates.io"></a>
  <a href="./LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT"></a>
  <a href="#install"><img src="https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows-blue" alt="Platforms"></a>
</p>

<p align="center">
  <a href="#install">Install</a> &bull;
  <a href="#quick-start">Quick Start</a> &bull;
  <a href="#real-results">Real Results</a> &bull;
  <a href="#reports">Reports</a> &bull;
  <a href="#what-it-supports">Supported Tools</a> &bull;
  <a href="#settings">Settings</a>
</p>

---

AI coding agents burn through your token limit quickly when commands print long logs, passing test lists, repeated errors, or huge web pages.

**Tokrim** (`tkr`) runs on your computer before your agent reads that output. It removes the repetitive parts and keeps what matters — real errors, file paths, line numbers, code, and exit codes — so your sessions last longer and cost less. It works with **40 common tools** (`gh`, `glab`, `kubectl`, `docker`, `git`, `pytest`, `ruff`, `mypy`, `pip`/`pip3`, `uv`, `cargo`, `go`, `golangci-lint`, `terraform`, `tofu`, `aws`, `gcloud`, `az`, `mvn`, `gradle`, `ctest`, `make`, `ninja`, `vitest`, `jest`, `bun`, `node --test`, `tsc`, `eslint`, `biome`, `prettier --check`, `npm`, `npx`, `pnpm`, `yarn`, `vite build`, `esbuild`, `next`, `curl`, `wget`) plus any piped script output (`| tkr pipe`).

Nothing is ever lost for good. Whenever `tkr` shortens a result, it saves the full original text to a local file on your computer and prints the path. If your agent ever needs a missing line, it reads that file instead of running the command again.

## What You Get

- **Longer sessions on the same limit:** trims repetitive output from builds, tests, git history, GitHub/GitLab, Docker, Kubernetes, and web fetches.
- **One-command setup:** works with Antigravity, Claude Code, Codex, OpenCode, Cursor, Windsurf, and project `AGENTS.md` files.
- **Errors and code stay intact:** failing tests, error messages, file locations, code blocks, and valid JSON are preserved.
- **Safe and private:** runs 100% locally with simple fixed rules — no extra AI calls, no accounts, no tracking, no background server.
- **Works alongside `rtk`:** run `tkr init --exclude-rtk` if you already use `rtk` so the two tools do not overlap.
- **Free and cross-platform:** single MIT-licensed binary for Linux, macOS, and Windows.

---

## Real Results

We publish **two** sets of numbers in [REPORT.md](./REPORT.md) so you can see both what gets trimmed from command output and what that saves on a real AI bill:

- **Command output cut (91.5%)** measures how much text `tkr` removes before your agent reads it.
- **Total API tokens saved (47.0%)** measures the real end-to-end bill across a full chat — including your prompts, the agent's replies, and tool definitions, which `tkr` does not control.

### Full AI Agent Run (16 real tasks, Gemini API)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated Calls | Failed Calls | Cut-off Outputs | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` (no tool) | 332,179 (baseline) | 49 | 5 | 21 | 14 | 36/43 |
| `rtk 1.3.0` | 385,186 (-16.0%) | 63 | 14 | 35 | 12 | 35/43 |
| **`tkr`** | **176,106 (47.0% saved)** | **43** | **1** | **21** | **0** | **38/43** |

In the same 16 tasks, `tkr` used **54.3% fewer total API tokens than `rtk`**, led on accuracy (**38/43** vs 36/43 `raw`), and prevented every output from hitting the agent's size limit. Full trace: [`reports/agent_eval.md`](./reports/agent_eval.md).

> **Latest head-to-head (`rtk 1.4.0` vs `tkr 1.7.0`, 36 identical commands):** `tkr` cut **77.9%** of combined `stdout + stderr` vs `rtk` **36.2%** (**65.3% smaller than `rtk`**) and matched `raw` fact recall (**52/55** vs `rtk` **49/55**). See [`reports/agents/GEMINI_HELIUM_TEST.md`](./reports/agents/GEMINI_HELIUM_TEST.md) and [`reports/agents/`](./reports/agents/README.md).

### Savings by Tool (78 real commands)

Every link below opens a short report with exact command-by-command numbers and that tool's Gemini API summary:

| Tool | Commands Tested | Raw Size | `rtk 1.3.0` Cut | **`tkr` Cut** | Report |
| :--- | ---: | ---: | ---: | ---: | :--- |
| **GitHub (`gh`)** | 10 | 292 KB | 3.3% | **83.1%** | [reports/gh.md](./reports/gh.md) |
| **Web (`curl` & `wget`)** | 7 | 2,159 KB | 0.0% | **94.9%** | [reports/curl_wget.md](./reports/curl_wget.md) |
| **Kubernetes (`kubectl`)** | 8 | 179 KB | 0.7% | **79.7%** | [reports/kubectl.md](./reports/kubectl.md) |
| **GitLab (`glab`)** | 7 | 67 KB | 5.1% | **43.3%** | [reports/glab.md](./reports/glab.md) |
| **Docker (`docker`)** | 7 | 15 KB | 3.3% | **53.4%** | [reports/docker.md](./reports/docker.md) |
| **Git (`git`)** | 6 | 478 KB | 33.9% | **94.4%** | [reports/git.md](./reports/git.md) |
| **Python (`pytest`)** | 4 | 1 KB | 53.8% | **93.1%** | [reports/pytest.md](./reports/pytest.md) |
| **Rust (`cargo`)** | 4 | 43 KB | 24.6% | **94.1%** | [reports/cargo.md](./reports/cargo.md) |
| **JS/TS Tests (`bun`, `node`)** | 4 | 5 KB | 33.9% | **65.9%** | [reports/jstest.md](./reports/jstest.md) |
| **JS/TS Checks (`tsc`, `eslint`, `biome`, `prettier`)** | 4 | 34 KB | -0.2% | **92.6%** | [reports/jsdiag.md](./reports/jsdiag.md) |
| **JS/TS Runners & Bundlers (`npm`, `npx`, `pnpm`, `yarn`, `vite`, `esbuild`, `next`)** | 5 | 3 KB | 1.2% | **51.9%** | [reports/jspkg.md](./reports/jspkg.md) |
| **Go (`go test`, `go vet`, `go build`)** | 5 | 4 KB | 76.6% | **80.7%** | [reports/go.md](./reports/go.md) |
| **Python Lint & Env (`ruff`, `mypy`, `pip`, `uv`)** | 5 | 8 KB | 50.0% | **69.0%** | [reports/pytool.md](./reports/pytool.md) |
| **C/C++ Build & Test (`ninja`, `ctest`)** | 2 | 3 KB | 91.0% | **95.9%** | [reports/cpp.md](./reports/cpp.md) |
| **Combined** | **78** | **3,293 KB** | **6.1%** | **91.5%** | [REPORT.md](./REPORT.md) |

*Note: On `pytest`, `rtk` prints a slightly smaller output on failing tests because it leaves out `print()` lines captured from the failing test. `tkr` keeps those lines so your agent can debug without re-running.*

### Reports

Latest release: **`v1.8.0`**. Each report records the exact `tkr`/`rtk` versions it was measured on:

- **[Benchmark Overview (`REPORT.md`)](./REPORT.md)** — 78 real commands across 13 suites (**91.5%** cut) and links to every per-tool report.
- **[Full Gemini API Eval (`reports/agent_eval.md`)](./reports/agent_eval.md)** — 16 multi-turn tasks (**47.0%** total API tokens saved vs `raw`, **0** cut-off outputs, **38/43** accuracy).
- **[Gemini Helium Head-to-Head (`reports/agents/GEMINI_HELIUM_TEST.md`)](./reports/agents/GEMINI_HELIUM_TEST.md)** — 36 identical commands (`rtk 1.4.0` vs `tkr 1.7.0`, **77.9%** vs **36.2%**, **52/55** facts) · [execution log](./reports/agents/GEMINI_HELIUM_LOG.md).
- **[Community Agent Reports (`reports/agents/`)](./reports/agents/README.md)** — run your own with [`.agents/skills/agent-benchmark/SKILL.md`](./.agents/skills/agent-benchmark/SKILL.md).

### What a Shortened Output Looks Like

Here is a real `tsc --noEmit` run with 40 repeated TypeScript errors (**8,396 bytes → 648 bytes, 92% smaller**):

```text
# Without tkr: repeats the full multi-line error 40 times
src/errors.ts(5,10): error TS2345: Argument of type '{ ... }' is not assignable...
  Types of property 'id' are incompatible.
    Type 'string' is not assignable to type 'number'.
... (39 more times)

# With tkr: keeps every unique error, the root cause, the line numbers, and a backup file
src/errors.ts error TS2345 (x20, lines 5, 8, 11, 14, 17, 20, 23, 26, +12 more): ...
  Types of property 'id' are incompatible. -> Type 'string' is not assignable to type 'number'.
tsc: 40 error(s) [TS2345 x40]
[tkr: compacted 8.2KB -> 648B (92% saved, -76 lines) | raw: /run/user/1000/tokrim/tsc-...raw]
```

Plain English text — like a normal GitHub issue description — is left untouched so real details stay intact.

---

## Install

Pick whichever option you already use:

```bash
# Homebrew (macOS & Linux)
brew install devxdh/tap/tkr

# Cargo (Rust users)
cargo install tokrim

# Direct installer with SHA-256 checksum verification (Linux, macOS, & Android/Termux)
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

---

## Quick Start

After installing, connect `tkr` to your coding agent:

```bash
tkr init                           # finds the AI agents installed on your computer
tkr init --agy --hook --code-mode  # Antigravity plugin + auto-rewrite hook + extra saving tips
tkr doctor                         # checks that everything is wired up properly
tkr stats                          # shows per-tool savings, spills, bars & est. $ (--tool, --json, --no-color)
tkr update                         # updates tkr and refreshes your saved rules
```

### Supported AI Coding Agents

| Agent | Setup Flag | Where Rules Are Saved |
| :--- | :--- | :--- |
| **Antigravity (`agy`)** | `--agy` | `~/.gemini/config/plugins/tokrim/rules/AGENTS.md` (native plugin) |
| **Claude Code** | `--claude` | `~/.claude/CLAUDE.md` |
| **OpenAI Codex CLI** | `--codex` | `~/.codex/AGENTS.md` |
| **OpenCode** | `--opencode` | `~/.config/opencode/AGENTS.md` |
| **Cursor** | `--cursor` | `~/.cursor/rules/tokrim.mdc` |
| **Windsurf** | `--windsurf` | `~/.codeium/windsurf/memories/global_rules.md` |

Using a project-based tool like **Groq CLI**, **Aider**, or **Cline**? Run `tkr init --project` inside your repo to add the rules to `./AGENTS.md`.

<details>
<summary>More <code>tkr init</code> options</summary>

```bash
tkr init --all              # add rules for every supported agent
tkr init --dry-run          # preview changes without touching any files
tkr init --project          # add rules to ./AGENTS.md in the current folder
tkr init --hook             # auto-rewrite commands for Antigravity or Claude Code
tkr init --code-mode        # add extra rules that encourage smaller, batched reads
tkr init --exclude-rtk      # tell rtk to skip tools that tkr already handles
tkr init --upgrade-existing # update only the agents you previously configured
tkr init --remove           # cleanly remove tkr's rules
```

</details>

---

## What It Supports

You can also run `tkr` directly in front of any supported command:

| Area | Commands | What `tkr` Cleans Up |
| :--- | :--- | :--- |
| **GitHub & GitLab** | `gh` and `glab` (PRs/MRs, issues, CI logs, checks, lists, releases, API) | Removes bot comments, HTML badges, empty API fields, and passing CI steps while keeping failing checks, links, and code blocks. |
| **Web & APIs** | `curl`, `wget -O-` | Turns long web pages into clean text/Markdown (skipping navbars, scripts, and footers) and trims empty fields from JSON responses. |
| **Rust** | `cargo` (`test`, `build`, `check`, `clippy`, `doc`, `bench`, `fmt --check`) | Hides long crate compile lists, keeps test counts per suite, lists only files needing `cargo fmt`, and keeps all errors and warnings. |
| **Go** | `go` (`test`, `build`, `vet`, `doc`), `golangci-lint` | Drops passing verbose logs/`t.Log` and no-test packages; puts `FAIL <TestName>` above its logs, keeps exact `file:line:col`, and groups repeated errors. |
| **Infra & Cloud** | `terraform`/`tofu` (`plan`, `validate`, `show`, `output`), `aws`, `gcloud`, `az` (read-only JSON) | Strips `Refreshing state...` and unchanged resource attributes while keeping `+`/`~`/`-` diffs, errors, and warnings; trims cloud JSON responses. |
| **Java/Kotlin & C/C++** | `mvn`/`mvnw`, `gradle`/`gradlew`, `ctest`, `make`, `ninja` | Drops Maven/Gradle download and `UP-TO-DATE` noise, passing `ctest` rows, and `ninja` build steps; groups compiler warnings and keeps all failures/errors. |
| **Python** | `pytest`, `ruff` (`check`, `format --check`), `mypy`, `pip`/`pip3` (`list`, `install`), `uv` (`sync`, `pip list/install/check`) | Hides passing tests, source gutters, and download bars; groups repeated `ruff`/`mypy` codes per file and keeps failures, captured `print()`, conflicts, and fix hints. |
| **JavaScript & TypeScript** | `vitest`, `jest`, `bun`, `node --test`, `tsc`, `eslint`, `biome`, `prettier --check`, `npm`, `npx`, `pnpm`, `yarn`, `vite build`, `esbuild`, `next` | Hides passing tests, funding notices, and internal frames; groups repeated linter/TypeScript errors and collapses bundler asset output. |
| **Git** | `git` (`status`, `log`, `diff`, `show`, `branch`, `stash list/show`) | Removes beginner hint lines, turns `git log` entries into one line per commit, and replaces giant lockfile diffs with a short note. |
| **Docker & Kubernetes** | `docker`, `kubectl` (read-only status, logs, describe, events, JSON) | Trims empty table padding and large repeated metadata while keeping resource names, statuses, and errors. |
| **Any Script** | `<command> \| tkr pipe` | Auto-detects JSON, HTML, diffs, logs, or Markdown piped from your own scripts. |

**What `tkr` leaves alone:** commands that change files or publish things (like `git commit`, `gh api -X POST`, `eslint --fix`, `prettier --write`), commands where you asked for exact formatting (`--jq`, `--template`, `-o`), outputs saved to a file (`> out.txt`), and binary downloads.

---

## How Recovery Works

When `tkr` shortens a large output, it prints a single recovery line pointing to the full original text:

```text
[tkr: compacted 228.0KB -> 20.1KB (91% saved, -1,420 lines) | raw: /run/user/1000/tokrim/gh-...raw]
```

- The backup file is stored privately on your computer (`0600` permissions) and deleted automatically after 24 hours.
- For text logs, the line also tells your agent how many lines were removed and whether any error-like lines exist in the backup file.
- For JSON API responses, `tkr` keeps `stdout` as valid JSON and prints the backup path on `stderr` so nothing breaks if a tool parses the JSON.

---

## Settings

Most people never need to change these. All settings are optional environment variables:

| Variable | Default | What It Does |
| :--- | :--- | :--- |
| `TOKRIM_BYPASS` | off | Set to `1` to temporarily turn off compaction and see raw output. |
| `TOKRIM_MAX_BYTES` | `20480` | Soft size limit (20 KB) before large outputs are shortened and backed up. |
| `TOKRIM_SPILL_DIR` | system temp dir | Custom folder for `.raw` backup files. |
| `TOKRIM_STRIP_BOT_FOOTERS` | off | Set to `1` to remove repeated promo lines from bots like CodeRabbit and Dosu. |
| `TOKRIM_NO_UPDATE_CHECK` | off | Set to `1` (or `NO_UPDATE_NOTIFIER=1` / `CI=true`) to hide update notices. |

---

## Common Questions

**Will `tkr` ever make my agent miss an error?**  
No. Error messages, failing tests, stack traces, and `print()` lines from failing tests stay in the output. Even if a log is huge, `tkr` keeps the error section in view and saves the full log to a `.raw` file.

**Does `tkr` slow down my commands?**  
No. It is a small compiled Rust program running locally on your machine with no network requests or background processes.

**Does it work with JavaScript sites that only load with JS?**  
`curl` only downloads the initial HTML page. If a page has no content before JavaScript runs, `tkr` falls back to its title and meta description.

**Can I use `tkr` together with `rtk`?**  
Yes. Run `tkr init --exclude-rtk` so `rtk` skips the 40 tools that `tkr` handles instead of wrapping them twice.

**How do I see my savings or health check?**  
Run `tkr stats` (per-tool table, `.raw` spills, visual bars, and est. `$` saved; supports `--tool <name>`, `--json`, `--no-color`, `--reset`) and `tkr doctor` (supports `--quiet` and `--json` with exact copy-paste fix commands).

---

## Remote & Container Setup

`tkr` runs wherever your agent executes shell commands and reads config files:

- **SSH / Remote Linux hosts** (Antigravity, Claude Code, Codex, OpenCode, Cursor, Windsurf): install `tkr` **on the remote host** (not your laptop), then run `tkr init --yes --hook`. On Antigravity SSH, hooks write the full binary path into `hooks.json` so they work even with minimal non-interactive `PATH`. If you edited `~/.bashrc` or `~/.zshrc`, reconnect your SSH server.
- **Antigravity Remote Control** (browser/mobile → your local machine): already works out of the box since execution stays local.
- **Antigravity Remote Agents** (cloud sandbox / `agy --remote-agent`): each session starts fresh, so put the install command in **Project Settings → Environment → Setup script** or `.agents/environment.json`:
  ```json
  {
    "install": "curl -fsSL https://raw.githubusercontent.com/devxdh/tokrim/main/install.sh | sh && \"$HOME/.local/bin/tkr\" init --agy --hook --yes"
  }
  ```
- **Devcontainers / Codespaces**: add the same command to `postCreateCommand` in `.devcontainer/devcontainer.json` (swap `--agy --hook` for `--claude --hook`, `--codex`, `--opencode`, `--cursor`, or `--windsurf` — or omit it to auto-detect installed agents).

---

## Contributing & License

Want to report a bug, improve a rule, or add a new tool? Read [CONTRIBUTING.md](./CONTRIBUTING.md), [ARCHITECTURE.md](./ARCHITECTURE.md), and the step-by-step guide in [.agents/skills/add-tool/SKILL.md](./.agents/skills/add-tool/SKILL.md).

You can also reproduce our benchmarks anytime using [`scripts/bench/run.py`](./scripts/bench/run.py), [`scripts/bench/agent_eval.py`](./scripts/bench/agent_eval.py), or run a head-to-head comparison with your own AI agent using [`.agents/skills/agent-benchmark/SKILL.md`](./.agents/skills/agent-benchmark/SKILL.md) (see [`reports/agents/`](./reports/agents/README.md)).

Licensed under [MIT](./LICENSE).
