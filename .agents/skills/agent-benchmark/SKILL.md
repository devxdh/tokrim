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

## Rules (Non-Negotiable)

1. **Test identical commands in 3 passes:** `raw` → `rtk` → `tkr`.
2. **Invoke both binaries explicitly:** Even if `rtk` or `tkr` is disabled in
   your agent's hooks, call the exact binary paths (`$(command -v rtk)`,
   `$(command -v tkr)`) and record both `--version` outputs.
3. **Measure `stdout + stderr` combined:** Compilers and test runners (`cargo`,
   `go`, `bun test`, `ninja`, `ctest`, `ruff`) write to `stderr`. Measuring
   `stdout` alone skews dual-stream comparisons.
4. **Reset stateful steps before each pass:** For example, run
   `ninja -C build -t clean` before every `ninja -C build` invocation so all
   three modes compile the exact same files with the exact same warnings.
5. **Check accuracy, not just byte size:** Define case-insensitive
   `expected_facts` for every command (error names, line/file references, test
   counts, captured `print()`/`console.log` text, URLs). Report dropped facts
   honestly.
6. **Zero fake mocks:** Run against real repositories (`tokrim` itself, local
   Docker daemon, public `gh`/`curl`/`wget` endpoints) or real fixture projects
   (see `scripts/bench/lab/`). Skip cloud CLIs (`aws`, `gcloud`, `az`) when no
   credentials exist and list them under **Excluded Tools**.
7. **Always report honest losses:** If `rtk` is smaller on a command while
   keeping the same facts, list it under **Where `rtk` Is Smaller**.

---

## Where to Save Output

Save both files under `reports/agents/`:

- **Report:** `reports/agents/<AGENT_MODEL>_TEST.md`
  (e.g. `GEMINI_HELIUM_TEST.md`, `CLAUDE_SONNET_TEST.md`, `CODEX_TEST.md`)
- **Chronological Log:** `reports/agents/<AGENT_MODEL>_LOG.md`
  (human-readable record of setup, every command executed, exit code, bytes,
  est. tokens, latency, missing facts, and output previews)

---

## Recommended Multi-Tool Workflow Coverage

Include as many of these as are installed locally:

- **Git:** `status`, `log -n 20`, `diff HEAD~3..HEAD`, `show HEAD`, `branch -a`
- **Rust (`cargo`):** `test --locked`, `clippy --all-targets --locked -- -D warnings`, `fmt --all -- --check`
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
