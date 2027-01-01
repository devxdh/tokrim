# `tokrim` (`tkr`) Architecture

## 1. How It Works (The 5 Layers)

`tokrim` (`tkr`) is a local, rule-based CLI output compactor written in Rust. It makes **no LLM calls**, runs **no daemon**, and ships as a single compiled binary (statically linked with `musl` on Linux so it works in Alpine and older containers without glibc issues).

Every command flows through five simple layers:

1. **Hooks & Lexer (`src/hook.rs`, `src/hook/lexer.rs`, `src/hook/permissions.rs`, `src/posthook.rs`)**: Intercepts agent shell commands (`PreToolUse` / `BeforeTool`), respects user permission rules, rewrites safe allowlisted commands to `TOKRIM_HOOK=1 tkr ...`, and runs a confidence-tiered `PostToolUse` pass on large uncovered shell outputs, MCP results, and `WebFetch`.
2. **Router & Runner (`src/router.rs`, `src/router/tools*.rs`, `src/runner.rs`)**: Matches 49 primary tools (52 commands incl. `pip3`, `mvnw`, `gradlew`) via a strict read-only allowlist. Preserves exit codes, signals, `stdin`, and `stderr`, and bypasses anything exceeding `32 MB` or redirected to a file.
3. **Transformers (`src/transformer/*.rs`)**: Cleans output using pure-Rust rules while protecting code blocks, failing tests, stack traces, and valid JSON on `stdout`.
4. **Safety Nets (`src/spill.rs`, `src/transformer/redact.rs`, `src/dedup.rs`)**: Saves full raw logs to private `.raw` files (`0700` dir / `0600` files, 24h TTL), applies a Do-No-Harm floor in hook mode, redacts real credentials/PEM keys while leaving test placeholders alone, and deduplicates repeated runs inside a session.
5. **Setup & Local Tools (`src/init*.rs`, `src/mcp*.rs`, `src/stats.rs`, `src/audit.rs`, `src/discover.rs`, `src/outline.rs`, `src/review*.rs`, `src/pack.rs`, `src/sessions*.rs`, `src/xray.rs`)**: Installs agent rules/hooks, serves hook-less MCP clients, tracks local savings, reviews diffs, packs/redacts code, hands off sessions, audits repos, replays transcripts offline, and extracts symbol outlines/maps.

---

## 2. Supported Tool Families

1. **GitHub & GitLab (`gh`, `glab`)**: read-only `api`, PR/MR views & diffs, issues, CI runs/traces, releases, repos, lists, and JSON outputs.
2. **Containers (`kubectl`, `docker`)**: read-only `get`/`describe`/`logs`/`events`/`top`/`explain`/`rollout`, `ps`/`images`/`inspect`/`stats --no-stream`/`compose`, and JSON outputs.
3. **Git (`git`)**: `diff`, `show`, `log`, `status`, `branch` (listing), and `stash list/show`.
4. **Python (`pytest`, `ruff`, `mypy`, `pip`/`pip3`, `uv`)**: test output plus dual-stream lint, typecheck, and package operations.
5. **Rust (`cargo`)**: dual-stream `test`, `build`, `check`, `clippy`, `doc`, `bench`, and `fmt --check`.
6. **Go (`go`, `golangci-lint`)**: dual-stream `test`, `build`, `vet`, `doc`, and `golangci-lint run`.
7. **Infra & Cloud (`terraform`, `tofu`, `aws`, `gcloud`, `az`)**: plan/validate/show/output cleaners and read-only cloud JSON compaction.
8. **JVM & C/C++ (`mvn`/`mvnw`, `gradle`/`gradlew`, `ctest`, `make`, `ninja`)**: dual-stream build/test cleaners.
9. **JS/TS (`vitest`, `jest`, `playwright`, `bun`, `bunx`, `node`, `tsc`, `eslint`, `oxlint`, `biome`, `prettier`, `oxfmt`, `npm`, `npx`, `pnpm`, `yarn`, `vite`, `esbuild`, `next`)**: test, diagnostic, package, and bundler cleaners.
10. **Search & Filesystem (`rg`, `grep`, `find`, `ls`, `tree`)**: file-grouped search compaction and compact directory listings.
11. **HTTP & Pipes (`curl`, `wget -O-`, `tkr pipe`)**: HTML-to-Markdown, JSON API compaction, and stdin payload auto-detection.

---

## 3. Process Boundary & Bypass Rules

### Invocation Modes

- **Explicit wrapper**: `tkr gh ...`, `tkr cargo test`, `tkr curl -sL <url>`.
- **PATH shim / symlink**: `tkr` symlinked as an upstream binary; `runner::find_upstream_binary` skips `current_exe()` so it never loops.
- **Built-ins**: `pipe`, `init`, `doctor`, `hook`, `rewrite`, `stats`, `audit`, `discover`, `xray`, `review`, `session`, `handoff`, `outline`, `map`, `pack`, `redact`, `recall`, `filter`, `trust`, `mcp`, `completions`, `update`.

### When `tkr` Passes Output Through Untouched

- `TOKRIM_BYPASS=1` is set.
- `stdout` is redirected to a regular file (`fstat` `S_ISREG`), so `tkr curl ... > page.html` writes raw bytes. Commands invoked with `TOKRIM_HOOK=1` are the exception because harnesses like Claude Code capture Bash output in a regular file (and the hook already skips commands with redirects).
- Output exceeds `MAX_CAPTURE_BYTES` (`32 MB`): `runner.rs` flushes the buffer and streams the rest directly.
- Non-UTF8 binary payloads.
- Mutating, interactive, streaming (`-f`/`--watch`), or custom-format flags (`--jq`, `--template`, `-o`, `-I`, `--web`).
- **Hook Do-No-Harm floor**: in hook mode, small low-ROI cuts (`raw < 1,536 B`, `saved < 512 B`, `< 60%`) pass through raw so hook overhead never costs more than it saves. Override with `TOKRIM_MIN_BYTES`.

---

## 4. Module Map (`src/`)

```text
src/
├── main.rs / lib.rs        # CLI entrypoint, dispatch, library root
├── runner.rs               # $PATH lookup, fstat redirect check, 32 MB streaming capture
├── router.rs               # PRIMARY_BINARIES (49) / ALL_COMMAND_NAMES (52) & pipeline routing
├── router/tools/           # Tool-specific allowlist/bypass parsers (tools.rs, fs.rs, infra.rs, js.rs)
├── hook.rs                 # PreToolUse handlers (claude, codex, cursor, gemini, copilot, cline, agy)
├── hook/lexer.rs           # Quote/escape/comment-aware shell lexer & rewrite splitter
├── hook/permissions.rs     # Claude Code permission rule guard (Deny > Defer > Ask > Allow > Default)
├── posthook.rs             # Confidence-tiered PostToolUse compactor (Claude, Copilot, Cursor, OpenClaw, Pi)
├── spill.rs                # Content-addressed .raw backups, 24h TTL, two-regime Tier-2 cap
├── dedup.rs                # Session-scoped repeat-run deduplication & delta output
├── filters.rs              # Declarative TOML filter engine (built-ins + trusted project filters)
├── stats.rs                # Append-only stats.tsv, 24 KB delivered counterfactual, PNG/SVG cards
├── audit.rs                # Read-only repo scorecard (`tkr audit`)
├── discover.rs             # Offline local transcript replay (`tkr discover --replay`)
├── xray.rs                 # Read-only cross-harness waste/retry/secret report & SVG card (`tkr xray`)
├── review.rs / review/     # Pre-commit diff reviewer (`tkr review`)
├── sessions.rs / sessions/ # Cross-harness `tkr session list|resume` and `tkr handoff` (10 harnesses)
├── pack.rs                 # Budgeted symbol-aware `tkr pack` and standalone `tkr redact`
├── outline.rs              # Symbol outlines (`tkr outline`) & bounded repo maps (`tkr map`)
├── recall.rs               # Bounded `.raw` slice reader (`tkr recall`)
├── init.rs / init/         # Rules, doctor (--fix), RTK coexistence, and hook/plugin installers
├── mcp.rs / mcp/           # Zero-dependency stdio JSON-RPC MCP server (`tkr mcp`)
├── completions.rs          # Shell completions (bash, zsh, fish, PowerShell)
├── ui.rs / update.rs       # Terminal styling & cached background release check
└── transformer/
    ├── mod (transformer.rs) # Transformer trait, TransformContext, Do-No-Harm floor
    ├── json.rs             # Two-regime JSON cap (20 KB / 6 KB) + statistical outlier sampling
    ├── html.rs + entities.rs # Single-pass UTF-8-safe HTML-to-Markdown cleaner
    ├── markdown.rs         # Fence-safe Markdown & embedded HTML cleanup
    ├── logs.rs             # CI/pod log cleaner (ANSI, timestamps, template dedup, stack folding)
    ├── diff.rs             # Lockfile/generated-bundle hunk omission & diff index preamble
    ├── describe.rs         # kubectl describe cleaner
    ├── list.rs             # Tabular list & gh pr checks compactor
    ├── git.rs              # git status & git log compactor
    ├── search.rs / fs.rs   # rg/grep & find/ls/tree compactors
    ├── pytest.rs / pytool.rs # Python test, lint, and package cleaners
    ├── cargo.rs            # Rust dual-stream cleaner
    ├── go.rs               # Go dual-stream cleaner
    ├── infra.rs / build.rs # terraform/tofu, golangci-lint, mvn/gradle/ctest/make/ninja
    ├── jstest.rs / jsdiag.rs / jspkg.rs # JS/TS test, diagnostic, package, and bundler cleaners
    ├── redact.rs           # Deterministic credential & PEM redactor (skips test placeholders)
    └── base64.rs           # High-entropy/base64 blob folding
```

---

## 5. Key Compaction & Safety Design Decisions

- **Valid JSON always (`src/transformer/json.rs`)**: `Pipeline::Json` keeps `pointer_on_stdout = false` and `cap_utf8_on_overflow = false`; any `.raw` pointer goes to `stderr`. Uses a **two-regime budget**: complete valid JSON up to `20 KB`, and when truncation is unavoidable it drops to a tight `6 KB` while retaining high-signal statistical outliers (e.g. degraded/error records in otherwise uniform arrays).
- **Tier-2 overflow & `.raw` recovery (`src/spill.rs`)**: Full uncompacted `stdout` is saved in `$TOKRIM_SPILL_DIR`, `$XDG_RUNTIME_DIR/tokrim`, or `/tmp/tokrim-<uid>` (`0700`/`0600`, 24h TTL) as `<tool>-<hash>.raw`. When text exceeds `TOKRIM_MAX_BYTES` (`16,384` default), Tier-2 drops to `6 KB` while preserving head, tail, and middle-of-log failure windows. Clean passing summaries emit a calm pointer so agents don't waste a turn re-reading `.raw`.
- **Code & generic protection (`src/transformer/markdown.rs`, `src/transformer/html.rs`)**: Fenced code blocks (` ``` ` / `~~~`) and `<pre><code>` are never modified. Inline HTML cleanup strips boilerplate tags (`<p>`, `<ul>`, `<li>`, `<blockquote>`, headings, `<code>`, `<a href>`) outside code fences without touching type generics like `Vec<String>` or `Option<T>`.
- **Confidence-tiered `PostToolUse` (`src/posthook.rs`)**: Never touches `Read`/`Edit`/`Write`. Below `16 KB`, skips piped/filtered/multi-line commands (`|`, `\n`, `--jq`, `--format`, `--template`, `jsonpath`) and requires `>= 50%` & `>= 4 KB` saved on heuristic logs so targeted user filters stay intact.
- **Deterministic secret redaction (`src/transformer/redact.rs`)**: Masks real credentials and PEM private keys before output reaches the model, while skipping obvious fixture placeholders (`AKIAIOSFODNN7EXAMPLE`, `fake_key`, `your_api_key`, `dummy`, `example`, etc.). Opt out with `TOKRIM_REDACT=0`.
- **Honest cost accounting (`src/stats.rs`, `src/discover.rs`)**: `tkr stats` caps each run at `24,000 B` for its `Delivered*` counterfactual so multi-MB dumps don't inflate savings. See [`REPORT.md`](./REPORT.md), [`reports/prompt_vs_tkr.md`](./reports/prompt_vs_tkr.md), and [`reports/nap_eval.md`](./reports/nap_eval.md) for reproducible benchmarks.
