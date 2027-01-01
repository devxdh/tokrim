<h1 align="center">tokrim (<code>tkr</code>)</h1>

<p align="center">
  <strong>Local DevTools for AI coding.</strong>
  <br>
  One tiny, offline Rust binary to <strong>review AI diffs</strong>, <strong>switch agents without losing context</strong>, <strong>pack code safely</strong>, <strong>see where tokens go</strong>, and <strong>cut noisy terminal output</strong>.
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
  <a href="#is-tkr-for-you">Is it for you?</a> &bull;
  <a href="#standalone-tools">Tools</a> &bull;
  <a href="#automatic-agent-hooks">Hooks</a> &bull;
  <a href="#benchmarks">Benchmarks</a> &bull;
  <a href="#questions">FAQ</a>
</p>

<p align="center">
  <img src="./assets/demo/tkr-demo.gif" alt="tkr demo in Ghostty Vesper Obsidian: real tkr cargo test cuts 23.2KB to 529B (97% saved), tkr stats shows 39.8M tokens saved across 7,835 runs, tkr review catches a secret, new dependency, and skipped test, tkr handoff switches agents cleanly, and tkr pack bundles target code with outlined neighbors." width="840">
</p>

<p align="center">
  Runs 100% locally. No account, no cloud proxy, no extra AI calls, and no telemetry. MIT licensed.
</p>

---

## Is `tkr` for you?

You don't need to install hooks or change how you work to get value from `tkr`. Pick the problem you actually have:

| If you... | Run | What happens |
| :--- | :--- | :--- |
| **Trust AI diffs too much** (or skim 500-line PRs) | `tkr review --branch` | In ~11 ms, flags leaked secrets, new deps, skipped/deleted tests, risky code, swallowed errors, and public API changes. |
| **Hit a 5-hour rate limit mid-task** | `tkr handoff --copy` | Copies a short, secret-redacted, git-anchored brief so you can continue in Claude Code, Codex, OpenCode, Antigravity, or web chat in 3 seconds. |
| **Paste code into Claude / ChatGPT / Gemini web** | `tkr pack src --budget 8k --copy` | Bundles target files in full + neighbor outlines (never chops functions in half), skips `.env`/keys, and scrubs secrets. |
| **Want to stop leaking secrets from pipes** | `git diff \| tkr redact --stats` | Strips API keys, GitHub/Slack/AWS tokens, PEM keys, and Bearer headers (add `--check` to fail CI). |
| **Wonder where your tokens & retries actually go** | `tkr xray --days 7` | Scans local logs read-only across 10 agents to show large reads, truncations, edit-mismatch loops, and redacted secrets. |
| **Burn tokens on noisy test, git, CI, or `gh` output** | `tkr init --hook` | Automatically trims clutter before your AI agent reads it (keeping errors, line numbers, code, and valid JSON). |

Run `tkr` with no arguments anytime for the full cheat sheet split into **For You (Humans)**, **For Both**, and **For AI Agents**.

---

## Install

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

`install.sh`, `install.ps1`, `tkr init`, and `tkr update` automatically install **dynamic Tab completions** (Bash, Zsh, Fish, PowerShell) — including live session IDs, pricing presets, and native `git`/`gh`/`ls`/`cargo` delegation (`tkr git checkout <TAB>` works just like `git checkout <TAB>`).

---

## Standalone tools

No hooks or agent config changes required. Every command below works straight in your terminal:

### 1. Review AI diffs before committing (`tkr review`)

```bash
tkr review                    # auto: stdin -> staged -> working tree
tkr review --last 3           # review the last 3 commits combined
tkr review --branch --strict  # check everything ahead of main (exit 1 on High/Critical)
```

<p align="center">
  <img src="./assets/images/review-preview.png" alt="tkr review --branch catching a hardcoded GitHub token (redacted), a new dependency mystery-crate, and a skipped #[ignore] test with a Blast Radius summary." width="840">
</p>

### 2. Switch coding agents without losing context (`tkr session` & `tkr handoff`)

Works read-only across **Antigravity (`agy`), Claude Code, Codex CLI, OpenCode, Copilot CLI, Gemini CLI, Pi, Cursor, OpenClaw, and Cline**:

```bash
tkr session list --no-tmp                # browse recent sessions (agent, updated, id, dir, title)
tkr session resume <id>                  # print (or --exec) the native resume command
tkr handoff --to codex --copy            # copy a redacted, git-anchored brief to your clipboard
tkr handoff <id> --to claude --launch    # save brief and launch Claude in that session's directory
```

### 3. See where tokens and retry turns go (`tkr xray`)

```bash
tkr xray --days 7                        # terminal report (zero cloud, zero hooks needed)
tkr xray --days 7 --svg --out xray.svg   # export a shareable dark-mode SVG card
```

<p align="center">
  <img src="./assets/images/xray-card.png" alt="tkr xray card showing 691 local sessions across agy and opencode, 538 large reads, 1791 host truncations, 37 edit mismatch loops, 52% shell slice cut, 38 secret lines redacted, and 11 true .raw recalls." width="760">
</p>

### 4. Pack code & scrub secrets (`tkr pack` & `tkr redact`)

```bash
tkr pack src/auth.rs src --budget 8k --copy   # target files full, neighbors outlined, secrets redacted
git diff | tkr redact --stats                 # scrub secrets from any pipe or file
git diff | tkr redact --check                 # exit 1 if any secret is detected (great for CI)
```

---

## Automatic agent hooks

To also let `tkr` quietly shrink noisy CLI output (tests, git, `gh`, `glab`, `kubectl`, `docker`, `curl`, `cargo`, `pytest`, `tsc`, `eslint`, etc.) inside your coding agent:

```bash
tkr init --hook   # auto-detects installed agents, adds rules, hooks, and Tab completions
```

Supports **Antigravity (`agy`)**, **Claude Code**, **Cursor**, **Codex CLI**, **Gemini CLI**, **GitHub Copilot CLI**, **OpenClaw**, **Cline CLI**, **OpenCode**, **Pi**, and **Windsurf** (rules only). Works with hook-less GUI apps (**Claude Desktop**, **Zed**, **Cline**, **Windsurf**) via `tkr mcp init`.

<details>
<summary>Agent setup table & extra options</summary>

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

```bash
tkr init --project           # write ./AGENTS.md for Aider, Cline, Groq CLI, etc.
tkr init --all               # configure every supported agent
tkr init --dry-run           # preview changes without writing files
tkr init --exclude-rtk       # tell rtk to skip tools that tkr already handles
tkr init --remove            # cleanly remove tkr rules, hooks, and completions
tkr audit                    # test tkr safely on your repo before enabling hooks
tkr doctor --fix             # repair stale rules, rtk exclusions, and completions
tkr discover --replay        # replay past logs to check if tkr helps your workflow
tkr mcp init                 # configure built-in read-only MCP server for GUI clients
tkr update                   # upgrade tkr and refresh rules & completions
```

</details>

### What changes when hooks run

<p align="center">
  <img src="./assets/demo/before-after.png" alt="Side by side comparison of cargo test --locked raw output (8.5 KB, 162 lines) versus tkr output (227 B, 97.3% smaller) with raw backup path preserved." width="840">
</p>

1. **Errors and code stay intact.** Failing tests, stack traces, captured `print()` lines, and code blocks stay verbatim.
2. **Valid JSON stays valid JSON.** API outputs stay parseable JSON; the backup pointer goes to `stderr`.
3. **Nothing is lost.** Shortened outputs save a private `0600` `.raw` file locally (auto-deleted after 24h) so your agent can inspect any missing line instead of re-running commands.

<p align="center">
  <img src="./assets/images/stats-card.png" alt="tkr stats card showing 39.8M tokens saved (~$79.54 est. at sonnet $2.00/1M), 87.3% average output reduction (173.7 MB to 22.0 MB across 7,806 commands), and 1,216 .raw safety backups." width="760">
</p>

Export your own card anytime with `tkr stats --card --rate sonnet` (or `--svg`).

---

## Benchmarks

Full results and methodology: [`REPORT.md`](./REPORT.md) · Writeup: [devxdh.github.io/cli-token-savers](https://devxdh.github.io/cli-token-savers/).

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

**Honest caveats:** Byte cuts (`95.4%`) are not API bills — prompt caching already discounts repeated input, and file-reading sessions see roughly flat cost. Shell-heavy live Antigravity runs (`k = 3`, `n = 3`/bucket, directional since `p > 0.05`) cut est. USD **11.1–20.3%** with zero extra turns. Check your own transcripts with `tkr discover --replay` first.

<!-- BEGIN:TKR_README_AGENT_EVAL -->
| Mode (14 coding tasks, Gemini API) | Total Tokens | Output Cut | Cut-offs | Repeated Calls | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `raw` (no tool) | 227,167 | 0.0% | 13 | 1 | 32/35 |
| `rtk` | 342,276 (50.7% more) | 13.2% | 12 | 3 | 32/35 |
| **`tkr`** | **112,349 (50.5% saved)** | **91.5%** | **0** | **1** | **32/35** |

- **67.2% fewer total tokens than `rtk`** on the same 14 tasks, with **91.5%** smaller output and 0 cut-off outputs ([run logs](./reports/agent_eval.md)).
<!-- END:TKR_README_AGENT_EVAL -->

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

## Supported tools (compaction hooks)

<details>
<summary>49 wrapped tools across GitHub, GitLab, Git, Rust, JS/TS, Python, Go, Infra, JVM, C++, and pipes</summary>

| Area | Commands |
| :--- | :--- |
| **GitHub & GitLab** | `gh`, `glab` |
| **Web & APIs** | `curl`, `wget -O-` |
| **Git & Search** | `git`, `rg`, `grep`, `find`, `ls`, `tree` |
| **Rust** | `cargo` (`test`, `build`, `check`, `clippy`, `doc`, `bench`, `fmt --check`) |
| **JS & TypeScript** | `vitest`, `jest`, `playwright test`, `bun`, `bunx`, `node --test`, `tsc`, `eslint`, `oxlint`, `biome`, `prettier --check`, `oxfmt --check`, `npm`, `npx`, `pnpm`, `yarn`, `vite build`, `esbuild`, `next` |
| **Python** | `pytest`, `ruff`, `mypy`, `pip`/`pip3`, `uv` |
| **Go** | `go` (`test`, `build`, `vet`, `doc`), `golangci-lint` |
| **Infra & Cloud** | `terraform`/`tofu`, `aws`, `gcloud`, `az`, `docker`, `kubectl` (read-only) |
| **JVM & C/C++** | `mvn`/`mvnw`, `gradle`/`gradlew`, `ctest`, `make`, `ninja` |
| **Any script** | `<cmd> \| tkr pipe` |

Never touches mutating/publish commands (`git commit`, `gh api -X POST`, `--fix`, `--write`), `--jq`/`--template`/`-o`, file redirects (`> out.txt`), or binary downloads.

</details>

---

## Questions

**Will `tkr` hide an error my agent needs?**  
No. Errors, stack traces, failing test logs, and captured `print()` lines stay intact, and full logs (up to 32 MB) are saved to a local `0600` `.raw` file for instant inspection.

**Does `tkr` catch hidden telemetry or spyware inside closed-source AI apps?**  
No — `tkr` scans local diffs, files, and session logs, not closed-source binaries or live TLS traffic. For OS-level isolation/egress blocking, use `bubblewrap`, `sandbox-exec`, `OpenSnitch`, or `Little Snitch`.

**Does it slow anything down or send data anywhere?**  
No. Single compiled Rust binary (~2.2 ms cold start for hooks, ~11 ms for `tkr review`), zero network calls, zero telemetry.

**Can I run it alongside `rtk` or temporarily bypass it?**  
Yes. Run `tkr init --exclude-rtk` to share safely with `rtk`, or prefix any command with `TOKRIM_BYPASS=1`.

<details>
<summary>Optional environment variables & remote/SSH setup</summary>

| Variable | Default | Purpose |
| :--- | :--- | :--- |
| `TOKRIM_BYPASS` | off | Set to `1` to pass raw output through untouched. |
| `TOKRIM_MIN_BYTES` | `1536` (hook) | Minimum bytes before trimming triggers. |
| `TOKRIM_MAX_BYTES` | `20480` | Soft cap before shortening and backing up to `.raw`. |
| `TOKRIM_SPILL_DIR` | system temp dir | Custom folder for `.raw` backups. |
| `TOKRIM_REDACT` | on | Set to `0` to turn off automatic secret redaction in proxy mode. |
| `TOKRIM_STRIP_BOT_FOOTERS` | off | Set to `1` to strip repeated promo bot footers. |
| `TOKRIM_NO_UPDATE_CHECK` | off | Set to `1` (or `CI=true`) to silence update notices. |

- **SSH / Devcontainers / Codespaces:** install `tkr` on the remote host and run `tkr init --yes --hook`.

</details>

---

## Contributing & License

Contributions welcome — see [CONTRIBUTING.md](./CONTRIBUTING.md), [ARCHITECTURE.md](./ARCHITECTURE.md), and [.agents/skills/add-tool/SKILL.md](./.agents/skills/add-tool/SKILL.md).

Licensed under [MIT](./LICENSE).
