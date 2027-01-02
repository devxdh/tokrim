# Learn and Autopsy

Neither command needs `tkr init`, hooks, or config files. Both read the local session logs that coding agents already write to disk: `agy`, `claude`, `codex`, `opencode`, `copilot`, `gemini`, `pi`, `cursor`, `openclaw`, and `cline`.

Known secret formats are redacted before anything is printed or saved.

---

## `tkr learn`

Scans past sessions to find mistakes your agents repeat, and checks whether your repo's `AGENTS.md` or `CLAUDE.md` is bloated or points to deleted files.

### Common commands

```bash
# Scan recent sessions across all repos and active agents (last 30 days)
tkr learn

# Scope to the repo you are inside (or pass any repo path)
tkr learn .
tkr learn ~/projects/rtk -d 14

# Preview where --apply would save rules (changes nothing)
tkr learn . --apply --dry-run

# Save pure Markdown rules under ~/.config/tokrim/learned/<repo>.md
# (never modifies repo AGENTS.md, CLAUDE.md, or .gitignore)
tkr learn . --apply

# Opt in to writing a tagged block into a file you own
tkr learn . --apply --target AGENTS.md
tkr learn . --apply --target CLAUDE.md

# Copy the rule block to your clipboard
tkr learn . -c

# Print and copy a redacted prompt of receipts to paste into your own agent
tkr learn . -p -c

# Export a dark-mode SVG card
tkr learn --svg --out learn.svg
```

### What it checks

- **Context file health:** flags `AGENTS.md` or `CLAUDE.md` when it is longer than 150 lines or 8 KB (with an estimated token cost per turn), and lists backticked repo file paths that no longer exist on disk.
- **Rule effectiveness & stale rules:** `--apply` saves a separate `<repo>.baseline.json` file beside the rules under `~/.config/tokrim/learned/` (keeping the Markdown pure). Later runs show error and edit-mismatch deltas and flag applied rules with no recent hits.
- **Lockfile-backed checks:** when `pnpm-lock.yaml`, `bun.lock`/`bun.lockb`, `yarn.lock`, `uv.lock`, or `Cargo.lock` exists and an agent runs the wrong tool and fails, emits a rule backed by that lockfile.
- **Error-signature clusters:** groups unambiguous errors (`No module named`, `command not found`, `missing script`, `EADDRINUSE`, `permission denied`, `No space left on device`) into concrete rules.
- **Command swaps:** finds a failing command followed by a succeeding substitute (for example `npm test` -> `pnpm test` or missing flags).
- **Edit mismatch hotspots:** files where edits repeatedly fail with target-not-found, plus how often that forced a re-read. Multiple files collapse into one rule in `AGENTS.md`.
- **Repeated full reads:** large files (12 KB+ or 300+ lines) read in full more than once. Multiple files collapse into one rule in `AGENTS.md`.
- **Host truncations:** commands whose output hit a host truncation banner.
- **Secret markers:** counts where redacted secrets showed up in tool outputs. Values are never printed.
- **Failure diagnostics:** repeated failing commands without a clear substitute. Kept out of `AGENTS.md` unless you pass `--all-rules`.

### Why it caps rules at 5

Long, generic instruction files add tokens to every turn and hurt task accuracy. By default, `tkr learn` emits at most 5 concrete rules and leaves generic retry loops in the terminal diagnostics.

### Flags

| Flag | What it does |
| :--- | :--- |
| `[path]` | Scope to a repository directory (`.` for current repo) |
| `--days`, `-d <N>` | Look back `N` days (default: `30`) |
| `--agent`, `-a <name>` | Only scan one agent (`agy`, `claude`, `codex`, `opencode`, ...) |
| `--repo` | Same as `.` (scope to the current git repo) |
| `--all` | Scan sessions across all repos (default) |
| `--min-count <N>` | Minimum repeats needed to report a pattern (default: `2`) |
| `--limit`, `-n <N>` | Maximum findings shown (default: `10`) |
| `--apply` | Save rules to `~/.config/tokrim/learned/<repo>.md` (or `--target`) |
| `--dry-run` | Preview `--apply` without writing files |
| `--all-rules` | Include generic failure-loop rules in the output block |
| `--copy`, `-c` | Copy the rule block (or `--prompt`) to the clipboard |
| `--prompt`, `-p` | Print a redacted prompt of receipts to paste into your own agent |
| `--target <path>` | Explicitly update a tagged block in a file you choose (e.g. `AGENTS.md`) |
| `--svg` | Write a dark-mode SVG card |
| `--out`, `-o <path>` | Output path for `--svg` (default: `tkr-learn.svg`) |
| `--json` | Print JSON |
| `--no-color` | Disable ANSI colors |

### Notes

- By default, `--apply` never touches `AGENTS.md`, `CLAUDE.md`, or `.gitignore`, so it stays clean on open-source repos. Pass `--target <path>` only when you want to update a file you own.
- When `tkr init --hook` is installed on Antigravity, Claude Code, Codex, or Gemini CLI, a `SessionStart` hook loads `~/.config/tokrim/learned/<repo>.md` once per session when that file exists (and adds nothing when it does not).
- When you pass `--target <path>`, `tkr` only updates the section between `<!-- tokrim-learned:start ... -->` and `<!-- tokrim-learned:end -->`. Your other rules stay untouched.
- Claude Code deletes transcripts after 30 days by default (`cleanupPeriodDays` in `~/.claude/settings.json`). If older sessions are missing, check that setting.
- Scans up to 250 sessions per run, balanced across active agents so one high-volume tool does not hide the others.

---

## `tkr autopsy`

Breaks down one session step by step so you can see where errors, loops, truncations, large outputs, and `.raw` recalls happened.

### Common commands

```bash
# Pick the highest-waste session from the last 7 days and open it in your browser
tkr autopsy -w --html --open

# Inspect the newest session in the terminal
tkr autopsy latest

# Inspect a specific session by ID or unique prefix
tkr autopsy b9fc1dc8

# Filter --worst to one agent and a wider window
tkr autopsy --agent opencode --worst --days 30 --html

# Export a dark-mode SVG card
tkr autopsy b9fc1dc8 --svg --out session.svg

# Copy a redacted Markdown summary for an issue, PR, or chat
tkr autopsy --worst --copy
```

### Using the HTML report

`--html` writes one local HTML file with no external scripts, fonts, or images.

- Click any **red** (error) or **amber** (truncation) dot on the burn chart to jump to and open that step.
- Press **`e`** to jump to the next error row.
- Press **`/`** to search commands, paths, and error lines. Press **`Esc`** to clear.
- Use filter buttons (`All`, `Errors`, `Loops`, `Large`, `Truncated`, `Shell`, `Read`, `Edit`, `.raw Recalls`) to narrow the waterfall.
- Click any row to expand the redacted command, target path, token counts, duration, and error line.
- Click **Copy summary** to copy a short redacted recap.

### Flags

| Flag | What it does |
| :--- | :--- |
| `[session-id\|latest]` | Session ID prefix or `latest` (default: `latest`) |
| `--worst`, `-w` | Pick the highest-waste session within `--days` |
| `--days`, `-d <N>` | Lookback window for `--worst` (default: `7`) |
| `--agent`, `-a <name>` | Limit lookup to one agent |
| `--html` | Write a standalone interactive HTML waterfall |
| `--open` | Write `--html` and open it in the default browser |
| `--copy`, `-c` | Copy a redacted Markdown summary to the clipboard |
| `--svg` | Write a dark-mode SVG card |
| `--out`, `-o <path>` | Output path for `--html` or `--svg` |
| `--json` | Print JSON |
| `--no-color` | Disable ANSI colors |

### Limitations

- Chained shell commands (`a && b && c`) appear as `a && ...` in hotspot lists so a later failure is not blamed solely on `a`.
- Full token counts appear for agents that record them per step (such as `agy`, `claude`, and `opencode` totals); other agents show output bytes instead.
- Some hosts (like `agy`) cap stored tool text inside transcripts, so peak output sizes reflect what was saved on disk.
