# `tokrim` (`tkr`)

**A zero-LLM, deterministic CLI output compactor for AI coding agents.**

Every time an AI agent runs `gh pr view`, `gh run view --log`, `gh api`, or `curl https://...`, tens of thousands of tokens are wasted on inline base64 SVGs, HTML badge tables, bot telemetry comments, repetitive CI timestamps, nested JSON `null`s, and website `<nav>`/`<script>`/`<footer>` chrome.

**`tkr`** wraps `gh` and `curl` at the process boundary—stripping structural noise in milliseconds while keeping code blocks, error traces, review findings, and exit codes intact.

---

## Real-World Token Savings

Measured against live GitHub repositories and HTTPS endpoints (full breakdown in [REPORT.md](./REPORT.md)):

| Command | Raw | `tkr` | Cut |
| :--- | ---: | ---: | ---: |
| `curl -sL https://en.wikipedia.org/wiki/Rust_(programming_language)` | ~271,202 tok | ~4,489 tok | **98%** |
| `curl -sL https://github.com/asyncapi/generator` | ~94,986 tok | ~5,415 tok | **94%** |
| `curl -sL https://crates.io/api/v1/crates/serde_json` | ~72,401 tok | ~8,207 tok | **88%** |
| `gh run view 48542850387 -R asyncapi/generator --log` | ~58,367 tok | ~8,233 tok | **85%** |
| `gh api repos/BurntSushi/ripgrep` | ~1,371 tok | ~415 tok | **69%** |
| `curl -sL https://docs.rs/memchr/latest/memchr/` | ~6,609 tok | ~2,306 tok | **65%** |
| `gh api repos/asyncapi/generator/pulls/2356` | ~6,685 tok | ~2,948 tok | **55%** |

*(Clean human prose like plain issue descriptions is intentionally left untouched—0% cut—so real details are never lost.)*

---

## Quickstart

### 1. Install
**Linux / macOS** (verifies SHA-256 checksum, installs `tkr` to `~/.local/bin`):
```bash
curl -fsSL https://raw.githubusercontent.com/devxdh/tokrim/main/install.sh | bash
```

**Windows (PowerShell)** (verifies SHA-256 checksum, installs `tkr.exe` to `%LOCALAPPDATA%\tokrim\bin`):
```powershell
irm https://raw.githubusercontent.com/devxdh/tokrim/main/install.ps1 | iex
```

**From source (Cargo)**:
```bash
git clone https://github.com/devxdh/tokrim.git
cd tokrim
cargo build --release
cp target/release/tkr ~/.local/bin/tkr   # ensure ~/.local/bin is in your $PATH
```

### 2. Use It
Prefix `gh` or `curl` commands with `tkr`:
```bash
tkr gh pr view 2356 -R asyncapi/generator -c
tkr gh run view 48542850387 -R asyncapi/generator --log
tkr gh api repos/BurntSushi/ripgrep
tkr curl -sL https://docs.rs/memchr/latest/memchr/
```

### 3. Add to Your AI Agent's Rules
Drop this into your `AGENTS.md`, `CLAUDE.md`, or system prompt:
```markdown
- Prefix `gh` (`pr view`, `issue view`, `run view --log*`, `api`) and `curl` commands with `tkr` to compact output and save context tokens.
- If `tkr` prints a `[tkr: compacted ... | raw: /path/to/file.raw]` pointer and you need the full uncompacted output, inspect that `.raw` file locally with `grep` or `head`.
```

---

## How It Works

`tkr` is **100% deterministic** (no LLM calls, no network overhead):

1. **Allowlist Routing**: Only compacts known-noisy commands (`gh pr/issue/run/api`, `curl` HTML/JSON). Everything else (`gh auth`, `gh pr checkout`, `--jq`, `curl -o`, `> file` redirects, binary files) passes through untouched.
2. **Content-Aware Pipelines**:
   - **Markdown (`gh pr/issue`)**: Protects fenced code blocks (` ``` ` / `~~~`), strips `<!-- ... -->` telemetry, `<svg>`, `<picture>`, base64 images, and badge tables, and unfolds `<details><summary>` so hidden review findings stay visible.
   - **CI Logs (`gh run view --log*`)**: Strips ANSI codes, ISO-8601 timestamps, `##[group]` markers, and deduplicates repeated lines while grouping `<job>\t<step>\t` transitions once.
   - **JSON (`gh api`, `--json`, search APIs)**: Prunes `null`, `""`, `[]`, `{}`, and GitHub hypermedia `*_url` bloat (keeping `html_url`, `diff_url`, `patch_url`, `clone_url`, `ssh_url`, `git_url`), and compacts embedded `"body"` Markdown.
   - **HTML (`curl`)**: Targets `<main>`/`<article>`, drops `<script>`, `<style>`, `<nav>`, `<footer>`, `<svg>`, and converts headings, lists, links, and `<pre><code>` into clean Markdown.
3. **Spill-to-File Recovery**: When heavy compaction occurs (or output exceeds `TOKRIM_MAX_BYTES`, default `32 KB`), `tkr` saves the untouched raw output to `$XDG_RUNTIME_DIR/tokrim/*.raw` (`0600` permissions) and prints a one-line recovery pointer. For oversized logs, `tkr` prioritizes error/failure context lines instead of naively slicing head+tail.
4. **Transparent Streams**: `stdin` and `stderr` are inherited verbatim (so `tkr gh api ...` always emits valid JSON on `stdout`, with any spill pointer on `stderr`), and exit codes/signals are propagated unchanged.

---

## Configuration (Environment Variables)

| Variable | Default | Description |
| :--- | :--- | :--- |
| `TOKRIM_BYPASS` | unset | Set to `1` to disable compaction and pass through raw output. |
| `TOKRIM_MAX_BYTES` | `32768` | Soft cap (in bytes) before Tier-2 error-focused capping + spill triggers. |
| `TOKRIM_SPILL_DIR` | `$XDG_RUNTIME_DIR/tokrim` | Custom directory for `.raw` recovery files (falls back to `/tmp/tokrim-<uid>`). |
| `TOKRIM_STRIP_BOT_FOOTERS` | unset | Set to `1` to also strip repetitive bot promo sign-offs (CodeRabbit, Dosu, SonarQube). |

---

## Honest Limitations

- **JavaScript SPAs**: `curl` only fetches initial server HTML. If a site renders exclusively via client-side JS (`<div id="root"></div>`), `tkr` cannot execute JS.
- **Anti-Bot CAPTCHAs**: If a site returns a bot challenge (e.g. DuckDuckGo HTML), `tkr` surfaces the challenge text cleanly instead of HTML bloat; use a JSON search API instead.
- **Prose-Heavy Issues**: Natural-language bug reports aren't summarized (0% cut) so important details aren't lost.

---

## Development & Testing

```bash
# Offline unit & fixture tests (no network or GitHub token required)
cargo test

# Live integration tests against real `gh` CLI and HTTPS endpoints
cargo test -- --ignored
```
