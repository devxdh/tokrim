---
name: release-check
description: Pre-PR and pre-release verification checklist for tokrim (formatting, clippy, unified offline tests, rustdoc, benchmark script tests, fail-closed report sync, installer syntax, and Conventional Commit PR title).
---

# Pre-PR / Pre-Release Check

Run this checklist before pushing or opening a PR:

1. **Core, test & report checks:**
   ```bash
   make check
   ```
   Runs `cargo fmt --all -- --config fn_params_layout=Tall --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` (unified `tests/offline/` + `live_integration_tests`), `make test-bench`, and fail-closed `make verify-reports`.
2. **Rustdoc warnings check:**
   ```bash
   RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked
   ```
3. **Installer & static Linux build checks (when `install.sh` or release workflow changes):**
   ```bash
   bash -n install.sh
   ```
   CI's `musl-smoke` job verifies `x86_64-unknown-linux-musl` produces a static binary with zero `libc.so` dependency.
4. **Self-audit & zero-growth replay checks:**
   ```bash
   make audit
   ./target/release/tkr discover --replay --days 7
   ```
   Verify `Outputs grown: 0` on replayed outputs, zero high-recall (`>= 20%`) warnings in `tkr doctor`, and zero dynamic strings in `SLIM_RULE_BLOCK` / `CODE_MODE_BLOCK`.
5. **Git hygiene:**
   - Never push directly to `main`.
   - Never commit `.env`, API keys, or local scratch notes.
   - Use a lowercase Conventional Commit PR title (`feat:`, `fix:`, `docs:`, `test:`, `chore:`, `ci:`, `refactor:`).
