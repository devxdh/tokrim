# Review, Pack, and Redact

Standalone commands that do not need `tkr init` or agent hooks.

---

## `tkr review`

Fast local diff check before committing or opening a PR. Flags leaked secrets, sensitive files (`.env`, keys), new dependencies, skipped or deleted tests, unsafe patterns, public API changes, swallowed errors, debug leftovers, and oversized diffs.

### Common commands

```bash
# Auto-pick input: stdin -> staged -> unstaged working tree
tkr review

# Review only staged changes
tkr review --staged

# Review the last commit (or last 3 combined)
tkr review --last
tkr review --last 3

# Review everything on your branch ahead of main
tkr review --branch

# Fail with exit code 1 on high or critical findings (useful in CI / pre-commit)
tkr review --branch --strict

# Review against a specific base ref or pipe any diff
tkr review --base origin/main
git show HEAD | tkr review
```

### Flags

| Flag | What it does |
| :--- | :--- |
| `--staged`, `--cached` | Review staged index changes |
| `--last [N]` | Review the last `N` commits combined (default: `1`) |
| `--branch` | Review commits ahead of the default branch (`origin/main`, `main`, `master`) |
| `--base <ref>` | Review `<ref>...HEAD` merge-base diff |
| `<ref-or-range>` | Explicit git diff target (for example `main...HEAD`) |
| `--strict` | Exit `1` on high or critical findings (same as `--fail-on high`) |
| `--fail-on <level>` | Exit `1` threshold: `critical`, `high`, `warn`, or `none` (default: `none`) |
| `--max-findings <N>` | Max findings per severity group (default: `20`, `0` = all) |
| `--json` | Print JSON |
| `--no-color` | Disable ANSI colors |

---

## `tkr pack`

Bundles code into one secret-redacted Markdown block that fits a token budget. Target files are included in full. Neighbor files shrink to symbol outlines so functions are never cut in half.

### Common commands

```bash
# Pack target file in full + neighbors outlined, within ~8k tokens, and copy
tkr pack src/auth.rs src --budget 8k --copy

# Only include Rust and TOML files, skip generated dirs
tkr pack src Cargo.toml --ext rs,toml --exclude fixtures --write bundle.md

# Keep neighbors in full while the budget allows
tkr pack src --budget 16k --full --copy

# Inspect metadata + packed Markdown as JSON
tkr pack src --budget 4k --json
```

### Flags

| Flag | What it does |
| :--- | :--- |
| `--budget`, `-b <size>` | Max size (`8k` = ~8k tokens, or raw byte count; default: `8k`) |
| `--full` | Include neighbor files in full while budget allows |
| `--ext <rs,ts,py>` | Only include files with these extensions |
| `--exclude <substr>` | Skip paths containing this substring (repeatable) |
| `--no-redact` | Turn off automatic secret redaction |
| `--copy`, `-c` | Copy bundle to the clipboard |
| `--write`, `-o <path>` | Write bundle to a file |
| `--json` | Print metadata and packed Markdown as JSON |

---

## `tkr redact`

Strips high-confidence secrets from stdin or files: API keys, GitHub/GitLab/Slack tokens, AWS/Google keys, PEM private keys, and `Authorization: Bearer` headers.

### Common commands

```bash
# Scrub a diff before pasting it somewhere
git diff | tkr redact

# Print redaction counts to stderr
git diff | tkr redact --stats

# Check a file in CI (exits 1 if any secret is found, prints nothing)
tkr redact config.log --check

# JSON summary (includes `text` unless --check is set)
cat output.txt | tkr redact --json
```

### Flags

| Flag | What it does |
| :--- | :--- |
| `--check` | Exit `1` if any secret is detected (suppresses text output) |
| `--stats` | Print redaction counts to `stderr` |
| `--json` | Print JSON summary |
