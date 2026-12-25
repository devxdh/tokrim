---
name: add-tool
description: >-
  Guarded workflow for adding support for a new CLI tool or subcommand to tokrim
  (`tkr`). Covers local output inspection, allowlist/bypass design, pipeline
  reuse vs custom transformers, all required integration seams, offline tests,
  selective benchmarks, agent_eval tasks, and doc/CI checks.
---

# Add a New CLI Tool or Subcommand to `tokrim` (`tkr`)

Follow every phase in order. Do not skip Phase 1 or Phase 2.

---

## Phase 1 — Local Investigation (Read-Only)

Before editing any file, inspect both the real upstream CLI and the local `tkr` seams:

1. **Capture real output from the upstream tool locally** (both passing/clean and failing/noisy runs):
   - Check which stream carries the output (`stdout` vs `stderr`, e.g. `cargo` and `bun test` write primary output to `stderr`).
   - Check exit codes on failure, ANSI escape sequences, `\r` spinner/progress overwrites, and multi-byte UTF-8 characters.
   - Check which flags make output mutating, interactive, streaming (`-f`, `--follow`, `--watch`, `--ui`), or machine-parsed (`--json`, `--jq`, `--template`, `--format`, `-o yaml`, `--reporter=json/junit`, `--test-reporter=tap`).
2. **Check if the tool or subcommand is already partially routed:**
   - Read `src/router.rs` (`PRIMARY_BINARIES` (49 tools) / `ALL_COMMAND_NAMES` (52 commands), `TargetTool`, `should_bypass`, `select_pipeline`).
   - Read `src/router/tools.rs` and `src/router/tools/{fs,infra,js}.rs` (existing flag parsers and allowlists).
   - Check existing transformers in `src/transformer/` before inventing a new one.
   - **Anti-overfitting rule:** Prefer universal pipeline improvements (e.g., two-regime JSON capping, outlier sampling, fence-safe HTML cleanup) over narrow hacks tailored to a single subcommand.

---

## Phase 2 — Design Plan (Pass All Gates Before Coding)

Write a short plan and verify it clears every gate:

1. **Allowlist only (never denylist):**
   - Explicitly list every read-only/safe subcommand and alias to wrap.
   - Bypass mutating, auth, interactive, streaming, custom-format, and `--help`/`--version` invocations.
   - Handle flag-value mutators (e.g. `gh api -X POST`, `--method=DELETE`), positional mutators (e.g. `git branch new-name`), bundled short flags (e.g. `-sb`, `-Df`), and `--` end-of-options.
2. **Choose capture mode:**
   - **Default: `stdout`-only (`runner::execute_and_capture`)** — keeps `stdin` and `stderr` inherited so prompts and real errors stream immediately.
   - **Dual-stream (`runner::execute_and_capture_both`)** — only when the tool emits its primary noisy output on `stderr` *and* your transformer preserves 100% of errors/failures while compacting noise. If either stream sets `*_streamed = true`, do **not** run `apply_pipeline()` on that empty buffer.
3. **Reuse an existing pipeline first:**
   - Structured JSON → `Pipeline::Json(profile)` (reuse `JsonProfile::Generic` unless the tool has distinct high-noise boilerplate keys)
   - HTML → `Pipeline::Html`
   - CI/pod/timestamped or ANSI logs → `Pipeline::Logs`
   - Unified diffs → `Pipeline::Diff`
   - Tabular lists / status checks → `Pipeline::List`
   - Key-value resource dumps → `Pipeline::Describe`
   - Prose / Markdown → `Pipeline::Markdown`
   - Add a new `src/transformer/<name>.rs` **only** when none of the above fit and naive stripping would drop fields an agent needs (errors, failing test names, assertion diffs, captured `stdout`, `file:line:col`, URLs).
4. **Never lose decision-critical data or break recovery:**
   - Every compacted or capped output must keep its uncompacted raw bytes recoverable via `src/spill.rs` (`.raw` pointer).
   - Do not add heavy dependencies (`clap`, `html5ever`, async runtimes) or LLM network calls.
5. **Accuracy & Economics Gates (Post-JetBrains / Weinberger-Hozez Rules):**
   - **Accuracy over compression:** Keep 100% of error messages, failing test names, assertion diffs, `file:line:col`, exit codes, and `0 failed` counts. If cutting another 10% risks even 1 extra recovery turn, do not cut it.
   - **Minimum-ROI / no tiny trims:** Never mutate small outputs (`< 1 KB`) with marginal savings (`< 35%`), and never emit output larger than raw.
   - **Cut repeat runs first:** For test runners, linters, typecheckers, and build tools, register the pipeline in `src/dedup.rs` so identical or near-identical re-runs collapse to `unchanged` or a concise line delta.
   - **Verbatim flag forwarding:** Always pass the user's flags verbatim to the real upstream binary (never reconstruct complex predicates like `find -o` or `\( ... \)`), and add a compound-flag safety test to `tests/router_and_cli_tests.rs`.

---

## Phase 3 — Implementation Checklist (Update All Surfaces Together)

Update every applicable seam in the same PR so `tkr`, hooks, `init`, `doctor`, and `rtk` coexistence never drift:

- [ ] `src/router.rs`:
  - `TargetTool` enum variant, `TargetTool::as_str()`, `TargetTool::from_name()`
  - `should_bypass()` match arm
  - `select_pipeline()` match arm
  - `Pipeline` / `JsonProfile` variant (only if adding a new transformer/profile)
- [ ] `src/router/tools.rs`:
  - `<tool>_flag_takes_value`, `<tool>_positional_subcommands` (if using `two_positional_subcommands`)
  - `is_<tool>_allowlisted()` or `<tool>_should_bypass()`
- [ ] `src/transformer.rs` & `src/transformer/<name>.rs` *(only if adding a new transformer)*
- [ ] `src/main.rs`:
  - `main()` usage line and `print_help()` summary/commands table
  - `run_proxy()` dual-stream `match` arm *(only if using `execute_and_capture_both`)*
  - `apply_pipeline()` match arm *(only if adding a new `Pipeline` variant)*
- [ ] `src/hook.rs`: add `"<tool>" => TargetTool::<Tool>` in `rewrite_command()`
- [ ] `src/init.rs`:
  - Update `RULE_BLOCK` with the tool name, subcommands, and `tkr <tool> ...` example
  - Update `run_doctor()` upstream binary check list
  - Update `apply_agy_plugin_rules()` `manifest_up_to_date` / `rule_status` checks if needed
  - Update Cursor `.mdc` frontmatter `description:` if needed
- [ ] `src/init/hooks.rs`: update `write_agy_plugin_manifest()` `description` field
- [ ] `src/init/rtk.rs`: add `"<tool>"` to `TKR_OWNED_TOOLS`

---

## Phase 4 — Guardrails & Common Traps

Avoid these bugs specifically:

1. **Breaking JSON `stdout`:** `Pipeline::Json(_)` must keep `cfg.pointer_on_stdout = false` and `cfg.cap_utf8_on_overflow = false`. Never append `[tkr: compacted ...]` or text-slice markers to JSON `stdout`.
2. **UTF-8 byte-slicing panics:** Never advance a byte index by `+ 1` across arbitrary text and slice `&str`. Jump to ASCII delimiters via `memchr` or guard with `is_char_boundary` (see `src/spill.rs`).
3. **Forgetting `stderr` capture:** Compilers and runners like `cargo` and `bun test` write primary output to `stderr`. Using `execute_and_capture` silently skips compaction.
4. **Inflating small outputs:** Do not prepend banners/headers on short or already-clean outputs. `apply_pipeline()` already falls back to `raw` when `transformed.len() >= raw.len() && raw.len() <= max_output_bytes`.
5. **Dropping debug context on failure:** Keep 100% of error messages, failing test names, assertion diffs, user stack frames, `file:line:col`, and captured `stdout`/`stderr` on failing runs (saving bytes by dropping passing rows, banners, and internal framework stack frames instead).
6. **Non-portable Unix calls:** Gate `libc` and `std::os::unix::*` behind `#[cfg(unix)]` with `#[cfg(not(unix))]` fallbacks (`ubuntu`, `macos`, and `windows` run in CI).
7. **Mutating unrelated repo/user config:** Do not edit `src/runner.rs` internals or user dotfiles unless required by the task.

---

## Phase 5 — Tests, Selective Benchmarks & `agent_eval`

No fake CLI mock shell scripts (`AGENTS.md` §4). Test offline logic against real captured output; gate live network/CLI tests behind `#[ignore]`.

### 1. Offline Tests (`tests/offline/`)
Offline tests compile as a single binary (`cargo test --test offline`) organized by layer:
- **`tests/offline/cli/router_and_cli.rs` or `tests/offline/cli/lang_routing.rs`:**
  - Assert `!should_bypass(...)` for every allowlisted subcommand, alias, and leading flag form.
  - Assert `should_bypass(...)` for mutating, streaming, machine-readable, `--help`, and `--version` forms.
  - Assert `select_pipeline(...)` returns the expected `Pipeline`.
  - Assert `tokrim::hook::rewrite_command(...)` returns `Some("tkr ...")` for allowlisted commands and `None` for bypassed commands.
- **`tests/offline/hooks/rewrite_fuzz.rs`:**
  - Add representative safe and unsafe command forms so `/bin/sh -n` and hook-envelope parity cover the new tool.
- **`tests/offline/transformers/{text,structured,lang}.rs`:**
  - Assert `res.compacted` is `true` and noise lines are removed (respecting the hook output floor / `TOKRIM_MIN_BYTES`).
  - Assert every decision-critical detail is preserved (errors, diffs, captured `stdout`, locations, resource/branch names).
  - Include a multi-byte UTF-8 regression test near any byte-scanning boundary.

### 2. Deterministic Benchmarks (`scripts/bench/targets.json` + `run.py`)
- Add a tool entry with `id`, `title`, `report_path` (`reports/<id>.md`), `requires_bin`, optional `preflight`, `notes`, and `targets` (`category`, `name`, `cmd`).
- Set `"capture_both": true` on targets whose primary output goes to `stderr` (e.g. `bun test`).
- Run selectively (do not re-run unrelated tools):
  ```bash
  cargo build --release --locked
  python3 scripts/bench/run.py --tool <id> --tkr target/release/tkr
  ```
- Verify both `scripts/bench/results/<id>.json`, `reports/<id>.md`, and root `REPORT.md` updated cleanly.

### 3. Agentic Evaluation (`scripts/bench/agent_eval.py`)
- Add the binary name to `SUPPORTED_TOOLS`.
- Add a task dict to `TASKS` (`id`, `tool_group`, `title`, `requires`, optional `preflight`, `expected_facts`, `prompt`).
- Keep `expected_facts` resilient to case-insensitive substring matching (avoid brittle hardcoded counts that break when tests grow).
- Run selectively with `--resume` so cached tasks are preserved and merged into `reports/agent_eval.md` (without `--resume`, `--json-out` is overwritten):
  ```bash
  python3 scripts/bench/agent_eval.py --provider gemini --tool <id> --resume --tkr-bin target/release/tkr
  ```
- Confirm `tkr` reduces isolated bytes and total API tokens without adding unnecessary `grep_file`/`read_file` recovery turns or losing accuracy.

---

## Phase 6 — Docs & CI Verification

1. **Sync docs:** Update `README.md` (tool table / intro) and `AGENTS.md` (topology & allowlist rule) for the new tool.
2. **Do not bump `Cargo.toml` manually:** `release-please` owns versions, `Cargo.lock` bumps, `CHANGELOG.md`, and tags on `main`.
3. **Run all verification commands before committing:**
   ```bash
   make check
   RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked
   cargo build --release --locked
   ```
4. **Use a Conventional Commit PR title** (lowercase subject, e.g. `feat(<tool>): ...`), enforced by `.github/workflows/lint-pr-title.yml`.
