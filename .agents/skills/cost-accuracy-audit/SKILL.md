---
name: cost-accuracy-audit
description: >-
  Empirical audit workflow for verifying tokrim's real delivered savings,
  accuracy, next-action preservation, repeat-run cutting, and zero-turn-tax
  invariants before tuning filters or making public claims.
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

## 3. Verify Next-Action Preservation & Prompt-Only Baseline

- **CoACT NAP gate (`make nap`):** confirms `20/20` (100%) exact next-action preservation vs `raw` at `temperature=0.0`.
- **Unconstrained `raw` vs `prompt_only` vs `tkr` (`make prompt-eval RUNS=3 PARALLEL=1`):** tests 12 tasks (including 4 unseen holdouts) with zero pipe/redirect bans and 0 extra prompt tokens for `tkr`. Check cache-aware est. billed USD (5× output weight), median task USD, turn count, Wilcoxon `p`, and fact accuracy.

## 4. Diagnose Turn Regressions (`turns_delta > 0`)

Inspect any task where `tkr` took more turns than `raw` or `prompt_only`:
1. Alarming spill pointers (`-265 lines`) on clean passing runs triggering speculative `.raw` reads → use calm passing-lines pointers.
2. Missing decision-critical lines (`0 failed`, exit code, outlier JSON item, error line) → fix universally in the pipeline (never overfit a single command).
3. Repeated identical runs not collapsing → verify `TOKRIM_SESSION_ID` propagation and `src/dedup.rs` eligibility.
4. Small low-ROI outputs perturbed → verify the hook output floor (`TOKRIM_MIN_BYTES`) and confidence-tiered `PostToolUse` gate (`src/posthook.rs`).

## 5. Prompt-Cache Safety Check

- Keep `SLIM_RULE_BLOCK` and `CODE_MODE_BLOCK` in `src/init/rules.rs` 100% static (no timestamps, versions, or dynamic counters that break prompt-cache prefixes).
