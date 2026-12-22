# Contributing to `tokrim` (`tkr`)

Thanks for helping improve `tkr`. This guide covers local setup, where things live, and how to open a pull request.

For a deeper look at how `tkr` routes, cleans, and spills output, read [ARCHITECTURE.md](./ARCHITECTURE.md).

When adding support for a new CLI tool or subcommand, follow [.agents/skills/add-tool/SKILL.md](./.agents/skills/add-tool/SKILL.md).

---

## 1. Local Setup

You need a recent stable Rust toolchain (`edition = "2024"`):

```bash
git clone https://github.com/devxdh/tokrim.git
cd tokrim
cargo test --locked
```

Build a release binary at `target/release/tkr`:

```bash
cargo build --release --locked
```

---

## 2. Codebase Map

| Path | Responsibility |
| :--- | :--- |
| `src/main.rs` | CLI entrypoint, built-in subcommands, `run_pipe`, `run_proxy` |
| `src/runner.rs` | `$PATH` lookup, `fstat` redirect check, 32 MB stdout & dual-stream (`stdout` + `stderr`) capture |
| `src/router.rs` & `src/router/tools.rs` | Allowlist routing & flag parsers (40 tools: adds `golangci-lint`, `terraform`, `tofu`, `aws`, `gcloud`, `az`, `mvn`, `gradle`, `ctest`, `make`, `ninja`) |
| `src/transformer.rs` | `Transformer` trait, `TransformContext`, `TransformResult`, shared line/whitespace helpers |
| `src/transformer/describe.rs` | `kubectl describe` & `docker info` cleaner |
| `src/transformer/markdown.rs` | GitHub/GitLab PR, MR, issue, and release Markdown cleaner (keeps fenced code blocks intact) |
| `src/transformer/logs.rs` | CI & pod log cleaner (ANSI/offset-safe timestamp/`##[group]` stripping, duplicate collapse) |
| `src/transformer/json.rs` | Structural JSON cleaner (`gh`/`glab`/`kubectl`/`docker`/HTTP) and array cap (`cap_json_value`) |
| `src/transformer/html.rs` & `html/entities.rs` | HTML-to-Markdown cleaner (`<main>`/`<article>`, tables, code langs, entities, SPA fallback) |
| `src/transformer/diff.rs` | `gh pr diff` / `glab mr diff` / `git diff` lockfile and generated-bundle omission |
| `src/transformer/git.rs` | `git status` hint stripping and `git log` one-line stanza compaction |
| `src/transformer/pytest.rs` | `pytest` cleaner (collapses passes, surfaces warnings, preserves all failures & stdout) |
| `src/transformer/pytool.rs` | `ruff`, `mypy`, `pip`/`pip3`, and `uv` dual-stream cleaner (groups codes, strips download noise) |
| `src/transformer/cargo.rs` | `cargo` dual-stream cleaner (per-suite summaries, `fmt --check` hunks, warning dedup) |
| `src/transformer/go.rs` | `go` dual-stream cleaner (`test`/`build`/`vet`/`doc`, drops passing `t.Log`, keeps failures) |
| `src/transformer/infra.rs` | `golangci-lint` and `terraform`/`tofu` dual-stream cleaner (groups diagnostics, drops refresh/unchanged attrs) |
| `src/transformer/build.rs` | `mvn`/`gradle`, `ctest`, `make`, and `ninja` dual-stream cleaner (drops downloads/steps, groups warnings) |
| `src/transformer/jstest.rs` | `vitest`/`jest`/`bun test`/`node --test` dual-stream cleaner (strips passes & internal frames) |
| `src/transformer/jsdiag.rs` | `tsc`/`eslint`/`biome`/`prettier --check` dual-stream cleaner (groups repeated errors/rules) |
| `src/transformer/jspkg.rs` | `npm`/`npx`/`pnpm`/`yarn`/`bun` scripts (delegating to `jstest`/`jsdiag`), pkg ops, and `vite`/`esbuild`/`next` builds |
| `src/transformer/list.rs` | `gh`/`glab`/`kubectl`/`docker` list, `search`, `gh pr checks`, and `gh run view` compactor |
| `src/spill.rs` | Private `.raw` spill persistence (`0700`/`0600`), 24h TTL cleanup, drop-summary metadata |
| `src/stats.rs` & `src/update.rs` | Append-only `stats.tsv` tracker (`tkr stats` card UI, spills, `--tool`, `--json`) and cached non-blocking update check |
| `src/init.rs`, `init/rules.rs`, `init/doctor.rs`, `init/hooks.rs`, `init/rtk.rs`, `hook.rs` | `tkr init` (native Antigravity plugin + tagged global files), `tkr doctor`, `rtk` coexistence, `PreToolUse` hook |
| `src/completions.rs` | Static `bash`, `zsh`, `fish`, and `powershell` completion scripts |
| `tests/*.rs` | Dedicated offline suites (`router_and_cli`, `lang_routing`, `transformer_text`, `transformer_lang`, `transformer_structured`, `spill_and_init`) + `live_integration_tests` |

---

## 3. Core Invariants

1. **Valid JSON on `stdout`**: `Pipeline::Json` always emits valid JSON to `stdout`; any `[tkr: compacted ... | raw: ...]` pointer goes to `stderr`.
2. **UTF-8 safety**: Never increment a byte index by `+ 1` across arbitrary text and slice `&str`. Use `memchr` for ASCII delimiters or `is_char_boundary`.
3. **Code block protection**: Fenced code blocks (` ``` ` / `~~~`) and `<pre><code>` contents keep their formatting.
4. **Cross-platform builds**: Keep `libc` and `std::os::unix::*` gated behind `#[cfg(unix)]` with `#[cfg(not(unix))]` fallbacks so Windows and macOS build cleanly.
5. **No fake CLI mock scripts in tests**: Test offline logic directly against fixtures in `tests/fixtures/`, and put live network tests behind `#[ignore = "requires live gh auth and network"]`.

### Optional: Testing Upstream CLIs with `tokrim-lab`

Docker is **not** required to contribute (`cargo test --locked` runs offline in `<1s`). If you want to capture real outputs from `golangci-lint`, `tofu`, `mvn`, `cmake`/`ninja`/`ctest`, `ruff`, `mypy`, or `pytest` without installing them locally, use the optional container in [`scripts/bench/lab/`](./scripts/bench/lab/README.md):

```bash
docker build -t tokrim-lab scripts/bench/lab
docker run --rm -v "$PWD/tests/fixtures:/out" tokrim-lab tokrim-capture /out
```

*(Cloud CLIs like `aws`, `gcloud`, and `az` are intentionally excluded — add small redacted JSON fixtures under `tests/fixtures/` instead.)*

To benchmark `raw` vs `rtk` vs `tkr` end-to-end with your own AI agent (Claude Code, Codex, Antigravity, Cursor, OpenCode) and contribute a report under [`reports/agents/`](./reports/agents/README.md), follow [`.agents/skills/agent-benchmark/SKILL.md`](./.agents/skills/agent-benchmark/SKILL.md).

---

## 4. Pull Request Workflow

1. **Branch from `main`** (e.g., `fix/html-entity-decode`, `feat/gh-search-json`, `docs/readme-update`).
2. **Use Conventional Commits** for commit messages and PR titles with a lowercase subject (enforced by `.github/workflows/lint-pr-title.yml`). `feat:`, `fix:`, `perf:`, and `revert:` trigger automated release bumps via `release-please`; `docs:`, `test:`, `chore:`, `ci:`, `refactor:`, and `style:` do not.
3. **Add a regression test** in the matching `tests/*.rs` suite for any bug fix or new compaction rule.
4. **Update `Cargo.lock`** in the same commit if `Cargo.toml` changes (CI runs with `--locked`).
5. **Run all CI checks before pushing**:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --all-targets --locked -- -D warnings
   RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked
   cargo test --locked
   ```
   *(If your machine has a custom `~/.config/rustfmt/rustfmt.toml`, verify formatting with `cargo fmt --all -- --config fn_params_layout=Tall --check`.)*

---

## 5. Automated Releases

Releases are managed by `release-please` (`.github/workflows/release-please.yml` + `release-please-config.json`):

1. PRs merged into `main` with `feat:`, `fix:`, `perf:`, or `revert:` titles update a single **Release PR** that bumps `Cargo.toml`, `Cargo.lock`, and `CHANGELOG.md`. The workflow uses `secrets.RELEASE_PLEASE_TOKEN` so CI checks on Release PRs run automatically; final squash-and-merge remains manual.
2. Merging the Release PR creates the `vX.Y.Z` tag and triggers `.github/workflows/release.yml` automatically (5-target binary builds, GitHub Release + `SHA256SUMS.txt`, Homebrew tap update, and `cargo publish --locked`).
3. Non-release PRs (`docs:`, `test:`, `chore:`, `ci:`, `refactor:`) never bump the version or trigger a release.
