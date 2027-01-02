# Undo Agent Shell Changes (`tkr undo`)

Most coding agents already checkpoint edits made through their own `Edit`/`Write` tools (`/rewind`). What they miss is everything done through the shell: `rm`, `mv`, `sed -i`, `python3 fix.py`, `cargo fix`, formatters, and migrations.

Once `tkr init --hook` is installed, `tkr` saves a shadow Git snapshot before mutating agent shell commands. Snapshots live under hidden `refs/tkr/undo/<session>` commits inside Git's object store, so they never touch `git log`, `git branch`, `git stash`, or `.git/index`.

## When `tkr undo` helps vs built-in tools

| Situation | Built-in `/rewind` | `git restore` | `tkr undo` |
| :--- | :--- | :--- | :--- |
| Agent broke files via `Edit`/`Write` | Yes | Only back to last commit | Yes |
| Agent broke files via bash (`rm`, `mv`, `sed -i`, scripts, formatters) | Usually no | Only back to last commit | Yes |
| You had uncommitted edits or untracked files before the command ran | Partial | Wipes your edits | Restores them |
| Recover files from the terminal across Claude, Codex, Antigravity, Cursor, Gemini, Copilot, or Cline | Tied to one agent UI | Manual | One command |
| Agent repeats the same failing shell command 4x in a row | Usually keeps retrying | No | Pauses after 4x in 120s |

If you commit constantly and approve every command manually, Git plus built-in `/rewind` already covers most of this. `tkr undo` matters most when you let agents run shell commands on dirty working trees or switch between multiple agents.

## Common commands

```bash
# List recorded snapshots in this repo (shows which agent ran each command)
tkr undo --list

# Show the exact line diff between the latest snapshot and your working tree
tkr undo --diff

# Preview which files reverting the latest step would restore or remove
tkr undo --dry-run

# Revert the latest agent step (saves a backup first so you can undo the undo)
tkr undo

# Revert to a specific step number or short ID from --list
tkr undo 2
tkr undo a1b2c3d4

# Restore a single file or an entire folder only
tkr undo --path src/auth.rs
tkr undo --path src/auth/

# Check snapshot count and guard status
tkr undo --status

# Test whether the command guard blocks a command
tkr undo --check "git push --force origin main"

# Delete stored undo refs older than 14 days (omit --days to clear all)
tkr undo --prune --days 14
```

## What snapshots cover

- Tracked file edits and deletions made by shell commands (`rm`, `mv`, `sed -i`, formatters, scripts, migrations).
- Untracked files not ignored by `.gitignore`.
- Skips read-only commands (`ls`, `rg`, `git status`, `git log`, etc.) so reads stay fast.
- Skips snapshots when any single untracked file exceeds 50 MB to prevent `.git/objects` bloat.
- Deduplicates unchanged trees (no duplicate snapshot commit).
- Auto-prunes refs older than 14 days at most once per day per repo.
- Refuses to overwrite your working tree during `tkr undo` if the `pre-undo` backup cannot be created.

## Retry loop breaker and opt-in command guard

In addition to snapshots, `tkr hook` includes two lightweight checks:

- **Retry breaker (on by default, disable with `TOKRIM_RETRY=0`):** pauses a non-trivial mutating command repeated verbatim 4 times within 120 seconds in the same session, so an agent stops burning tokens on a stuck loop.
- **Irreversible command guard (opt-in via `TOKRIM_GUARD=1`):** blocks a small set of actions when running in auto-approve/YOLO mode without a sandbox:
  - Catastrophic `rm -rf` targeting `/`, `/*`, `./*`, `../*`, `~`, `~/...`, `$HOME`, `..`, `.`, or `.git`.
  - `git push --force`, `-f`, or `+ref` (allows `--force-with-lease`).
  - Destructive SQL (`DROP TABLE`, `DROP DATABASE`, `DROP SCHEMA`, `TRUNCATE TABLE`) via `psql`, `mysql`, `mariadb`, `sqlite3`, `sqlcmd`, or `cockroach`.
  - `curl` / `wget` uploads referencing credential files (`.env`, `id_rsa`, `id_ed25519`, `.aws/credentials`, `.npmrc`, `*.pem`, `*.key`).
  - Filesystem format/overwrite commands (`mkfs*`, `dd ... of=/dev/...`, `chmod -R 777 /`) and fork bombs.

This guard is not meant to replace your agent's own permission prompts or sandbox. Quoted text like `git commit -m "avoid DROP TABLE"` or `echo "rm -rf ~"` is ignored and allowed, and normal repo deletions like `rm -rf src/` are allowed because `tkr undo` snapshots them first.

## Env controls

- `TOKRIM_UNDO=0` disables shadow Git snapshots.
- `TOKRIM_RETRY=0` disables the 4x repeated-command pause.
- `TOKRIM_GUARD=1` enables the opt-in irreversible-command guard in hooks.
- `--dry-run` previews changes without touching disk.
- Reverting a snapshot saves a `backup` snapshot first so running `tkr undo` again reverts the undo.

## Limitations

- Changes made to ignored files (`.gitignore`) or files outside the Git repo are not captured.

## Flags

| Flag | What it does |
| :--- | :--- |
| `[step\|id\|latest]` | Step number from `--list`, commit prefix, or `latest` |
| `-l`, `--list` | List recorded snapshots (including agent column) |
| `--diff` | Show line diff between target snapshot and working tree |
| `--path <path>` | Restore one file or folder from the target snapshot |
| `--dry-run` | Preview files that would be restored or removed |
| `--session <id>` | Filter snapshots to one agent session |
| `--all` | Show all snapshots instead of the latest 20 |
| `--prune` | Delete stored undo refs (pair with `--days <N>`) |
| `-d`, `--days <N>` | Age threshold for `--prune` |
| `--status` | Show snapshot count and guard status |
| `--check <cmd...>` | Test whether the command guard blocks a command |
| `--json` | Print JSON |
| `--no-color` | Disable ANSI colors |
