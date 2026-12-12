# AGENTS.md — `tokrim` (`tkr`) Engineering Guidelines

This document is the source of truth for contributors, code reviewers, and AI coding agents working on `tokrim` (`tkr`).

---

## Referenced Documents

- [README.md](README.md) — user-facing overview, install instructions, `tkr init`, and configuration
- [REPORT.md](REPORT.md) — live 15-target benchmark methodology and observed token cuts
- [architecture.md](architecture.md) — design overview and pipeline boundaries
- [ci.yml](.github/workflows/ci.yml) — multi-OS format, clippy, and test checks
- [release.yml](.github/workflows/release.yml) — multi-target release binary builds (`v*` tags)

---

## 1. Repository Topology

```text
Cargo.toml                  # Package `tokrim`, binary `tkr`, unix-gated `libc`
src/
  lib.rs                    # Library crate root exposing all modules for integration tests
  main.rs                   # CLI entrypoint, built-in commands, `run_proxy`, `run_pipe`, `apply_pipeline`
  runner.rs                 # `$PATH` upstream lookup, `fstat` redirect check, 32 MB streaming capture
  router.rs                 # Allowlist routing (`gh`, `curl`, `wget`), `tkr pipe` sniffer, and payload sniffing
  spill.rs                  # 0700/0600 raw log persistence, 24h TTL cleanup, error-focused Tier-2 cap
  stats.rs                  # Append-only savings log (`stats.tsv`) and `tkr stats` summary
  init.rs                   # `tkr init` (global & `--project` AGENTS.md) and `tkr doctor`
  hook.rs                   # `tkr hook` (`PreToolUse` rewriting for Antigravity & Claude Code)
  completions.rs            # Static shell completion scripts (bash, zsh, fish, powershell)
  transformer.rs            # `Transformer` trait, `TransformContext`, `TransformResult`
  transformer/
    markdown.rs             # GitHub PR/issue Markdown cleaner (code-fence-aware)
    logs.rs                 # CI log cleaner (`job\tstep\t` grouping, ANSI/timestamp/group stripping)
    json.rs                 # Structural JSON cleaner (`gh api`, `--json`, search APIs)
    html.rs                 # Readability-lite HTML-to-Markdown cleaner (`<main>`/`<article>`)
    diff.rs                 # `gh pr diff` lockfile hunk omission
    list.rs                 # Tabular `gh pr/issue/run list` row compactor
tests/
  tokrim_tests.rs           # Offline unit/fixture tests + `#[ignore]` live `gh`/`curl` tests
  fixtures/                 # Captured real-world `gh` and `curl` payloads
install.sh / install.ps1    # SHA-256 verified installers for Linux/macOS and Windows
```

---

## 2. Core Contracts (Non-Negotiable Invariants)

1. **Allowlist Over Denylist (`src/router.rs`)**
   - Only compact explicitly allowlisted `gh` subcommands (`api`, `pr view/comment/diff/list`, `issue view/comment/list`, `run view/list`) and `curl`/`wget` (`-O-`/`-qO-`) HTML/JSON outputs.
   - Always pass through untouched on `TOKRIM_BYPASS=1`, regular-file `stdout` redirects (`> file` via `S_ISREG`), `--jq`/`--template`/`-o`/`-O`/`-I`, non-UTF8 binary payloads, and streams exceeding `MAX_CAPTURE_BYTES` (`32 MB` in `src/runner.rs`).

2. **Valid JSON on `stdout` (`src/main.rs`, `src/spill.rs`)**
   - `Pipeline::Json` **must** keep `cfg.pointer_on_stdout = false` and emit any `[tkr: compacted ...]` pointer to `stderr`. Never append non-JSON text to `stdout` on JSON pipelines.

3. **Code Block Protection (`src/transformer/markdown.rs`, `src/transformer/html.rs`)**
   - Never alter content inside fenced code blocks (` ``` ` / `~~~`) or `<pre><code>` elements.

4. **UTF-8 Safety in Byte Scanners (`src/transformer/html.rs`, `src/spill.rs`)**
   - Never increment a byte index by `+ 1` across arbitrary text and slice `&str`—multi-byte UTF-8 characters (e.g. `\u{a0}`) will panic. Always jump to ASCII delimiters via `memchr` or use `is_char_boundary`.

5. **Cross-Platform Compilation (`Cargo.toml`, `src/runner.rs`, `src/spill.rs`, `src/main.rs`)**
   - `libc` and `std::os::unix::*` APIs must stay gated behind `#[cfg(unix)]` with clean `#[cfg(not(unix))]` fallbacks. CI builds and tests on `ubuntu-latest`, `macos-latest`, and `windows-latest`.

6. **Minimal Binary Footprint**
   - Keep `tkr` small (`~545 KB`), fast, and dependency-light. Do not add heavy frameworks (`clap`, `html5ever`, async runtimes, or background daemons) or any LLM network calls.

---

## 3. Formatting, Linting & CI Rules

- **Formatting:** CI runs `cargo fmt --all -- --check` with default `rustfmt` (`Tall` parameter layout). Keep short function signatures on a single line; if your local `rustfmt` config differs, verify with:
  ```bash
  cargo fmt --all -- --config fn_params_layout=Tall --check
  ```
- **Linting:** Zero warnings allowed:
  ```bash
  cargo clippy --all-targets --locked -- -D warnings
  ```
- **Lockfile:** CI runs with `--locked`. Whenever `Cargo.toml` changes, update and commit `Cargo.lock` in the same commit.

---

## 4. Testing Rules (No Mocks)

- **Offline tests (`cargo test --locked`):** Must run with no network access and no GitHub token, using real captured payloads in `tests/fixtures/`.
- **Live integration tests (`cargo test -- --ignored`):** Marked `#[ignore = "requires live gh auth and network"]` and run the compiled `tkr` binary against real `gh` and `curl` endpoints.
- **No fake binary mocks:** Do not create fake `gh` or `curl` shell scripts in tests; test offline logic directly against fixtures and test real CLI behavior in `--ignored` tests.
- **Regression tests:** Every bug fix (UTF-8 boundary panics, new bot Markdown patterns, router edge cases) must include a regression test in `tests/tokrim_tests.rs`.

---

## 5. Documentation & Release Hygiene

- **Code comments:** Add concise Rustdoc (`///`) on public functions and types. Reserve inline comments for non-obvious *why* (e.g., `// Why:` explaining `memchr` UTF-8 safety, `std::mem::take` over key cloning, or `alwaysApply: true` for Cursor).
- **Installers (`install.sh`, `install.ps1`):** Must remain binary-only by default (never silently edit user agent configs unless `tkr init` or `TOKRIM_INIT=1` is explicitly requested), and must verify `SHA256SUMS.txt` before extracting. Run `bash -n install.sh` after any shell script edit.
- **Releases:** Bump `version` in `Cargo.toml` (and `Cargo.lock`), push `main`, and push a `v*` tag to trigger `.github/workflows/release.yml`.
