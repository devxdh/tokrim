# `tkr` User Docs

Plain guides for the user-facing `tokrim` (`tkr`) commands. Every command runs locally without an account or model calls.

## Pick the right command

| Goal | Command | Needs `tkr init`? |
| :--- | :--- | :--- |
| Find mistakes your agents repeat and audit `AGENTS.md` | `tkr learn .` | No |
| Revert agent shell changes (even `rm` or `sed -i`) | `tkr undo` | Yes (`tkr init --hook`) |
| Inspect why one session errored, looped, or ran long | `tkr autopsy -w --html --open` | No |
| Check a diff before committing or pushing | `tkr review --branch` | No |
| Bundle code for a web chat without leaking keys | `tkr pack src --budget 8k --copy` | No |
| Strip secrets from stdin or files | `git diff \| tkr redact --stats` | No |
| Browse or resume sessions across 10 coding agents | `tkr session list --no-tmp` | No |
| Switch agents mid-task with current git state | `tkr handoff --to codex --copy` | No |
| See where tokens, truncations, and retries go | `tkr xray --days 7` | No |
| Measure what `tkr` cuts on your repo or past logs | `tkr audit` / `tkr discover --replay` | No |
| Check lifetime compaction savings | `tkr stats` | Only after using `tkr` |
| Auto-compact noisy CLI output inside your agents | `tkr init --hook` | Yes (one time) |

## Guides

- [Learn and Autopsy](./learn-and-autopsy.md): `tkr learn`, `tkr autopsy`
- [Undo Agent Shell Changes](./undo.md): `tkr undo`, retry loop breaker, and fallback command guard
- [Review, Pack, and Redact](./review-pack-redact.md): `tkr review`, `tkr pack`, `tkr redact`
- [Sessions, Handoff, and Stats](./sessions-and-xray.md): `tkr session`, `tkr handoff`, `tkr xray`, `tkr discover`, `tkr audit`, `tkr stats`
- [Setup, Navigation, and Helpers](./setup-and-maintenance.md): `tkr init`, `tkr doctor`, `tkr completions`, `tkr update`, `tkr mcp`, `tkr outline`, `tkr map`, `tkr recall`, `tkr pipe`, `tkr filter`, `tkr trust`

Run `tkr` with no arguments for a short command cheat sheet, or `tkr <command> --help` for every flag.
