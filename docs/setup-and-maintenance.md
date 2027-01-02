# Setup, Navigation, and Helpers

One-time agent setup, health checks, and shared commands used by both humans and agents.

---

## `tkr init`

Connects `tkr` to your AI coding agents. Without agent flags, it updates only agents whose config directories already exist.

```bash
# Add rules for detected agents
tkr init

# Add rules and automatic command-rewrite hooks/plugins
tkr init --hook

# Target one agent
tkr init --claude --hook
tkr init --agy --hook

# Write rules to ./AGENTS.md for project-based tools (Aider, Groq CLI, etc.)
tkr init --project

# Preview changes without writing files
tkr init --hook --dry-run

# Refresh already-configured agents only (keeps your choices intact)
tkr init --upgrade-existing --yes

# Coexist with rtk without wrapping the same commands twice
tkr init --exclude-rtk

# Remove tagged tkr rules, hooks, and completions
tkr init --remove
```

Supported agent flags: `--all`, `--agy`, `--claude`, `--codex`, `--gemini-cli`, `--copilot`, `--openclaw`, `--cline`, `--opencode`, `--pi`, `--cursor`, `--windsurf`, `--project`.

---

## `tkr doctor`

Checks upstream tools, `PATH`, Tab completions, `rtk` coexistence, and agent configs.

```bash
tkr doctor
tkr doctor --fix --dry-run
tkr doctor --fix
tkr doctor --quiet     # only print warnings; exit non-zero if any exist
```

---

## `tkr completions`

Installs dynamic Tab completions (bash, zsh, fish, PowerShell) with live session IDs and `git`/`gh`/`ls`/`cargo` delegation.

```bash
tkr completions --install
tkr completions --install zsh
tkr completions --remove
tkr completions fish   # print script to stdout
```

Add `--dry-run` to preview the target file path.

---

## `tkr update`

Detects how `tkr` was installed (Homebrew, Cargo, or installer script), upgrades it, and refreshes already-configured agent rules and shell completions.

```bash
tkr update --check
tkr update --dry-run
tkr update
tkr update --no-init   # upgrade binary only
```

---

## `tkr mcp`

Starts a local stdio MCP server exposing 4 read-only tools: `run_compact`, `recall_raw`, `code_outline`, and `stats`. Use `tkr mcp init` for hook-less or GUI clients (Claude Desktop, Zed, Cline, Windsurf).

```bash
tkr mcp init --dry-run
tkr mcp init
tkr mcp init --help
```

---

## `tkr outline` and `tkr map`

Compact symbol helpers for finding line ranges before reading large files.

```bash
# List symbols with 1-indexed line numbers
tkr outline src/router.rs
tkr outline src/main.rs --max-symbols 40 --json

# Print a pruned repo map with line counts and top symbols
tkr map
tkr map src --depth 3 --max-files 80 --max-bytes 8000
```

---

## `tkr recall`

Inspect spilled `.raw` backup files created when `tkr` trims output.

```bash
tkr recall list
tkr recall latest --errors
tkr recall gh "status" -C 2
tkr recall /path/to/file.raw -L 120-200
tkr recall /path/to/file.raw --around 450
tkr recall /path/to/file.raw --tail 40
tkr recall /path/to/api.raw --json-path "items[0].name"
```

---

## `tkr pipe`

Compacts piped script output by auto-detecting format (or using an explicit flag).

```bash
some-script | tkr pipe
cat response.json | tkr pipe --json
curl -sL https://example.com | tkr pipe --html
cat ci.log | tkr pipe --log
git diff | tkr pipe --diff
```

Flags: `--json`, `--html`, `--md`, `--log`, `--diff`, `--list`.

---

## `tkr filter` and `tkr trust`

Inspect or test built-in, user, and project TOML filters. Repo-local `.tokrim/filters.toml` files stay disabled until explicitly trusted.

```bash
tkr filter list
tkr filter test
tkr trust
tkr trust --list
tkr trust --revoke
```
