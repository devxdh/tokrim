# tokrim (`tkr`)

**Strip noise from `gh`, `glab`, `kubectl`, `docker`, `git`, `pytest`, `cargo`, `curl`, and `wget` output before your AI coding agent reads it.**

[![CI](https://github.com/devxdh/tokrim/actions/workflows/ci.yml/badge.svg)](https://github.com/devxdh/tokrim/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/devxdh/tokrim)](https://github.com/devxdh/tokrim/releases)
[![Crates.io](https://img.shields.io/crates/v/tokrim)](https://crates.io/crates/tokrim)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)
[![Platforms](https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows-blue)](#install)

[Install](#install) • [Quick Start](#quick-start) • [Real-World Results](#real-world-results) • [What It Cleans](#what-it-cleans) • [How It Works](#how-it-works) • [Configuration](#configuration)

---

When an AI agent runs `gh run view --log`, `gh pr view`, `gh api`, or `curl`, most of what comes back is noise: website navbars, `<script>` tags, base64 images, bot footers, RFC3339 timestamps, and null JSON fields.

`tkr` is a small, single-binary Rust proxy that sits in front of `gh`, `glab`, `kubectl`, `docker`, `git`, `pytest`, `cargo`, `curl`, and `wget`. It cleans output locally using fixed format rules—while keeping code blocks, error traces, valid JSON, and exit codes intact, and saving the raw output to disk if the agent ever needs to `grep` something back.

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
tkr init                          # auto-detect installed global agents in $HOME
tkr init --agy --hook --code-mode # also install PreToolUse hook + Code Mode rules
tkr doctor                        # verify gh/curl/wget and active agent configs
```

Supported global agent configs:

| Agent | Flag | Config Path |
| :--- | :--- | :--- |
| **Antigravity / Gemini CLI** | `--agy` | `~/.gemini/GEMINI.md` |
| **Claude Code** | `--claude` | `~/.claude/CLAUDE.md` |
| **OpenAI Codex CLI** | `--codex` | `~/.codex/AGENTS.md` |
| **OpenCode** | `--opencode` | `~/.config/opencode/AGENTS.md` |
| **Cursor** | `--cursor` | `~/.cursor/rules/tokrim.mdc` |
| **Windsurf** | `--windsurf` | `~/.codeium/windsurf/memories/global_rules.md` |

For project-level tools (**Groq CLI**, **Aider**, **Cline**), run `tkr init --project` to append rules to `./AGENTS.md`.

<details>
<summary>All <code>tkr init</code> flags</summary>

```bash
tkr init --all       # configure all supported global agents
tkr init --dry-run   # preview changes without writing files
tkr init --project   # append rules to ./AGENTS.md
tkr init --hook      # install PreToolUse command rewriting (Antigravity / Claude Code)
tkr init --code-mode # add Code Mode token-efficiency rules
```

</details>

### 2. Run commands (or let the hook rewrite them)

```bash
tkr gh pr view 2356 -R asyncapi/generator -c
tkr gh run view 48542850387 -R asyncapi/generator --log
tkr gh api repos/BurntSushi/ripgrep
tkr curl -sL https://docs.rs/memchr/latest/memchr/
python3 fetch_docs.py | tkr pipe
```

Check cumulative savings anytime:

```bash
tkr stats
```

---

## Real-World Results

Measured on live GitHub, GitLab, Kubernetes, and HTTPS targets (see [REPORT.md](./REPORT.md) and per-tool reports: [gh](./reports/gh.md), [curl/wget](./reports/curl_wget.md), [kubectl](./reports/kubectl.md), [glab](./reports/glab.md)):

| Command | Raw | `tkr` | Saved |
| :--- | ---: | ---: | ---: |
| `gh pr checks 2356 -R asyncapi/generator` | ~584 tok | ~8 tok | **98%** |
| `curl -sL https://en.wikipedia.org/wiki/Rust_(programming_language)` | ~271,203 tok | ~4,486 tok | **98%** |
| `curl -sL https://github.com/asyncapi/generator` | ~95,225 tok | ~5,589 tok | **94%** |
| `curl -sL https://crates.io/api/v1/crates/serde_json` | ~72,390 tok | ~4,942 tok | **93%** |
| `gh run view 48542850387 -R asyncapi/generator --log` | ~58,367 tok | ~8,233 tok | **85%** |
| `gh api repos/asyncapi/generator/pulls/2356` | ~6,275 tok | ~1,593 tok | **74%** |
| `gh api repos/BurntSushi/ripgrep` | ~1,372 tok | ~415 tok | **69%** |
| `curl -sL https://docs.rs/memchr/latest/memchr/` | ~6,611 tok | ~2,306 tok | **65%** |

*(Plain human prose—like a normal issue description—is left untouched so real details stay intact.)*

---

## What It Cleans

| Tool / Command | Pipeline | What `tkr` Does |
| :--- | :--- | :--- |
| `gh pr view/comment`, `gh issue view/comment`, `gh release view`, `gh repo view`, `glab mr/issue/release/repo view` | **Markdown** | Keeps fenced code blocks (` ``` ` / `~~~`) as-is; strips HTML comments, `<svg>`, `<picture>`, base64 images, and badge tables; opens `<details><summary>` blocks. |
| `gh run view --log` / `--log-failed`, `glab ci trace`, `kubectl logs` / `describe`, `docker logs` / `info` | **CI & Pod Logs** | Strips ANSI colors, RFC3339 timestamps, and `##[group]` markers; groups `<job>\t<step>\t` lines under one header per step; collapses duplicate lines into `(xN)`. |
| `gh api`, `gh ... --json`, `glab api`, `kubectl get -o json`, `docker inspect` / `--format json`, HTTP JSON | **JSON** | Drops `null`, empty strings/arrays/objects, and noisy GitHub/GitLab/Kubernetes/Docker boilerplate (`*_url`, `avatar_url`, `_links`, `managedFields`, `GraphDriver`, duplicated PR repos). Keeps `stdout` valid JSON even above 20 KB by structurally trimming oversized arrays. |
| `curl`, `wget -O-` (HTML) | **HTML** | Isolates `<main>`/`<article>` when present; drops `<script>`, `<style>`, `<nav>`, `<footer>`, `<aside>`, `<svg>`; converts headings, lists, links, tables, and `<pre><code class="language-...">` blocks to Markdown. |
| `gh pr diff`, `glab mr diff`, `git diff`, `git show`, `git log -p` | **Diff** | Replaces lockfile (`Cargo.lock`, `package-lock.json`, `yarn.lock`, etc.) and generated/minified (`*.min.js`, `*.snap`, `*.pb.go`, `*.map`) hunks with one-line summaries; keeps source diffs intact (and keeps tiny lockfile-only diffs inline). |
| `git status`, `git log` | **Git** | Strips `(use "git ...")` hints from `git status` without hiding any file; condenses `git log` stanzas into `<sha10> \| <YYYY-MM-DD> \| <author> \| <subject>`. |
| `pytest` | **Pytest** | Strips ANSI, session banners, passing progress/verbose lines, and duplicate warnings into `(xN)`; preserves 100% of `FAILURES`, `ERRORS`, assertion diffs, and captured stdout/stderr for failing tests. |
| `cargo` | **Cargo** | Dual-stream compaction (`stdout` + `stderr`) for `test`, `build`, `check`, `clippy`, `doc`, `bench`, and `fmt --check`. Drops crate progress noise, aggregates passing suites into one line, and deduplicates warnings into `(xN)` while preserving 100% of errors and failing tests. |
| `vitest`, `jest`, `bun test`, `node --test` | **JS/TS Tests** | Dual-stream compaction for JS/TS test runners. Strips ANSI, banners, passing/skipped rows, and internal runner stack frames (`node:internal/test_runner`, `node_modules/vitest`, `node_modules/jest-*`); preserves 100% of failures, assertion diffs, user stack frames, and captured `console.log`. |
| `tsc`, `eslint`, `biome`, `prettier --check` | **JS/TS Diagnostics** | Dual-stream compaction for TypeScript and JS linters/formatters. Preserves every `file:line:col`, error/rule code, message, fix hint, and count while folding repeated `tsc` continuations, `eslint` padding, `biome` borders, and `prettier` progress lines. |
| `gh`/`glab` lists, `gh pr checks`, `gh search`, `kubectl get`/`events`/`top`, `docker ps`/`images`/`system df` | **List** | Collapses tab or multi-space padding into ` \| `-separated columns, trims `YYYY-MM-DDTHH:MM:SSZ` timestamps to `YYYY-MM-DD`, and summarizes passing `gh pr checks` while keeping failing rows. |
| `<cmd> \| tkr pipe` | **Auto-sniff** | Detects JSON, HTML, diffs, CI logs, or Markdown from `stdin` (or accepts `--json`, `--html`, `--md`, `--log`, `--diff`, `--list`). |

---

## How It Works

1. **Allowlist routing**: `tkr` only cleans known-noisy commands. Everything else (`gh auth`, `gh pr checkout`, `--jq`, `curl -o`, `> file` redirects, and binary files) passes straight through unchanged.
2. **Raw file backup**: When `tkr` trims >= 1 KB from a >= 4 KB payload or caps output over 32 KB, it saves the untouched raw output to a private file (`0600`) and prints its path:
   ```text
   [tkr: compacted 228.0KB -> 32.1KB (85% saved) | raw: /run/user/1000/tokrim/gh-1796908325-a1b2c3d4.raw]
   ```
   For long CI logs, `tkr` keeps `error`, `FAIL`, and `panic` lines from the middle of the log even when capped. `.raw` files older than 24 hours are deleted automatically.
3. **Streams and exit codes**: `stdin` and `stderr` pass straight through, exit codes and signals are preserved, and JSON pipelines always print valid JSON to `stdout` (any spill path goes to `stderr`).

---

## Configuration

| Variable | Default | Purpose |
| :--- | :--- | :--- |
| `TOKRIM_BYPASS` | unset | Set to `1` to skip compaction and pass raw output through. |
| `TOKRIM_MAX_BYTES` | `32768` | Output size cap before spilling + capping triggers. |
| `TOKRIM_SPILL_DIR` | `$XDG_RUNTIME_DIR/tokrim` | Directory for `.raw` recovery files (falls back to `/tmp/tokrim-<uid>`). |
| `TOKRIM_STRIP_BOT_FOOTERS` | unset | Set to `1` to strip repetitive bot promo lines (CodeRabbit, Dosu, SonarQube). |

---

## Known Limits

- **JavaScript SPAs**: `curl` only fetches initial server HTML. When a page renders solely in client-side JS (`<div id="root"></div>`), `tkr` falls back to extracting `<title>` and `<meta name="description">`.
- **Bot CAPTCHAs**: If a site returns a bot challenge (like DuckDuckGo HTML), `tkr` prints the challenge notice as-is; use a JSON API instead.
- **Plain-text issues**: Bug reports written in plain prose come back with ~0% cut so details stay intact.

---

## Contributing & License

Contributions are welcome—see [CONTRIBUTING.md](./CONTRIBUTING.md) to get started and [architecture.md](./architecture.md) for how routing, cleaners, and `.raw` spill recovery fit together.

Licensed under [MIT](./LICENSE).
