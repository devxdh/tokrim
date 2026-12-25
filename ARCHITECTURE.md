# `tokrim` (`tkr`) Architecture

## 1. Scope & Design

`tokrim` (`tkr`) is a rule-based CLI output compactor written in Rust. It runs locally at the process boundary (no LLM calls, no daemon) for noisy AI coding agent workflows:

1. **GitHub CLI (`gh`)**: `api` (GET-only), `pr view/comment/diff/list/checks/status`, `issue view/comment/list`, `run view/list`, `workflow list/view`, `release view/list`, `repo view/list`, `search issues/prs/code/repos/commits`, `cache/label/gist list`, `status`, and `--json` outputs.
2. **GitLab CLI (`glab`)**: `api`, `mr view/diff/list/note`, `issue view/list/note`, `ci trace/list/status/get`, `release view/list`, `repo view/list`, `label list`, and `-F json` / `--output json` outputs.
3. **Kubernetes CLI (`kubectl`)**: read-only `get`, `describe`, `logs` (without `-f`), `events`, `top`, `api-resources`, `cluster-info`, `explain`, `rollout history/status`, and `-o json` outputs.
4. **Docker CLI (`docker`)**: read-only `ps`, `images`, `logs`, `inspect`, `top`, `diff`, `history`, `info`, `search`, `stats --no-stream`, `compose ps/ls/images/top/logs`, and `--format json` outputs.
5. **Git CLI (`git`)**: read-only `diff`, `show`, `log`, `status`, `branch` (listing only), and `stash list/show`.
6. **Python (`pytest`, `ruff`, `mypy`, `pip`/`pip3`, `uv`)**: `pytest` output plus dual-stream `ruff` (`check`, `format --check`), `mypy`, `pip`/`pip3` (`list`, `install`), and `uv` (`sync`, `pip list/install/check`).
7. **Cargo (`cargo`)**: dual-stream `test`/`t`, `build`/`b`, `check`/`c`, `clippy`, `doc`, `bench`, and `fmt --check`.
8. **Go (`go`, `golangci-lint`)**: dual-stream `test`, `build`, `vet`, `doc`, and `golangci-lint run`.
9. **Infra & Cloud (`terraform`, `tofu`, `aws`, `gcloud`, `az`)**: `terraform`/`tofu` (`plan`, `validate`, `show`, `output`) dual-stream diff/error cleaner plus read-only JSON compaction for `aws`/`gcloud`/`az`.
10. **JVM & C/C++ Build/Test (`mvn`/`mvnw`, `gradle`/`gradlew`, `ctest`, `make`, `ninja`)**: dual-stream cleaner collapsing downloads, unchanged tasks, passing tests, and build steps while keeping errors and grouped warnings.
9. **JS/TS Test Runners (`vitest`, `jest`, `bun test`, `node --test`)**: dual-stream test output (without `--watch`, `--ui`, `--json`, machine reporters).
10. **JS/TS Diagnostics (`tsc`, `eslint`, `biome`, `prettier --check`)**: dual-stream compiler, linter, and format-check output (read-only only).
11. **JS/TS Runners, Package Ops & Bundlers (`npm`, `npx`, `pnpm`, `yarn`, `bun`, `vite build`, `esbuild`, `next`)**: delegates test/lint output, strips funding/progress noise, and collapses bundler assets.
12. **HTTP fetches (`curl` & `wget`)**: HTML web pages, docs, and JSON APIs (`wget` when writing to stdout via `-O-` / `-qO-`).
13. **Script pipes (`tkr pipe`)**: Auto-detects (or takes explicit flags for) JSON, HTML, diffs, CI logs, lists, or Markdown from `stdin`.

`tkr` preserves exit codes, signals, `stdin`, `stderr`, code blocks, and valid JSON on `stdout`, while writing large raw outputs to private `.raw` files on disk for `grep`/`head` recovery.

---

## 2. Process Boundary & Dispatch

### 2.1 Invocation Modes

- **Explicit wrapper mode**: `tkr gh <args...>`, `tkr curl <args...>`, `tkr wget <args...>`.
- **PATH-shim / Symlink mode**: `tkr` symlinked as `gh`, `curl`, or `wget` earlier in `$PATH`. `runner::find_upstream_binary` scans `$PATH`, checks executable bits (`0o111` on Unix), canonicalizes candidates, and skips `current_exe()` so it never loops on itself.
- **Built-in commands**: `tkr pipe`, `tkr init`, `tkr doctor`, `tkr hook`, `tkr stats`, `tkr completions`.

### 2.2 Bypass & Passthrough Rules (`src/router.rs`, `src/runner.rs`)

`tkr` passes the upstream command through untouched (inheriting `stdin`/`stdout`/`stderr`) when:

- `TOKRIM_BYPASS=1` is set.
- `stdout` is redirected to a regular file (`libc::fstat` `S_ISREG` on Unix), so `tkr curl ... > page.html` writes raw bytes. Calls marked with `TOKRIM_HOOK=1` are the exception: the Claude Code hook sets it because Claude Code captures Bash output in a regular file, and the hook never rewrites commands with redirects.
- Upstream output exceeds `MAX_CAPTURE_BYTES` (`32 MB`), at which point `runner::execute_and_capture` flushes the buffered prefix and streams the rest directly.
- Non-UTF8 binary payloads are returned.
- **Tool-specific bypasses**:
  - `gh`: non-allowlisted subcommands (`auth`, `pr checkout`, `repo clone`, etc.) or formatting/browser flags (`--jq`, `-q`, `--template`, `-t`, `--web`, `-w`, `--help`, `-V`).
  - `curl`: file-output/head/upload flags (`-o`, `-O`, `-I`, `-T`, `-w`, `--help`, `-V`, including bundled short flags like `-sI`).
  - `wget`: any invocation not writing to stdout (`-O-`, `-qO-`, `-O -`, `--output-document=-`) or `--spider` / `--help` / `-V`.

### 2.3 Stream & Exit Code Semantics

- `stdin` and `stderr` are inherited directly.
- `stdout` is captured up to 32 MB, routed through the selected `Transformer`, optionally spilled/capped by `spill::maybe_spill`, and written to `stdout`.
- Upstream exit status is preserved (`status.code()`, or `128 + signal` on Unix).

---

## 3. Module Map (`src/`)

```text
src/
├── lib.rs                  # Library crate root exposing all modules
├── main.rs                 # CLI entrypoint, subcommand dispatch, run_pipe, run_proxy, apply_pipeline
├── runner.rs               # $PATH binary resolution, fstat check, 32 MB streaming capture
├── router.rs               # Core routing, bypass dispatch, and tkr pipe payload sniffer
├── router/tools.rs         # Tool-specific flag parsers and allowlists (gh/glab/kubectl/curl/wget)
├── audit.rs                # Read-only repo scorecard (`tkr audit`)
├── dedup.rs                # Session-scoped repeat-run deduplication and line-delta mode (env + `--session` CLI flag)
├── discover.rs             # Read-only session scanner & resend-weighted offline transcript replay (`tkr discover --replay`)
├── filters.rs              # Pure-Rust declarative TOML filter engine (`filters/builtins.toml` + trusted project filters)
├── outline.rs              # Zero-dependency symbol outline (`tkr outline`) and bounded repo map (`tkr map`)
├── posthook.rs             # Multi-harness MIT PostToolUse compactor (Claude, Copilot, Cursor MCP, OpenClaw, Pi; never touches Read/Edit/Write)
├── recall.rs               # Bounded `.raw` lookup (`tkr recall --tail/--around/--json-path`)
├── ui.rs                   # TTY color palette, spinner, and `did_you_mean` suggestions
├── spill.rs                # 0700/0600 content-addressed `.raw` persistence, 24h TTL pruning, clean-pass pointers, Tier-2 error capping
├── stats.rs                # Append-only savings/spill/recall log (stats.tsv), 24 KB delivered counterfactual, and `tkr stats` UI
├── init.rs                 # tkr init (global & --project rules, --code-mode) orchestration
├── init/doctor.rs          # tkr doctor diagnostics, --fix repairs, duplicate-PATH binary check, and >= 20% recall-rate warnings
├── init/hooks.rs           # PreToolUse + PostToolUse hook/plugin installers for 10 agents (incl. PowerShell, Copilot, Cursor MCP, OpenClaw, Pi)
├── hook.rs                 # tkr hook rewriting (`TOKRIM_HOOK=1` / `--hook`, `conversationId`/`session_id`, `2>&1` + safe multi-line lexer)
├── mcp.rs                  # Zero-dependency stdio JSON-RPC 2.0 MCP server (`tkr mcp`)
├── mcp/tools.rs            # Hardened MCP tools (`run_compact`, `recall_raw`, `code_outline`, `stats`)
├── mcp/init.rs             # Capability-based `tkr mcp init` installer (Tier 2 default)
├── completions.rs          # Static bash/zsh/fish/powershell completion scripts
├── transformer.rs          # Transformer trait, TransformContext, TransformResult, apply_pipeline_with_pointer, shared helpers
└── transformer/
    ├── describe.rs         # kubectl describe cleaner
    ├── markdown.rs         # GitHub/GitLab PR/MR/issue/release Markdown cleaner
    ├── logs.rs             # CI & pod log cleaner (vendor stack-frame folding, Drain-lite template dedup, secret redaction)
    ├── redact.rs           # Zero-dependency deterministic credential & PEM private-key redactor (opt-out: `TOKRIM_REDACT=0`)
    ├── json.rs             # Structural JSON cleaner + array cap with `_tkr_schema` key sketching
    ├── html.rs             # Single-pass HTML-to-Markdown cleaner
    ├── html/entities.rs    # Entity decoding, attribute parsing, and SPA metadata fallback
    ├── diff.rs             # Lockfile/generated-bundle hunk omission + large multi-file diff index preamble
    └── list.rs             # Tabular gh/glab/kubectl list and gh pr checks compactor
```

### 3.1 Routing (`src/router.rs`)

| Tool | Args / Heuristic | Payload Check | Pipeline |
| :--- | :--- | :--- | :--- |
| `gh` | `api`, or `--json` | — | `Json(JsonProfile::GitHub)` |
| `gh` | `pr diff` | — | `Diff` |
| `gh` | `pr/issue/run/release list`, `pr checks`, `search ...` | — | `List` |
| `gh` | `run view` with `--log` / `--log-failed` | — | `Logs` |
| `gh` | `pr/issue view\|comment`, `release/repo view` | — | `Markdown` |
| `glab` | `api`, or `-F json` / `--output json` | — | `Json(JsonProfile::GitLab)` |
| `glab` | `mr diff` | — | `Diff` |
| `glab` | `mr/issue/ci/release list` | — | `List` |
| `glab` | `ci trace` | — | `Logs` |
| `glab` | `mr/issue/release/repo view` | — | `Markdown` |
| `kubectl` | `get`, `events`, etc. with `-o json` | — | `Json(JsonProfile::Kubernetes)` |
| `kubectl` | `logs` (non-`-f`), `describe` | — | `Logs` |
| `kubectl` | `get`, `events`, `top`, `api-resources` | — | `List` |
| `curl` / `wget` | HTTP fetch (strips `HTTP/...` headers if `curl -i`) | Starts with `{` or `[` | `Json(JsonProfile::Generic)` |
| `curl` / `wget` | HTTP fetch | Contains `<!doctype`, `<html`, `<head`, `<body`, `<main`, `<article`, `<div` | `Html` |
| Any | Non-UTF8 or unrecognized | — | `Passthrough` |

---

## 4. Transformer Pipelines (`src/transformer/`)

1. **`markdown.rs`**: Line-based scanner that tracks fenced code blocks (` ``` ` / `~~~`), multi-line HTML comments (`<!-- ... -->`), and `<svg>` blocks. Outside code fences, removes inline comments, `<svg>`, `<picture>`, base64 data URIs, empty-alt icons, and badge tables, and unfolds `<details><summary>` into `###` headings.
2. **`logs.rs`**: Resolves `\r` progress-bar overwrites, strips ANSI CSI/OSC escape codes and RFC3339 timestamps, groups `<job>\t<step>\t` lines into `=== job / step ===` headers, drops `##[group]`/`##[endgroup]`, and collapses consecutive duplicate lines into `(xN)` counts.
3. **`json.rs`**: Parses JSON with `serde_json`, drops `null`/empty values, removes noisy GitHub `*_url` boilerplate (keeping `html_url`, `diff_url`, `patch_url`, `clone_url`, `ssh_url`, `git_url`), compacts `"body"` Markdown in GitHub objects, and runs `cap_json_value` to halve the largest multi-element arrays when serialized output exceeds `TOKRIM_MAX_BYTES` (`32,768` default)—keeping `stdout` 100% valid JSON.
4. **`html.rs`**: Isolates `<main>`/`<article>`/`<body>` when present, skips `<script>`, `<style>`, `<noscript>`, `<svg>`, `<nav>`, `<footer>`, `<aside>`, and `<iframe>` using `memchr` for UTF-8-safe tag scanning, converts headings, lists, links, `<table>`s, and `<pre><code class="language-...">` blocks into Markdown, decodes named and numeric HTML entities, and falls back to `<title>` + `<meta name="description">` on JS SPAs.
5. **`diff.rs`**: Buffers each `diff --git` hunk and replaces lockfiles (`Cargo.lock`, `package-lock.json`, `yarn.lock`, etc.) and generated files (`*.min.js`, `*.min.css`, `*.snap`, `*.pb.go`, `*.map`) with a one-line summary.
6. **`list.rs`**: Trims `\t`-separated cells, shortens `YYYY-MM-DDTHH:MM:SSZ` timestamps to `YYYY-MM-DD`, and joins columns with ` | `.

---

## 5. Spill-to-File Recovery (`src/spill.rs`)

- **Directory**: `$TOKRIM_SPILL_DIR`, `$XDG_RUNTIME_DIR/tokrim`, or `/tmp/tokrim-<uid>` (`0700` dir, `0600` `.raw` files, 24-hour TTL cleanup on write). Content-addressed filenames (`<tool>-<fnv1a64>.raw`) keep recovery pointers stable.
- **Tier-1 spill**: Triggers when `raw >= 4096 B` and `saved >= 1024 B`. Saves `raw` and emits `[tkr: compacted X -> Y (Z% saved) | raw: /path/to/file.raw]`. Clean passing test/build summaries with zero omitted error-like lines use a calm pointer (`[tkr: N passing lines hidden | raw: ...]`) to avoid unnecessary `.raw` re-reads.
- **Minimum-ROI gate**: Non-test outputs that fit inside `max_output_bytes` pass through untouched when `< 1 KB` and `< 35%` saved (or `< 64 B` saved on `< 4 KB`) so small commands are never perturbed.
- **Tier-2 cap**: Triggers when `compacted > TOKRIM_MAX_BYTES` (`20,480` default). For non-JSON outputs, slices head/tail while keeping a window around middle-of-log failure lines (`error[`, `error:`, `##[error]`, `panicked at`, `panic:`, `fatal:`, `FAILED`). Text spill pointers include dropped-line and unshown error-like line counts. For `Pipeline::Json`, `pointer_on_stdout = false` and `cap_utf8_on_overflow = false`, so `stdout` stays valid JSON and the minimal `.raw` pointer prints strictly to `stderr`.
- **Delivered counterfactual**: `tkr stats` caps each run at `24,000 B` for its `Delivered*` line and JSON fields (`delivered_raw_bytes`, `delivered_saved_bytes`), matching the harness truncation threshold instead of inflating multi-MB dumps.
