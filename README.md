<h1 align="center">tokrim (<code>tkr</code>)</h1>

<p align="center">
  <strong>Local CLI output compactor for AI coding agents.</strong>
  <br>
  Reduces tokens from CLI, web, and API responses while keeping valid JSON, diffs, and error traces.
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
  <a href="#benchmarks">Benchmarks</a> &bull;
  <a href="#supported-tools">Supported Tools</a> &bull;
  <a href="#configuration">Configuration</a> &bull;
  <a href="./REPORT.md">Full Report</a>
</p>

---

`tkr` is a single Rust binary that runs locally between your AI coding agent and 17 CLI tools: `gh`, `glab`, `kubectl`, `docker`, `git`, `pytest`, `cargo`, `vitest`, `jest`, `bun test`, `node --test`, `tsc`, `eslint`, `biome`, `prettier --check`, `curl`, and `wget` — plus `<cmd> | tkr pipe` for arbitrary script output.

It strips repetitive formatting, progress lines, and API boilerplate using fixed rules (no LLM calls, no daemon, no telemetry). Exit codes, signals, code blocks, assertion diffs, captured `stdout`, and valid JSON are preserved. When output is trimmed or capped, the untouched raw output is written to a private `0600` `.raw` file so the agent can `grep` or read missing lines instead of re-running commands.

## Key Characteristics

- **Allowlist-based routing:** only known read-only commands are compacted; mutating commands, `--jq`, `--template`, `-o`, `> file` redirects, and binary streams pass through unchanged.
- **Dual-stream capture:** compacts both `stdout` and `stderr` in parallel for `cargo`, JS/TS test runners, and JS/TS diagnostics without deadlocking.
- **Valid JSON guaranteed:** JSON pipelines never append text pointers to `stdout`; oversized JSON is trimmed structurally and the `.raw` path goes to `stderr`.
- **Agent integration:** native Antigravity plugin (`rules/AGENTS.md` and `PreToolUse` hook), Claude Code hook, plus Codex, OpenCode, Cursor, Windsurf, and project-level `./AGENTS.md`.
- **Coexists with `rtk`:** `tkr init --exclude-rtk` adds `tkr`-owned tools to `rtk`'s `[hooks].exclude_commands`.
- **Cross-platform:** standalone MIT-licensed binary for Linux, macOS, and Windows.

---

## Benchmarks

Both real end-to-end API tokens and isolated CLI byte cuts are published in [REPORT.md](./REPORT.md). Isolated byte cuts are larger than total session savings because system prompts, tool schemas, and assistant responses stay constant.

### End-to-End Agentic API Tokens (12 tasks, Gemini API)

| Mode | Total API Tokens (vs `raw`) | Turns | Repeated | Failed | Harness Spills | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 169,727 (baseline) | 26 | 0 | 8 | 13 | 26/30 |
| `rtk 1.3.0` | 360,647 (-112.5%) | 51 | 9 | 24 | 12 | 20/30 |
| **`tkr`** | **121,499 (28.4% saved)** | **26** | **0** | **8** | **0** | **23/30** |

`tkr` used **66.3% fewer total API tokens than `rtk`** across the same 12 tasks, with 0 repeated calls and 0 harness spills. Full command-by-command trace: [`reports/agent_eval.md`](./reports/agent_eval.md).

### Deterministic Isolated Output Cuts (61 targets, 10 suites)

| Tool | Targets | Raw | `rtk 1.3.0` | **`tkr`** | Report |
| :--- | ---: | ---: | ---: | ---: | :--- |
| `gh` | 10 | 292 KB | 3.3% | **83.1%** | [gh.md](./reports/gh.md) |
| `curl` & `wget` | 7 | 2,159 KB | 0.0% | **94.9%** | [curl_wget.md](./reports/curl_wget.md) |
| `kubectl` | 8 | 162 KB | 0.6% | **73.7%** | [kubectl.md](./reports/kubectl.md) |
| `glab` | 7 | 67 KB | 5.1% | **43.3%** | [glab.md](./reports/glab.md) |
| `docker` | 7 | 15 KB | 3.3% | **53.4%** | [docker.md](./reports/docker.md) |
| `git` | 6 | 183 KB | 38.0% | **81.0%** | [git.md](./reports/git.md) |
| `pytest` | 4 | 18 KB | 95.2% | **92.1%** | [pytest.md](./reports/pytest.md) |
| `cargo` | 4 | 38 KB | 24.5% | **94.6%** | [cargo.md](./reports/cargo.md) |
| `jstest` | 4 | 5 KB | 35.5% | **66.7%** | [jstest.md](./reports/jstest.md) |
| `jsdiag` | 4 | 34 KB | -0.2% | **92.6%** | [jsdiag.md](./reports/jsdiag.md) |
| **Combined** | **61** | **2,974 KB** | **3.8%** | **90.2%** | [REPORT.md](./REPORT.md) |

### Example (`tsc --noEmit`: 8,396 B → 648 B, 92% reduction)

```text
# Raw (40 repeated error blocks)
src/errors.ts(5,10): error TS2345: Argument of type '{ ... }' is not assignable...
  Types of property 'id' are incompatible.
    Type 'string' is not assignable to type 'number'.
... (repeats 40 times)

# Compacted (unique errors, nested cause, line numbers, and summary kept)
src/errors.ts error TS2345 (x20, lines 5, 8, 11, 14, 17, 20, 23, 26, +12 more): ...
  Types of property 'id' are incompatible. -> Type 'string' is not assignable to type 'number'.
tsc: 40 error(s) [TS2345 x40]
[tkr: compacted 8.2KB -> 648B (92% saved, -76 lines) | raw: /run/user/1000/tokrim/tsc-...raw]
```

---

## Install

```bash
# Homebrew (macOS & Linux)
brew install devxdh/tap/tkr

# Cargo (crates.io)
cargo install tokrim

# Shell installer — SHA-256 verified (Linux & macOS -> ~/.local/bin)
curl -fsSL https://raw.githubusercontent.com/devxdh/tokrim/main/install.sh | bash
```

```powershell
# Windows (PowerShell -> %LOCALAPPDATA%\tokrim\bin)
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

```bash
tkr init                           # auto-detect installed AI agents
tkr init --agy --hook --code-mode  # Antigravity plugin rules + hook + Code Mode
tkr doctor                         # check binaries, rtk coexistence, and configs
tkr stats                          # show cumulative bytes and tokens saved
tkr update                         # upgrade binary and refresh existing rules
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
tkr init --remove           # remove tokrim-owned rules
```

</details>

---

## Supported Tools

| Tool / Command | Pipeline | Behavior |
| :--- | :--- | :--- |
| `gh pr/issue/release/repo view`, `glab mr/issue/release/repo view` | **Markdown** | Keeps fenced code blocks; removes HTML comments, `<svg>`, `<picture>`, base64 images, and badge tables; unfolds `<details>`. |
| `gh run view --log`, `glab ci trace`, `kubectl logs`/`describe`, `docker logs`/`info` | **Logs / Describe** | Strips ANSI, offset-safe RFC3339 timestamps, and `##[group]`; groups `<job>\t<step>\t`; folds duplicates into `(xN)`. |
| `gh api`/`--json`, `glab api`, `kubectl -o json`, `docker inspect`/`--format json`, HTTP JSON | **JSON** | Removes `null`/empty fields and metadata (`*_url`, `permissions`, zero `reactions`, `managedFields`, `GraphDriver`). Valid JSON guaranteed on `stdout`. |
| `curl`, `wget -O-` (HTML) | **HTML** | Isolates `<main>`/`<article>`; drops `<script>`, `<style>`, `<nav>`, `<footer>`, `<aside>`, `<svg>`; converts tables, lists, links, and code blocks to Markdown. |
| `gh pr diff`, `glab mr diff`, `git diff`/`show`/`log -p` | **Diff** | Summarizes lockfile and generated/minified hunks; keeps source diffs intact. |
| `git status`, `git log` | **Git** | Strips `(use "git ...")` hints; condenses `git log` to `<sha10> \| <YYYY-MM-DD> \| <author> \| <subject>`. |
| `pytest` | **Pytest** | Drops banners and passing rows; keeps warning summaries on pass and all failures, diffs, and captured `stdout`/`stderr`. |
| `cargo` (`test`, `build`, `check`, `clippy`, `doc`, `bench`, `fmt --check`) | **Cargo** | Dual-stream. Drops crate progress, keeps per-suite pass counts, summarizes `fmt --check` per file, folds warnings into `(xN)`, keeps all errors. |
| `vitest`, `jest`, `bun test`, `node --test` | **JS/TS Tests** | Dual-stream. Strips ANSI, banners, passes, and internal runner frames; keeps all failures, diffs, user frames, and `console.log`. |
| `tsc`, `eslint`, `biome` (`check`/`lint`/`format`/`ci`), `prettier --check` | **JS/TS Diagnostics** | Dual-stream. Groups repeated errors/rules per file with line lists, keeps nested `tsc` causes, fix hints, and counts. |
| `gh`/`glab` lists, `gh pr checks`, `gh run view`, `gh search`, `kubectl get`/`events`/`top`, `docker ps`/`images` | **List** | Compact ` \| ` tables, shortened dates, passing checks/jobs collapsed while preserving failures and URLs. |
| `<cmd> \| tkr pipe` | **Auto-sniff** | Detects JSON, HTML, diffs, logs, or Markdown from `stdin` (or `--json`, `--html`, `--md`, `--log`, `--diff`, `--list`). |

---

## Configuration

| Variable | Default | Purpose |
| :--- | :--- | :--- |
| `TOKRIM_BYPASS` | unset | Set to `1` to skip compaction and pass raw output through. |
| `TOKRIM_MAX_BYTES` | `20480` | Soft output cap before Tier-2 spilling and capping triggers. |
| `TOKRIM_SPILL_DIR` | `$XDG_RUNTIME_DIR/tokrim` | Directory for `.raw` recovery files (fallback: `/tmp/tokrim-<uid>`). |
| `TOKRIM_STRIP_BOT_FOOTERS` | unset | Set to `1` to strip repetitive bot promo lines (CodeRabbit, Dosu, SonarQube). |
| `TOKRIM_NO_UPDATE_CHECK` | unset | Set to `1` (or `NO_UPDATE_NOTIFIER=1` / `CI=true`) to disable `stderr` update notices. |

---

## Contributing & License

See [CONTRIBUTING.md](./CONTRIBUTING.md), [ARCHITECTURE.md](./ARCHITECTURE.md), and [.agents/skills/add-tool/SKILL.md](./.agents/skills/add-tool/SKILL.md).

Licensed under [MIT](./LICENSE).
