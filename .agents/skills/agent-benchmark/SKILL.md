---
name: agent-benchmark
description: >-
  Workflow and report template for running honest, paired A/B benchmarks
  (`raw` vs `tkr`, optional `rtk`) inside real AI coding agents (Claude Code,
  Codex, Antigravity, Cursor, OpenCode) or via API evals. Outputs
  `reports/agents/<HOST>_<MODEL>_TEST.md` and `reports/agents/<HOST>_<MODEL>_LOG.md`.
---

# Real-World Agent Benchmark (`raw` vs `tkr`, optional `rtk`)

Use this skill whenever benchmarking `tokrim` (`tkr`) against bare commands
(`raw`) — and optionally `rtk` — inside a real coding agent (Claude Code, Codex,
Antigravity, Cursor, OpenCode) or via the API eval scripts.

**Core principle:** Measure the **paired session bill, turns, and task
outcome**, never just `tkr`'s own command-output diff. A tool's output cut is a
claim about its counterfactual — not about what the user actually pays.

---

## Three Benchmark Modes (Keep Them Separate)

- **Mode A — Live Harness Paired A/B (preferred, this guide):** Runs the same
  real coding tasks in stock CLI (`raw`) vs `tkr` as shipped (`tkr init
  --claude`, `--codex`, `--agy`, etc.), plus optional `rtk`. Records real
  provider `usage` (`input`, `cache_read`, `cache_creation`, `output` tokens),
  billed USD, turn count, pass/fail, and proof the hook fired.
- **Mode B — Automated API Evals (`scripts/bench/`):**
  - `prompt_baseline_eval.py`: unconstrained `raw` vs steelmanned `prompt_only`
    vs `tkr` (12 tasks, supports `--task`, `--resume`, and `--out-dir`).
  - `agent_eval.py`: 3-way `raw` vs `rtk` vs `tkr` (requires `rtk` installed).
- **Mode C — Single-Command Byte-Cut Matrix (optional diagnostic appendix):**
  Runs identical shell commands across `raw` → `rtk` → `tkr`, measuring combined
  `stdout + stderr` bytes, `~bytes / 4` estimates, and fact recall. Never
  present `bytes / 4` estimates as provider API billing tokens.

---

## The Staged Ladder (Follow in Order)

Do not jump straight into a large paid run. Move up the ladder one step at a
time so wiring bugs and low-ceiling setups are caught cheaply:

1. **Step 0 — Free transcript replay ($0):**
   If local transcripts exist, run `tkr discover --replay` first. It measures
   what share of real session tool calls/bytes `tkr` can even touch (built-in
   `Read`/`Grep`/`Edit` bypass shell hooks) and checks `Outputs grown: 0`.
2. **Step 1 — 1-task wiring check:**
   Run one small task in both arms to confirm `raw` is completely unhooked and
   `tkr` actually fired in the `tkr` arm. Check the CLI version, model ID,
   effort level, and JSON output fields before spending more.
3. **Step 2 — Small paired run at `k=3` (minimum credible signal):**
   Run **4–8 paired tasks** mixing **shell-heavy** and **mixed coding** tasks
   (see buckets below), ideally **3 attempts per task per arm (`k=3`)**.
   Single-run (`k=1`) comparisons swing wildly — same-arm variance alone can be
   ±20% or more, so treat `k=1` only as a smoke check.
4. **Step 3 — Larger sweep or second effort level (optional):**
   Only if budget/limits allow, expand the task set or repeat at a second
   reasoning effort (e.g. `low` vs `high`), because turn-tax behavior can
   change across effort levels.

---

## Rules (Non-Negotiable)

1. **Pair every arm inside each task:** Run `raw`, `tkr` (and optional `rtk`)
   for a given task under the **same** pinned CLI version, model, effort level,
   and clean repo state (e.g. fresh worktree or reset between runs). Never split
   arms across different people, days, or model versions.
2. **Prevent hook interference on `raw` (and `rtk`):** Disable `tkr` hooks (or
   run in an isolated config / `TOKRIM_BYPASS=1` for Mode C commands) so `raw`
   is genuinely stock out-of-the-box behavior.
3. **Prove adoption per trial (don't assume it):** For every `tkr` trial,
   record concrete evidence that the hook/plugin actually ran (hook rewrite
   count, `stats.tsv` entries, or `.raw` spill paths) so we never confuse
   *"`tkr` saved nothing"* with *"`tkr` never fired"*.
   - **Codex note:** if using a repo-local `.codex/hooks.json`, Codex skips it
     unless the folder is trusted or `--dangerously-bypass-hook-trust` is set.
4. **Separate shell-heavy vs mixed coding tasks:** Tag every task as either
   **Shell-Heavy** (`git`, `gh`, `cargo`, `pytest`, `curl`, CI logs) or
   **Mixed Coding** (built-in `Read`/`Grep`/`Edit` + scripts + targeted shell).
   Never extrapolate shell-heavy cuts to an entire coding session's bill.
5. **Measure real usage, cache tokens, and turns:** Record `input_tokens`,
   `cache_read_tokens`, `cache_creation_tokens`, `output_tokens` (and thinking
   tokens if reported), billed USD, and **model turn count**. Flag any task
   where `tkr` takes more turns than `raw` (`turns_delta > 0`) as a regression
   to investigate — extra turns re-read cached history and erase small trims.
6. **Handle errored, capped, and incompatible trials honestly:**
   - If you're on a direct **Claude API key**, you can pass the same generous
     `--max-budget-usd` ceiling in both arms (`claude -p ... --output-format json`)
     so a stuck loop can't run up your bill.
   - Exclude any task pair where either arm crashed at setup, errored out, or
     hit `--max-budget-usd` from the paired median **and** disclose it clearly
     under **Excluded / Errored Trials** (never silently drop failures).
7. **Use paired, outlier-resistant statistics:**
   - Report **per-task paired medians** (not raw summed totals, which a single
     long-context outlier can flip).
   - When `n` is large enough (typically `n >= 6`), report Wilcoxon signed-rank
     `p` for paired cost/token deltas and an exact two-tailed sign test `p` for
     pass/fail non-ties (wins / losses / ties).
8. **Track `>24 KB` truncation rescues and `.raw` recoveries:** Count how many
   harness output cut-offs `tkr` avoided, and how many times the model had to
   read/grep a `.raw` file (or re-run a command) because a detail was missing.
9. **Turn findings into fixes:** Always include a **Shortcomings & Actionable
   Fixes for `tkr`** section. Ties, losses, broken rewrites, and extra turns
   are the most valuable output of a benchmark — we use them directly to fix
   `tkr`.
10. **Mode C hygiene (when running the optional command matrix):** Measure
    combined `stdout + stderr`, reset stateful builds (e.g. `ninja -t clean`),
    invoke exact binary paths and log `--version`, check case-insensitive
    `expected_facts`, and never fake mocks.

---

## Where to Save Output

Save both files under `reports/agents/` using **`<HOST>_<MODEL>`** naming (e.g.
`CLAUDE_CODE_SONNET_5_6_TEST.md`, `CODEX_GPT_6_2_SOL_TEST.md`,
`AGY_GEMINI_NEON_HIGH_TEST.md`):

- **Report:** `reports/agents/<HOST>_<MODEL>_TEST.md`
- **Chronological Log:** `reports/agents/<HOST>_<MODEL>_LOG.md`
  (setup, exact versions, hook-fire proof, per-trial usage/turns/exit/pass-fail,
  missing facts, `.raw` recalls, errored/capped runs, and any command traces)

If you prefer not to open a PR, you can also attach or paste the results on
the tracking issue and a maintainer will format them.

---

## Report Template (`reports/agents/<HOST>_<MODEL>_TEST.md`)

```markdown
# Paired Benchmark: `raw` vs `tkr <ver>` [vs `rtk <ver>`] (<Host> / <Model>)

**Date:** YYYY-MM-DD
**Contributor:** @handle (optional)
**Environment:** OS / arch · `<host cli version>` · `<model ID>` · `<effort>` · `tkr <ver>` [· `rtk <ver>`]
**Methodology:** [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md)
**Execution log:** [`<HOST>_<MODEL>_LOG.md`](./<HOST>_<MODEL>_LOG.md)

---

## Step 0: Transcript Replay (`tkr discover --replay`)

- Transcripts scanned / eligible tool share / `Outputs grown`: ... *(or "skipped — no local transcripts")*

---

## Paired Live Session Results (`k=N` per task)

### Summary (Paired Medians)

| Mode | Clean Pairs | Turns (median Δ) | Uncached Input | Cache Write | Cache Read | Output (Think) | Billed / Est. USD | Truncations | Hook Fires | Pass / Fail |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :---: |
| `raw` | N | X | X | X | X | X | $X | X | 0 | X/N |
| **`tkr <ver>`** | **N** | **X (Δ)** | **X** | **X** | **X** | **X** | **$X (Δ%)** | **X** | **X** | **X/N** |

*(When `n >= 6`, add Wilcoxon `p` for paired cost/tokens and exact sign test `p` for quality wins/losses/ties.)*

### Breakdown by Workload Bucket

| Bucket | Tasks | `raw` USD | **`tkr` USD (Δ%)** | Turns (`raw` → `tkr`) | Pass (`raw` → `tkr`) |
| :--- | ---: | ---: | ---: | :---: | :---: |
| Shell-Heavy | ... | ... | ... | ... | ... |
| Mixed Coding | ... | ... | ... | ... | ... |

### Per-Task Results

| Task | Bucket | Mode | Turns | Input | Cache W / R | Output | USD | Truncations | Hook Fires | `.raw` Recalls | Pass? |
| :--- | :--- | :--- | ---: | ---: | :---: | ---: | ---: | ---: | ---: | ---: | :---: |
| ... | ... | `raw` / `tkr` | ... | ... | ... | ... | ... | ... | ... | ... | ... |

---

## Honest Takeaways

### Where `tkr` Helped
- ...

### Where `raw` (or `rtk`) Tied or Won
- ...

### Shortcomings & Actionable Fixes for `tkr`
1. ...

---

## Excluded / Errored / Capped Trials
- List any tasks excluded because either arm failed setup, hit `--max-budget-usd`, or lacked required tools/credentials (and why).

---

## Optional Appendix: Single-Command Output Matrix (Mode C)

*(Only include if run; note that `~bytes / 4` are output estimates, not API billing tokens.)*

| Tool Group | Cmds | Raw (`stdout+stderr`) | `rtk` (Cut) | **`tkr` (Cut)** | Fact Recall (`raw` / `rtk` / `tkr`) |
| :--- | ---: | ---: | ---: | ---: | :---: |
| ... | ... | ... | ... | ... | ... |
```
