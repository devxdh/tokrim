# Sessions, Handoff, and Stats

Read-only tools for working across coding agents and checking where tokens go.

Supported session stores: `agy`, `claude`, `codex`, `opencode`, `copilot`, `gemini`, `pi`, `cursor`, `openclaw`, and `cline`.

---

## `tkr session`

List and resume local sessions across all 10 agents.

```bash
# List recent sessions, hiding /tmp scratch runs
tkr session list --no-tmp

# Filter by agent, current directory, or search text
tkr session list --agent claude
tkr session list --here
tkr session list --search "auth" -n 10

# Print the native resume command (add --exec to run it)
tkr session resume b9fc1dc8
tkr session resume b9fc1dc8 --exec
```

`tkr session handoff` is an alias for `tkr handoff`.

### `tkr session list` flags

| Flag | What it does |
| :--- | :--- |
| `--agent <name>` | Filter by agent |
| `--here` | Only show sessions from the current directory |
| `--no-tmp` | Hide sessions under `/tmp` or the OS temp directory |
| `--search <q>` | Match title, directory, or session ID |
| `-n <count>` | Max sessions shown (default: `20`) |
| `--all` | Show all matching sessions |
| `--json` | Print JSON |
| `--no-color` | Disable ANSI colors |

---

## `tkr handoff`

Builds a short, redacted Markdown brief anchored to your current `git status`, recent commits, modified files, latest errors, and recent commands so you can switch agents or paste into a web chat without re-explaining the task.

```bash
# Copy a brief from the most recent session for Codex
tkr handoff --to codex --copy

# Pick a specific session and limit size (~2k tokens)
tkr handoff b9fc1dc8 --budget 2k --write HANDOFF.md

# Save the brief and launch Claude in that session's directory
tkr handoff b9fc1dc8 --to claude --launch
```

### Flags

| Flag | What it does |
| :--- | :--- |
| `[session-id]` | Session ID or prefix (defaults to newest session) |
| `--agent <name>` | Filter source agent when picking the newest session |
| `--to <name>` | Target agent (`claude`, `codex`, `opencode`, `agy`, `gemini`, `copilot`, `pi`, `cline`) |
| `--budget <size>` | Max size (`4k` = ~4k tokens, or raw bytes; default: `4k`) |
| `--copy`, `-c` | Copy brief to the clipboard |
| `--write <path>` | Write brief to a file |
| `--launch` | Save brief and launch `--to` in the session directory |
| `--json` | Print metadata and brief as JSON |

---

## `tkr xray`

Aggregate view across local sessions: large reads, host truncations, edit-mismatch loops, back-to-back repeats, secret hits, and true `.raw` recalls.

```bash
tkr xray --days 7
tkr xray --agent claude --days 14
tkr xray --days 7 --svg --out xray.svg
```

Flags: `--days <N>`, `--agent <name>`, `--svg`, `--out <path>`, `--json`, `--no-color`.

---

## `tkr discover`

Scans local Claude Code and Antigravity logs to see which shell commands `tkr` could have compacted. Add `--replay` to replay recorded outputs offline against a 24 KB delivered cap.

```bash
tkr discover --days 7
tkr discover --days 7 --replay
```

Flags: `--days <N>`, `--replay`, `--json`, `--no-color`.

---

## `tkr audit`

Test-drive `tkr` on your repo before changing any agent setup. Default mode is read-only and does not write `.raw` files or update `stats.tsv`.

```bash
# Fast read-only checks (git, ls, find, rg)
tkr audit

# Add linters/typecheckers (cargo check, ruff, mypy, go vet, tsc, eslint, oxlint, biome)
tkr audit --checks

# Add test suites (runs repo code; may write caches like target/)
tkr audit --with-tests

# Add remote/daemon read-only checks (gh, docker, kubectl)
tkr audit --online

# Score a saved log, JSON, or HTML file
tkr audit --file build.log

# Compare one command side-by-side (raw vs tkr)
tkr audit -- cargo test

# Print or save a Markdown table
tkr audit --sample --share --out audit.md
```

Use `--rate <$/1M|preset>` to estimate uncached token cost per 100 runs, `--timeout <secs>` to adjust command timeouts, or `--json` for scripts.

---

## `tkr stats`

Shows locally recorded byte, token (`saved bytes / 4`), and `.raw` backup savings from `tkr` runs. Treat it as a compression meter before prompt caching and host truncation caps, not an exact API bill.

```bash
tkr stats
tkr stats --since 7d --rate sonnet
tkr stats --tool cargo
tkr stats --share
tkr stats --card --rate helium
tkr stats --card --svg --out savings.svg
```

Other flags: `--png`, `--out <path>`, `--markdown` (alias for `--share`), `--json`, `--no-color`, `--reset`.
