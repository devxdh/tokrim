# tokrim (`tkr`)

**Stop burning AI coding tokens on noisy CLI output — keep errors, diffs, valid JSON, and exit codes intact.**

[![CI](https://github.com/devxdh/tokrim/actions/workflows/ci.yml/badge.svg)](https://github.com/devxdh/tokrim/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/devxdh/tokrim)](https://github.com/devxdh/tokrim/releases)
[![Crates.io](https://img.shields.io/crates/v/tokrim)](https://crates.io/crates/tokrim)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)
[![Platforms](https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows-blue)](#install)

[Why `tkr`?](#why-tkr) • [Real-World Results](#real-world-results) • [Install](#install) • [Quick Start](#quick-start) • [What It Cleans](#what-it-cleans) • [How It Works](#how-it-works) • [Configuration](#configuration)

---

## Why `tkr`?

When your AI coding agent runs `tsc --noEmit`, `eslint`, `biome check`, `cargo test`, `vitest`, `pytest`, `git diff`, `gh run view --log`, or `curl`, most of what floods context is noise: duplicated type-expansion trees, passing test rows, bot footers, navbars, ANSI colors, and null JSON fields.

```text
# Before: tkr tsc --noEmit (8,396 B -> 648 B, 92% cut)
src/errors.ts(5,10): error TS2345: Argument of type '{ ... }' is not assignable...
  Types of property 'id' are incompatible.
    Type 'string' is not assignable to type 'number'.
... (repeats 40x across the file)

# After: every unique error, nested cause, and line reference kept
src/errors.ts error TS2345 (x20, lines 5, 8, 11, 14, 17, 20, 23, 26, +12 more): ...
  Types of property 'id' are incompatible. -> Type 'string' is not assignable to type 'number'.
tsc: 40 error(s) [TS2345 x40]
[tkr: compacted 8.2KB -> 648B (92% saved, -76 lines) | raw: /run/user/1000/tokrim/tsc-...raw]
```

`tkr` is a single, small, zero-LLM Rust binary supporting **17 CLI tools**: `gh`, `glab`, `kubectl`, `docker`, `git`, `pytest`, `cargo`, `vitest`, `jest`, `bun test`, `node --test`, `tsc`, `eslint`, `biome`, `prettier --check`, `curl`, and `wget` — plus `<cmd> | tkr pipe` for any script output.

---

## Real-World Results

We publish **both** numbers so you can trust what you actually save ([REPORT.md](./REPORT.md)):

### 1. Real End-to-End Agentic API Tokens (12 tasks, Gemini API)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Harness Spills | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 169,727 (baseline) | 26 | 0 | 8 | 13 | 26/30 |
| `rtk` | 360,647 (**-112.5%**) | 51 | 9 | 24 | 12 | 20/30 |
| **`tkr`** | **121,499 (28.4% saved)** | **26** | **0** | **8** | **0** | **23/30** |

**66.3% fewer total API tokens than `rtk`**, with **0 repeated calls** and **0 harness spills**. Full command-by-command audit log: [`reports/agent_eval.md`](./reports/agent_eval.md).

### 2. Deterministic Isolated Output Cuts (61 targets, 10 tool suites)

- **Combined:** Raw `2,974,368 B` (~743,592 tok) → **`tkr` `290,135 B` (90.2% cut)** | `rtk` `2,862,103 B` (3.8%)
- Per-tool breakdowns (each with its own `agent_eval` mini-table):
  [gh](./reports/gh.md) (83.1%) · [curl/wget](./reports/curl_wget.md) (94.9%) · [kubectl](./reports/kubectl.md) (73.7%) · [glab](./reports/glab.md) (43.3%) · [docker](./reports/docker.md) (53.4%) · [git](./reports/git.md) (81.0%) · [pytest](./reports/pytest.md) (92.1%) · [cargo](./reports/cargo.md) (94.6%) · [jstest](./reports/jstest.md) (66.7%) · [jsdiag](./reports/jsdiag.md) (92.6%)

*(Plain human prose — like a normal issue description — is left untouched so real details stay intact.)*

---

## Install

### Homebrew (macOS & Linux)

```bash
brew install devxdh/tap/tkr
```

### Cargo (crates.io)

```bash
cargo install tokrim
```

### Install Scripts (SHA-256 Verified)

**Linux & macOS** (installs `tkr` to `~/.local/bin`):

```bash
curl -fsSL https://raw.githubusercontent.com/devxdh/tokrim/main/install.sh | bash
```

**Windows (PowerShell)** (installs `tkr.exe` to `%LOCALAPPDATA%\tokrim\bin`):

```powershell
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

### 1. Wire it into your AI agent

```bash
tkr init                           # auto-detect installed agents in $HOME
tkr init --agy --hook --code-mode  # Antigravity plugin rules + PreToolUse hook + Code Mode
tkr doctor                         # verify upstream binaries, rtk coexistence, and configs
tkr update                         # upgrade via Homebrew/Cargo/installer and refresh rules
```

| Agent | Flag | Installed Path |
| :--- | :--- | :--- |
| **Antigravity (`agy`)** | `--agy` | `~/.gemini/config/plugins/tokrim/rules/AGENTS.md` *(native plugin)* |
| **Claude Code** | `--claude` | `~/.claude/CLAUDE.md` *(version-tagged block)* |
| **OpenAI Codex CLI** | `--codex` | `~/.codex/AGENTS.md` *(version-tagged block)* |
| **OpenCode** | `--opencode` | `~/.config/opencode/AGENTS.md` *(version-tagged block)* |
| **Cursor** | `--cursor` | `~/.cursor/rules/tokrim.mdc` *(alwaysApply frontmatter)* |
| **Windsurf** | `--windsurf` | `~/.codeium/windsurf/memories/global_rules.md` *(version-tagged block)* |

For project-level tools (**Groq CLI**, **Aider**, **Cline**), run `tkr init --project` to append rules to `./AGENTS.md`.

<details>
<summary>All <code>tkr init</code> flags</summary>

```bash
tkr init --all              # configure all supported global agents
tkr init --dry-run          # preview changes without writing files
tkr init --project          # append rules to ./AGENTS.md
tkr init --hook             # install PreToolUse rewriting (Antigravity / Claude Code)
tkr init --code-mode        # add Code Mode token-efficiency rules
tkr init --exclude-rtk      # exclude tkr-owned tools in rtk's [hooks].exclude_commands
tkr init --upgrade-existing # refresh only already-configured tokrim rules
tkr init --remove           # remove tokrim-owned rules cleanly
```

</details>

### 2. Run commands (or let the hook rewrite them)

```bash
tkr gh pr view 2356 -R asyncapi/generator -c
tkr gh run view 48542850387 -R asyncapi/generator --log
tkr cargo test --locked
tkr bun test
tkr tsc --noEmit
tkr biome check src/
tkr curl -sL https://docs.rs/memchr/latest/memchr/
python3 fetch_docs.py | tkr pipe
```

Check cumulative savings anytime with `tkr stats`.

---

## What It Cleans

| Tool / Command | Pipeline | What `tkr` Does |
| :--- | :--- | :--- |
| `gh pr/issue/release/repo view`, `glab mr/issue/release/repo view` | **Markdown** | Protects fenced code blocks; strips HTML comments, `<svg>`, `<picture>`, base64 images, badge tables; unfolds `<details><summary>`. |
| `gh run view --log`, `glab ci trace`, `kubectl logs`/`describe`, `docker logs`/`info` | **Logs / Describe** | Strips ANSI, RFC3339 timestamps (offset-safe), and `##[group]` markers; groups `<job>\t<step>\t` lines; collapses duplicates into `(xN)`. |
| `gh api`/`--json`, `glab api`, `kubectl -o json`, `docker inspect`/`--format json`, HTTP JSON | **JSON** | Drops `null`/empty fields and noisy metadata (`*_url`, `permissions`, zero `reactions`, `managedFields`, `GraphDriver`). Always emits valid JSON on `stdout`. |
| `curl`, `wget -O-` (HTML) | **HTML** | Isolates `<main>`/`<article>`; drops `<script>`, `<style>`, `<nav>`, `<footer>`, `<aside>`, `<svg>`; converts tables, lists, links, and code blocks to Markdown. |
| `gh pr diff`, `glab mr diff`, `git diff`/`show`/`log -p` | **Diff** | Replaces lockfile and generated/minified hunks with one-line summaries; keeps source diffs intact. |
| `git status`, `git log` | **Git** | Strips `(use "git ...")` hints; condenses `git log` stanzas into `<sha10> \| <YYYY-MM-DD> \| <author> \| <subject>`. |
| `pytest` | **Pytest** | Strips banners and passing rows; keeps warning summaries on passing runs and 100% of `FAILURES`, `ERRORS`, diffs, and captured `stdout`/`stderr`. |
| `cargo` (`test`, `build`, `check`, `clippy`, `doc`, `bench`, `fmt --check`) | **Cargo** | Dual-stream (`stdout` + `stderr`). Drops crate progress noise, keeps per-suite pass counts, summarizes `fmt --check` per file, deduplicates warnings into `(xN)`, preserves 100% of errors and failures. |
| `vitest`, `jest`, `bun test`, `node --test` | **JS/TS Tests** | Dual-stream. Strips ANSI, banners, passing rows, and internal runner frames (`node:internal/test_runner`, `node_modules/vitest`, `node_modules/jest-*`); keeps all failures, diffs, user frames, and `console.log`. |
| `tsc`, `eslint`, `biome` (`check`/`lint`/`format`/`ci`), `prettier --check` | **JS/TS Diagnostics** | Dual-stream. Groups repeated errors/rules per file with line references, keeps nested `tsc` causes, fix hints, and counts; drops snippet gutters and spacing noise. |
| `gh`/`glab` lists, `gh pr checks`, `gh run view`, `gh search`, `kubectl get`/`events`/`top`, `docker ps`/`images` | **List** | Compact ` \| ` tables, shortened dates, passing checks/jobs collapsed to counts while keeping failing rows and URLs. |
| `<cmd> \| tkr pipe` | **Auto-sniff** | Detects JSON, HTML, diffs, logs, or Markdown from `stdin` (or pass `--json`, `--html`, `--md`, `--log`, `--diff`, `--list`). |

---

## How It Works

1. **Allowlist routing:** Only known-noisy read-only commands are compacted. Mutating commands (`gh api -X POST`, `git branch new-name`, `eslint --fix`, `prettier --write`), `--jq`, `-o`, `> file` redirects, and binaries pass straight through.
2. **`.raw` spill recovery:** When output is trimmed or capped, the full untouched raw bytes are saved to a private `0600` file (24h TTL) with a pointer including dropped-line and unshown error counts:
   ```text
   [tkr: compacted 228.0KB -> 20.1KB (91% saved, -1,420 lines) | raw: /run/user/1000/tokrim/gh-...raw]
   ```
   For JSON pipelines, `stdout` stays valid JSON and the pointer prints strictly to `stderr`.
3. **Exit codes & streams:** `stdin`, exit codes, and signals are preserved identically. Dual-stream tools (`cargo`, JS/TS tests & diagnostics) compact `stdout` and `stderr` in parallel threads without deadlocking.

---

## Configuration

| Variable | Default | Purpose |
| :--- | :--- | :--- |
| `TOKRIM_BYPASS` | unset | Set to `1` to skip compaction and pass raw output through. |
| `TOKRIM_MAX_BYTES` | `20480` | Soft output cap before Tier-2 spilling + capping triggers. |
| `TOKRIM_SPILL_DIR` | `$XDG_RUNTIME_DIR/tokrim` | Directory for `.raw` recovery files (fallback: `/tmp/tokrim-<uid>`). |
| `TOKRIM_STRIP_BOT_FOOTERS` | unset | Set to `1` to strip repetitive bot promo lines (CodeRabbit, Dosu, SonarQube). |
| `TOKRIM_NO_UPDATE_CHECK` | unset | Set to `1` (or `NO_UPDATE_NOTIFIER=1` / `CI=true`) to disable `stderr` update notices. |

---

## Contributing & License

Contributions are welcome — see [CONTRIBUTING.md](./CONTRIBUTING.md), [ARCHITECTURE.md](./ARCHITECTURE.md), and the guarded contributor skill [.agents/skills/add-tool/SKILL.md](./.agents/skills/add-tool/SKILL.md).

Licensed under [MIT](./LICENSE).
