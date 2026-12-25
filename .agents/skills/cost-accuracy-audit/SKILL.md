---
name: cost-accuracy-audit
description: >-
  Zero-cost empirical audit workflow for verifying tokrim's real delivered savings,
  accuracy, repeat-run cutting, and zero-turn-tax invariants against local Claude Code
  and Antigravity transcripts before tuning filters or making public claims.
---

# Cost, Accuracy & Zero-Turn-Tax Audit

Use this workflow before changing compaction thresholds, adding aggressive filters, or publishing benchmark claims.

## 1. Measure the Honest $0 Ceiling on Real Sessions

```bash
cargo build --release --locked
./target/release/tkr discover --replay --days 30
```

Check four numbers:
1. **Surface breakdown:** how much of real work is covered by Bash `PreToolUse` + `PostToolUse` (`Bash`, `MCP`, `WebFetch`) vs untouchable `Read`/`Edit`/`Grep`.
2. **Delivered savings (24 KB cap):** never count raw savings above 24 KB per command that a harness would have truncated anyway.
3. **`>24 KB` truncations avoided:** every prevented truncation avoids 1–3 follow-up `grep`/`read` turns.
4. **Outputs grown (`grew_count`):** must be **`0`**. Any growth is a bug.

## 2. Check Local Accuracy & Recall Health

```bash
./target/release/tkr stats
./target/release/tkr doctor
```

- Compare raw savings vs `Delivered*` (24 KB cap).
- If any tool shows a **high `.raw` recall rate (`>= 20%` across `>= 5` spills)**, **loosen** its filter rather than tightening it—agents are re-reading dropped details and paying extra-turn cache tolls.

## 3. Diagnose Turn Regressions (`turns_delta > 0`)

When running `make eval PARALLEL=1`:
- Inspect any task where `tkr` took more turns than `raw`.
- Common culprits:
  1. Alarming spill pointers (`-265 lines`) on clean passing runs triggering speculative `.raw` reads → use calm passing-lines pointers.
  2. Missing required summary facts (`0 failed`, exit code, error line) → keep decision-critical lines verbatim.
  3. Repeated identical runs not collapsing → verify `TOKRIM_SESSION_ID` propagation and `src/dedup.rs` eligibility.

## 4. Prompt-Cache Safety Check

- Never mutate historical messages.
- Keep `SLIM_RULE_BLOCK` and `CODE_MODE_BLOCK` 100% static (zero timestamps, counters, or version numbers) so system-prompt caches stay byte-identical across turns.
