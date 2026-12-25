---
name: agent-benchmark
description: >-
  Workflow and report template for running an honest, end-to-end 3-pass
  comparison (`raw` vs latest `rtk` vs latest `tkr`) directly with your own AI
  agent or local shell across real multi-tool dev workflows. Outputs
  `reports/agents/<AGENT>_TEST.md` and `reports/agents/<AGENT>_LOG.md`.
---

# Real End-to-End Agent Benchmark (`raw` vs `rtk` vs `tkr`)

Use this skill whenever benchmarking the latest installed `rtk` and `tkr`
against `raw` bare commands inside a real developer workflow (Antigravity /
Gemini, Claude Code, Codex, Cursor, OpenCode, etc.).

---

## Three Benchmark Modes (Keep Them Separate)

- **Mode A — Automated Unconstrained Eval (`make prompt-eval`):** Compares `raw` vs steelmanned `prompt_only` vs `tkr` across 12 tasks (zero pipe/redirect bans, 0 extra prompt tokens for `tkr`), reporting cache-aware est. USD, median task USD, turns, and Wilcoxon `p` in `reports/prompt_vs_tkr.md`.
- **Mode B — Multi-Turn API Token Eval (`make eval`):** Runs `scripts/bench/agent_eval.py` (`raw` vs `rtk` vs `tkr`) against real LLM APIs and records exact provider `usageMetadata` tokens, turns, retries, and `Output Cut`.
- **Mode C — Interactive Host 3-Pass Benchmark (this guide):** Runs `raw` vs `rtk` vs `tkr` directly inside Antigravity / Claude Code / Codex / Cursor / OpenCode. Measures exact `stdout + stderr` byte cuts, estimated tokens (`bytes / 4`), fact recall, and how each model reads/recovers from compacted output. Never present `bytes / 4` estimates as provider API billing tokens.

---

## Rules (Non-Negotiable)

1. **Test identical commands in 3 passes:** `raw` → `rtk` → `tkr`.
2. **Prevent hook interference on `raw` / `rtk`:** If `tkr`'s auto-rewrite hook is active, prefix `raw` commands with `TOKRIM_BYPASS=1` (or invoke the bare binary directly) so the hook never silently wraps the `raw` pass.
3. **Invoke both binaries explicitly:** Even if `rtk` or `tkr` is disabled in
   your agent's hooks, call the exact binary paths (`$(command -v rtk)`,
   `$(command -v tkr)`) and record both `--version` outputs.
4. **Measure `stdout + stderr` combined:** Compilers and test runners (`cargo`,
   `go`, `bun test`, `ninja`, `ctest`, `ruff`) write to `stderr`. Measuring
   `stdout` alone skews dual-stream comparisons.
5. **Reset stateful steps before each pass:** For example, run
   `ninja -C build -t clean` before every `ninja -C build` invocation so all
   three modes compile the exact same files with the exact same warnings.
6. **Check accuracy, not just byte size:** Define case-insensitive
   `expected_facts` for every command (error names, line/file references, test
   counts such as `0 failed`, captured `print()`/`console.log` text, URLs). Report
   dropped facts honestly.
7. **Zero fake mocks:** Run against real repositories (`tokrim` itself, local
   Docker daemon, public `gh`/`curl`/`wget` endpoints) or real fixture projects
   (see `scripts/bench/lab/`). Skip cloud CLIs (`aws`, `gcloud`, `az`) when no
   credentials exist and list them under **Excluded Tools**.
8. **Always report honest losses:** If `rtk` is smaller on a command while
   keeping the same facts, list it under **Where `rtk` Is Smaller**.
9. **Separate output cut from billed cost:** Never present `bytes / 4` or raw
   command output cuts as API invoice savings. Report **Command Output Cut**,
   **Delivered Savings (24 KB harness cap)**, and **Paired Median Billed USD**
   separately (with Wilcoxon signed-rank `p` and exact sign test `p` for quality).
10. **Treat turn count as a primary KPI:** Flag any task where `tkr` takes more
    turns than `raw` (`turns_delta > 0`) as a regression to fix, even if output
    cut is >80% (extra turns re-read cached history and erase small trims).
11. **Track `>24 KB` truncation rescues and mixed workloads:** Count how many
    harness cut-offs `tkr` prevented, and include mixed coding tasks
    (`Read`/`Grep`/`python3` + shell) alongside shell-heavy workflows.

---

## Where to Save Output

Save both files under `reports/agents/` using **`<HOST>_<MODEL>`** naming so hosted model runs are never confused with native CLIs (e.g. `AGY_CLAUDE_SONNET_TEST.md`, `AGY_GEMINI_HELIUM_TEST.md`, `CLAUDE_CODE_TEST.md`, `CODEX_CLI_TEST.md`):

- **Report:** `reports/agents/<HOST>_<MODEL>_TEST.md`
- **Chronological Log:** `reports/agents/<HOST>_<MODEL>_LOG.md`
  (human-readable record of setup, every command executed, exit code, bytes,
  est. tokens, latency, missing facts, recovery calls, and output previews)

---

## Recommended Multi-Tool Workflow Coverage

Include as many of these as are installed locally:

- **Git:** `status`, `log -n 20`, `diff HEAD~3..HEAD`, `show HEAD`, `branch -a`
- **Search & Filesystem (`fs`):** `rg -n`, `grep -rn`, `find`, `ls -la`, `tree -L 2`
- **Rust (`cargo`):** `test --locked`, `clippy --all-targets --locked -- -D warnings`, `fmt --all -- --check`
- **Session Dedup (`dedup`):** run `cargo test --locked` twice with a unique `TOKRIM_SESSION_ID` set to verify repeat-run collapsing
- **`.raw` Recovery (`recall`):** inspect a spilled `.raw` file with `grep`/`read` (not re-running the command) to verify hidden middle lines are recovered accurately
- **Go (`go`):** `test -v` (pass & fail), `test ./...`, `vet`, `build` (with error)
- **Python:** `pytest -v` (pass & fail with captured `print()`), `ruff check`, `ruff format --check`, `mypy`, `pip list`
- **JS/TS:** `node --test` (pass & fail), `bun test` (pass & fail), `npx tsc --noEmit`, `npx eslint`, `npx @biomejs/biome check`, `npx prettier --check`, `npm test`, `npx vite build`
- **C/C++:** clean `ninja -C build`, `ctest --output-on-failure`, `ctest -V`
- **Docker:** `info`, `info --format json`, `images`, `network ls`
- **GitHub (`gh`):** `pr list`, `api repos/<owner>/<repo>`, `issue view`, `release view`
- **Web (`curl` / `wget`):** HTML docs page + JSON API endpoint

---

## Report Template (`reports/agents/<AGENT_MODEL>_TEST.md`)

```markdown
# Real Workflow Comparison: `raw` vs `rtk <ver>` vs `tkr <ver>` (<Agent / Model>)

**Date:** YYYY-MM-DD  
**Environment:** OS / arch · `<rtk version>` · `<tkr version>`  
**Workflow:** N identical real-world commands across M tool groups  
**Execution log:** [`<AGENT_MODEL>_LOG.md`](./<AGENT_MODEL>_LOG.md)

---

## At a Glance

| Mode | Combined Output (`stdout+stderr`) | Est. Tokens (`~B/4`) | Cut vs `raw` | Fact Recall | Exit-Code Mismatches | Total Time |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | X B | ~X tok | 0.0% | X/Y | 0 | Xs |
| `rtk <ver>` | X B | ~X tok | **X%** | X/Y | X | Xs |
| **`tkr <ver>`** | **X B** | **~X tok** | **X%** | **X/Y** | **0** | **Xs** |

Key takeaways (3–4 short bullets: total cut, head-to-head wins/losses/ties, facts dropped by either tool, and standout wins).

---

## Savings by Tool Group

| Tool Group | Cmds | Raw | `rtk <ver>` (Cut) | **`tkr <ver>` (Cut)** | Fact Recall (`raw` / `rtk` / `tkr`) |
| :--- | ---: | ---: | ---: | ---: | :---: |
| `git` | 5 | ... | ... | ... | ... |

---

## Full Command-by-Command Results

| Step | Command | Raw | `rtk` | **`tkr`** | Cut (`rtk` / **`tkr`**) | Facts (`raw`/`rtk`/`tkr`) | Winner |
| :--- | :--- | ---: | ---: | ---: | :---: | :---: | :---: |
| ... | ... | ... | ... | ... | ... | ... | ... |

---

## Honest Trade-Offs

### Where `tkr` Leads Decisively
- ...

### Where `rtk` Is Smaller
- ...

### Actionable Next Optimizations for `tkr`
1. ...

---

## Excluded Tools
- List any skipped tools (e.g. missing binary or cloud credentials).
```
