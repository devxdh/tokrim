# Undo and Safety Seatbelt (`tkr undo`)

Once `tkr init --hook` is installed, `tkr` saves a shadow Git snapshot before mutating agent shell commands and blocks irreversible disasters.

Snapshots live under hidden `refs/tkr/undo/<session>` commits inside Git's own object store. They never touch `git log`, `git branch`, `git stash`, or `.git/index`.

## Common commands

```bash
# List recorded snapshots in this repo
tkr undo --list

# Preview what reverting the latest step would restore or remove
tkr undo --dry-run

# Revert the latest agent step (creates a backup first so you can undo the undo)
tkr undo

# Revert to a specific step number or short ID from --list
tkr undo 2
tkr undo a1b2c3d4

# Restore a single file only
tkr undo --file src/auth.rs

# Check snapshot count and guard status
tkr undo --status

# Test whether the command guard blocks a command
tkr undo --check "git push --force origin main"

# Delete stored undo refs older than 14 days (omit --days to clear all)
tkr undo --prune --days 14
```

## What snapshots cover

- Tracked file edits and deletions (including changes made by shell commands like `rm`, `mv`, `sed -i`, scripts, and formatters that `/rewind` misses).
- Untracked files not ignored by `.gitignore`.
- Skips read-only commands (`ls`, `rg`, `git status`, `git log`, etc.) so reads stay fast.
- Skips snapshots when any single untracked file is larger than 50 MB to prevent `.git/objects` bloat.
- Unchanged trees are deduplicated (no duplicate snapshot commit).

## What the guard blocks

Only irreversible actions:

- Catastrophic `rm -rf` targeting `/`, `/*`, `./*`, `../*`, `~`, `~/...`, `$HOME`, `..`, `.`, or `.git`.
- `git push --force`, `-f`, or `+ref` (suggests `--force-with-lease`, which is allowed).
- Destructive SQL (`DROP TABLE`, `DROP DATABASE`, `DROP SCHEMA`, `TRUNCATE TABLE`) via `psql`, `mysql`, `mariadb`, `sqlite3`, `sqlcmd`, or `cockroach`.
- `curl` / `wget` uploads referencing credential files (`.env`, `id_rsa`, `id_ed25519`, `.aws/credentials`, `.npmrc`, `*.pem`, `*.key`).
- Filesystem format/overwrite commands (`mkfs*`, `dd ... of=/dev/...`, `chmod -R 777 /`) and fork bombs.
- **Retry breaker:** pauses a non-trivial command repeated verbatim 4 times within 120 seconds in the same session.

Quoted text like `git commit -m "avoid DROP TABLE"` or `echo "rm -rf ~"` is ignored and allowed.

## Opt-outs

- `TOKRIM_UNDO=0` disables shadow Git snapshots.
- `TOKRIM_GUARD=0` disables command blocks and the retry breaker.
- `--dry-run` on `tkr undo` previews changes without touching disk.
- Reverting a snapshot saves a `backup` snapshot first so running `tkr undo` again reverts the undo.

## Flags

| Flag | What it does |
| :--- | :--- |
| `[step\|id\|latest]` | Step number from `--list`, commit prefix, or `latest` |
| `-l`, `--list` | List recorded snapshots |
| `--file <path>` | Restore only one file from the target snapshot |
| `--dry-run` | Preview files that would be restored or removed |
| `--session <id>` | Filter snapshots to one agent session |
| `--all` | Show all snapshots instead of the latest 20 |
| `--prune` | Delete stored undo refs (pair with `--days <N>`) |
| `-d`, `--days <N>` | Age threshold for `--prune` |
| `--status` | Show snapshot count and guard status |
| `--check <cmd...>` | Test whether the command guard blocks a command |
| `--json` | Print JSON |
| `--no-color` | Disable ANSI colors |
