# AGENTS.md: `tokrim` (`tkr`) Engineering Guidelines

This document is the source of truth for contributors, code reviewers, and AI coding agents working on `tokrim` (`tkr`).

---

## Referenced Documents

- [README.md](README.md): user-facing overview, install instructions, `tkr init`, and configuration
- [REPORT.md](REPORT.md): live 15-target benchmark methodology and observed token cuts
- [ARCHITECTURE.md](ARCHITECTURE.md): design overview and pipeline boundaries
- [ci.yml](.github/workflows/ci.yml): multi-OS format, clippy, and test checks
- [release.yml](.github/workflows/release.yml): multi-target release binary builds, GitHub Release, Homebrew tap, and `cargo publish --locked`
- [release-please.yml](.github/workflows/release-please.yml): automated Release PRs, version bumps, `CHANGELOG.md`, and `v*` tag creation
- [lint-pr-title.yml](.github/workflows/lint-pr-title.yml): enforces Conventional Commit PR titles with lowercase subjects
- [.agents/skills/add-tool/SKILL.md](.agents/skills/add-tool/SKILL.md): contributor and AI agent workflow for adding a new CLI tool or subcommand
- [.agents/skills/agent-benchmark/SKILL.md](.agents/skills/agent-benchmark/SKILL.md): end-to-end 3-pass `raw` vs `rtk` vs `tkr` comparison workflow and report template (`reports/agents/`)

---

## 1. Repository Topology

```text
Cargo.toml                  # Package `tokrim`, binary `tkr`, unix-gated `libc`
src/
  lib.rs                    # Library crate root exposing all modules for integration tests
  main.rs                   # CLI entrypoint, built-in commands, `run_proxy`, `run_pipe`, `apply_pipeline`
  runner.rs                 # `$PATH` upstream lookup (`X_OK`), `fstat`/Win32 redirect check, `Stdio::null()` capture, 32 MB & idle-flush streaming
  router.rs                 # Canonical `PRIMARY_BINARIES`/`ALL_COMMAND_NAMES` registry & core routing (`parse_invocation`, `should_bypass`, `select_pipeline`, `sniff_pipe_pipeline`)
  router/tools.rs           # Tool-specific flag parsers and allowlists (49 primary tools / 52 commands)
  router/tools/fs.rs        # Allowlist/bypass parsers for `rg`, `grep`, `find`, `ls`, `tree`
  router/tools/infra.rs     # Allowlist/bypass parsers for `golangci-lint`, `terraform`/`tofu`, `aws`/`gcloud`/`az`, `mvn`/`gradle`, `ctest`/`make`/`ninja`
  router/tools/js.rs        # Allowlist/bypass parsers for JS/TS tests, diagnostics, pkg managers, and bundlers
  spill.rs                  # 0700/0600 raw log persistence, throttled 24h TTL cleanup, error-focused Tier-2 cap
  stats.rs                  # Private `0600` `stats.tsv` log & `tkr stats` CLI + `stats/render.rs` (card/SVG/PNG/JSON)
  audit.rs                  # `tkr audit` CLI + `audit/{plan,exec,render}.rs`
  outline.rs                # `tkr outline` / `tkr map` + `outline/extract.rs` (language symbol extractors)
  update.rs                 # Non-blocking cached background release check (`tkr __check-update`)
  init.rs                   # `tkr init` (global & `--project` rules, `--code-mode`, `--remove`, `--upgrade-existing`) orchestration
  init/rules.rs             # Rule templates, code-fence-aware HTML-tagged block helpers, atomic writes, and Antigravity plugin rule writer
  init/doctor.rs            # `tkr doctor` diagnostics (upstream binaries, hooks, `rtk` coexistence, non-interactive shell check)
  init/hooks.rs             # `PreToolUse` hook/plugin installers + `hooks/{primary,plugins}.rs`
  init/rtk.rs               # `rtk/config.toml` `[hooks] exclude_commands` coexistence merger (uses `ALL_COMMAND_NAMES`)
  hook.rs                   # `tkr hook` & `tkr rewrite` (single & chained `&&`/`;` commands, safe leading env vars)
  mcp.rs                    # Zero-dependency stdio JSON-RPC 2.0 MCP server (`tkr mcp`)
  mcp/tools.rs              # Hardened MCP tools (`run_compact`, `recall_raw`, `stats`)
  mcp/init.rs               # Capability-based `tkr mcp init` installer (Tier 2 default)
  sessions.rs               # `tkr session`/`tkr handoff` core + `sessions/cli.rs` (CLI handlers)
  sessions/providers.rs     # Public discovery/loader dispatch & shared transcript helpers (10 harnesses)
  sessions/providers/       # Split loaders: `primary.rs` (`agy`/`claude`/`codex`/`opencode`), `secondary.rs` (6 others)
  sessions/sqlite.rs        # Zero-dep WAL-safe read-only SQLite JSON query helper (`sqlite3` / `python3`)
  sessions/events.rs        # Normalized `SessionTimeline` loader + `events/{primary,secondary}.rs` (10 harnesses)
  learn.rs                  # `tkr learn` CLI + `learn/{mine,insights,commands,store,render}.rs`
  autopsy.rs                # `tkr autopsy` CLI + `autopsy/render.rs` (terminal, SVG, standalone HTML)
  xray.rs                   # Read-only `tkr xray` waste/truncation/retry/secret report and SVG card
  review.rs                 # Pre-commit `tkr review` diff risk, supply-chain, test & API analyzer
  review/rules.rs           # Deterministic diff parsing, manifest, secret, test & risk rules
  review/render.rs          # Terminal and JSON report renderers for `tkr review`
  pack.rs                   # Symbol-aware budgeted `tkr pack` and standalone `tkr redact`
  undo.rs                   # `tkr undo` facade + `undo/{snapshot,guard,cli}.rs` (shadow Git tree, command guard, retry breaker)
  completions.rs            # Shell completion scripts (bash, zsh, fish, powershell) generated from `PRIMARY_BINARIES`
  transformer.rs            # `Transformer` trait, `TransformContext`, `TransformResult`, shared helpers
  transformer/
    describe.rs             # `kubectl describe` cleaner (KV padding, `<none>`/`last-applied` omission, Events tables)
    markdown.rs             # GitHub/GitLab PR, MR, issue, and release Markdown cleaner (code-fence-aware)
    logs.rs                 # CI & pod log cleaner (`job\tstep\t` grouping, ANSI/timestamp/group stripping)
    json.rs                 # Structural JSON cleaner + `json/{cap,noise}.rs`
    html.rs                 # Readability-lite HTML-to-Markdown cleaner (`<main>`/`<article>`, tables, code langs)
    html/entities.rs        # Named/numeric entity decoding, attribute parsing, SPA metadata fallback
    diff.rs                 # `gh pr diff` / `glab mr diff` / `git diff` lockfile & generated-bundle hunk omission
    git.rs                  # `git status` hint stripping and `git log` one-line stanza compaction
    pytest.rs               # `pytest` cleaner (collapses passes/warnings, preserves 100% of failures/errors)
    pytool.rs               # `ruff`, `mypy`, `pip`/`pip3`, and `uv` dual-stream cleaner (groups codes, strips download noise)
    cargo.rs                # `cargo` dual-stream cleaner (aggregates passes, dedups warnings, preserves all errors/failures)
    go.rs                   # `go` dual-stream cleaner (`test`/`build`/`vet`/`doc`, drops passing `t.Log`, keeps failures)
    infra.rs                # `golangci-lint` and `terraform`/`tofu` dual-stream cleaner (drops refresh/unchanged attrs)
    build.rs                # `mvn`/`gradle`, `ctest`, `make`, and `ninja` dual-stream cleaner (drops downloads/steps, groups warnings)
    jstest.rs               # `vitest`/`jest`/`bun test`/`node --test` dual-stream cleaner (strips passes & internal frames)
    jsdiag.rs               # `tsc`/`eslint`/`oxlint`/`biome`/`prettier`/`oxfmt --check` dual-stream cleaner (keeps locations, codes, hints)
    jspkg.rs                # `npm`/`npx`/`pnpm`/`yarn`/`bun` runner, pkg ops, and `vite`/`esbuild`/`next` build cleaner
    list.rs                 # Tabular `gh`/`glab`/`kubectl`/`aws s3 ls` list and `gh pr checks` compactor
    search.rs               # `rg`/`grep` file-grouped search compactor (caps minified lines)
    fs.rs                   # `find`, `ls -l` (POSIX/ISO dates, octal+special bits), and `tree` compactor
tests/
  offline/                          # Single compiled offline integration test binary (`cargo test --test offline`)
    main.rs / common.rs             # Unified test entry point and shared `s`/`temp_dir`/`fixture` helpers
    cli/                            # Router allowlists, language routing, CLI flags, UI/completions
    hooks/                          # Harness hooks, PostToolUse & recall, lexer/permissions, rewrite fuzz, output floor
    transformers/                   # Text, structured (JSON/HTML), and language/build transformers
    safety/                         # Spill persistence, init/doctor, declarative TOML filters
    tools/                          # MCP server, audit, discover, outline/map, sessions/handoff/xray
  live_integration_tests.rs         # `#[ignore]` live network/CLI integration tests
  fixtures/                         # Captured real-world `gh`, `curl`, and CLI payloads
install.sh / install.ps1    # SHA-256 verified installers for Linux/macOS and Windows
```

---

## 2. Core Contracts (Non-Negotiable Invariants)

1. **Allowlist Over Denylist (`src/router.rs`)**
   - Only compact explicitly allowlisted `gh` subcommands (`api`, `pr view/comment/diff/list/checks`, `issue view/comment/list`, `run view/list`, `workflow list/view`, `release view/list`, `repo view/list`, `search issues/prs/code/repos`, `cache list`, `label list`, `status`, `gist list`), `glab` subcommands (`api`, `mr view/diff/list/note`, `issue view/list/note`, `ci trace/list/status/get`, `release view/list`, `repo view/list`, `label list`), `kubectl` read-only subcommands (`get`, `describe`, `logs`, `events`, `top`, `api-resources`, `cluster-info`, `explain`, `rollout history/status` without `-f`/`--watch`/`-o yaml`/`jsonpath`), `docker` read-only subcommands (`ps`, `images`, `logs`, `inspect`, `top`, `diff`, `history`, `info`, `search`, `stats --no-stream`, `compose ps/ls/images/top/logs`, `container/image/network/volume/system` read-only subcommands without `-f`/`--follow`/`--watch` or custom non-json `--format`), `git` read-only subcommands (`diff`, `show`, `log`, `status`, `branch`, `stash list/show` without `--porcelain`/`--short`/`--oneline`/`--format`/`--name-only`/`-D`/`-d`), `pytest` (without `--collect-only`/`--pdb`/`--trace`/`-s`/`--capture=no`), `cargo` (`test`/`t`, `build`/`b`, `check`/`c`, `clippy`, `doc`, `bench`, `fmt --check` without `--message-format=json`/`--nocapture`/`--list`/`-q`), and `curl`/`wget` (`-O-`/`-qO-`) HTML/JSON outputs.
   - Always pass through untouched on `TOKRIM_BYPASS=1`, regular-file `stdout` redirects (`> file` via `S_ISREG`), `--jq`/`--template`/`-o`/`-O`/`-I`/`--web`, non-UTF8 binary payloads, and streams exceeding `MAX_CAPTURE_BYTES` (`32 MB` in `src/runner.rs`).

2. **Valid JSON on `stdout` (`src/main.rs`, `src/spill.rs`, `src/transformer/json.rs`)**
   - `Pipeline::Json` **must** keep `cfg.pointer_on_stdout = false` and `cfg.cap_utf8_on_overflow = false`, emitting any `[tkr: compacted ...]` pointer to `stderr`. Never append non-JSON text or text-slice markers to `stdout` on JSON pipelines; oversized JSON is trimmed structurally via `cap_json_value`.

3. **Code Block Protection (`src/transformer/markdown.rs`, `src/transformer/html.rs`)**
   - Never alter content inside fenced code blocks (` ``` ` / `~~~`) or `<pre><code>` elements.

4. **UTF-8 Safety in Byte Scanners (`src/transformer/html.rs`, `src/spill.rs`)**
   - Never increment a byte index by `+ 1` across arbitrary text and slice `&str`: multi-byte UTF-8 characters (e.g. `\u{a0}`) will panic. Always jump to ASCII delimiters via `memchr` or use `is_char_boundary`.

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
- **Regression tests:** Every bug fix (UTF-8 boundary panics, new bot Markdown patterns, router/hook edge cases) must include a regression test in the matching module under `tests/offline/` (`cli/`, `hooks/`, `transformers/`, `safety/`, or `tools/`).

---

## 5. Rules for Adding New Tool & Subcommand Support

Every new CLI tool or subcommand added to `tkr` **must** follow these rules:

1. **Read-Only Allowlist Only:** Never allowlist mutating, auth, interactive, or streaming commands (e.g., `apply`, `delete`, `create`, `exec -it`, `-f`/`--follow`, `--watch`). Bypass flags (`--help`, `--version`, `--web`, `--jq`, `--template`, `-o`/`--output` to files) must always pass through untouched.
2. **Never Break Context or Force Re-Runs:** Compaction must preserve decision-critical data (error messages, failing check rows/URLs, source diffs, branch names, resource names/statuses). Never summarize away fields an agent will immediately have to fetch again.
3. **Reuse Existing Pipelines First:** Route new tools/subcommands to existing pipelines (`Json`, `Html`, `Logs`, `Diff`, `List`, `Describe`, `Markdown`) in `src/router.rs` before adding new transformers.
4. **Always Guarantee Complete `.raw` Spill:** Whenever output is compacted or capped, the uncompacted raw `stdout` must be preserved in `.raw` (via `spill.rs`) with the `[tkr: compacted ... | raw: <path>]` pointer (on `stderr` for JSON, `stdout` for text) so nothing is ever permanently lost.
5. **Update All Integration Surfaces Together:** When adding a new `TargetTool`, update `src/router.rs`, `src/router/tools*.rs`, `src/hook.rs` (`rewrite_command`), `src/init.rs` (`RULE_BLOCK`), `README.md`, and add tests under `tests/offline/cli/`, `tests/offline/hooks/`, and `tests/offline/transformers/`.

---

## 6. `.raw`-First Recovery Contract (For Agents Using `tkr`)

`tkr init` installs this mandatory workflow in agent rules, and all `tkr` outputs must remain compatible with it:

1. **Use `tkr` output directly first.** Do not bypass `tkr` or re-run the same command to "get the full output."
2. **Grep/read `.raw` first on missing details.** If any needed field, line, or context is missing from `tkr`'s compacted output, **always inspect the `.raw` file** (`grep`/`rg` or targeted line reads on the path in `[tkr: compacted ... | raw: ...]`) before running any other command.
3. **Only run a new command as a last resort.** Only re-run or issue a different command if you have verified the information does **not** exist in the `.raw` file.

---

## 7. Documentation & Release Hygiene

- **Benchmark & report sync:** Whenever any benchmark suite runs (`make bench`, `make eval`, `make prompt-eval`, or `make nap`), `scripts/bench/sync_reports.py` deterministically updates all marker blocks in `REPORT.md` and `README.md` from committed JSON under `scripts/bench/results/`. Never hand-edit `<!-- BEGIN:TKR_* -->` blocks; verify with `make verify-reports`.
- **Code comments:** Add concise Rustdoc (`///`) on public functions and types. Reserve inline comments for non-obvious *why* (e.g., `// Why:` explaining `memchr` UTF-8 safety, `std::mem::take` over key cloning, or `alwaysApply: true` for Cursor).
- **Installers (`install.sh`, `install.ps1`):** Must remain binary-only by default (never silently edit user agent configs unless `tkr init` or `TOKRIM_INIT=1` is explicitly requested), and must verify `SHA256SUMS.txt` before extracting. Run `bash -n install.sh` after any shell script edit.
- **Releases:** Automated via `release-please` (see `.github/workflows/release-please.yml` and `release-please-config.json`), authenticated with `secrets.RELEASE_PLEASE_TOKEN` so Release PRs trigger CI checks automatically without manual approval and created `v*` tags trigger `.github/workflows/release.yml` once via `on: push: tags: ["v*"]` (no duplicate `workflow_call` publish job). Final squash-and-merge stays manual (no auto-merge). Merge PRs with Conventional Commit titles (`feat:`, `fix:`, `perf:` trigger bumps; `docs:`, `test:`, `chore:`, `ci:`, `refactor:` do not). Manual `v*` tag pushes also trigger `.github/workflows/release.yml`.
