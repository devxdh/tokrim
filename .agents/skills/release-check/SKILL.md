---
name: release-check
description: Pre-PR and pre-release verification checklist for tokrim (formatting, clippy, offline tests, benchmark script tests, report sync check, installer syntax, and Conventional Commit PR title).
---

# Pre-PR / Pre-Release Check

Run this checklist before pushing or opening a PR:

1. **Core & script checks:**
   ```bash
   make check
   ```
   Runs `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test --locked`, `make test-bench`, and `make verify-reports`.
2. **Installer syntax (if `install.sh` changed):**
   ```bash
   bash -n install.sh
   ```
3. **Self-audit & zero-growth replay checks:**
   ```bash
   make audit
   ./target/release/tkr discover --replay --days 7
   ```
   Verify `Outputs grown: 0` on replayed outputs, zero high-recall (`>= 20%`) warnings in `tkr doctor`, and zero dynamic strings in `SLIM_RULE_BLOCK` / `CODE_MODE_BLOCK` (prompt-cache stability).
4. **Git hygiene:**
   - Never push directly to `main`.
   - Never commit `.env` or API keys.
   - Use a lowercase Conventional Commit PR title (`feat:`, `fix:`, `docs:`, `test:`, `chore:`, `ci:`, `refactor:`).
