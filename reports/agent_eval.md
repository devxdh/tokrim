# Full AI Agent Benchmark (`raw` vs `rtk` vs `tkr`)

**Updated:** 2026-12-24  
**Model:** `gemini:gemini-3.1-flash-lite-preview` (Google AI Studio Gemini API, `temperature=0.0`)  
**Versions:** `tkr 1.19.0`, `rtk 1.4.0`  
**Size Limit Simulation:** outputs over `24,000` characters are cut off and saved to a temp file in all 3 modes (same as Claude Code and Antigravity).  
**Tasks Run:** 1 (0 skipped)  
**Back to:** [Full Benchmark Report](../REPORT.md) · [README](../README.md)

### Quick Summary

- **Total API tokens:** `tkr` used **2,280** tokens vs `raw` **15,166** (**85.0%** saved) and `rtk` **1,905** (**-19.7%** fewer than `rtk`).
- **Reliability:** `tkr` had **0 failed** and **1 repeated** commands, compared to `rtk`'s **0 failed** and **1 repeated** commands.
- **Accuracy:** expected facts matched — `raw` 2/2, `rtk` 1/2, `tkr` 2/2.

---

## 1. Overall Totals (Real Gemini API Tokens)

| Mode | Total API Tokens (vs `raw`) | Turns | Commands | Repeated | Failed | Cut-off Outputs | Lookup Calls (grep / read / recall) | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 15,166 (baseline) | 3 | 2 | 1 | 0 | 0 | 0 / 0 / 0 | 26,840 B (0.0%) | 2/2 |
| `rtk` | 1,905 (**87.4%**) | 3 | 2 | 1 | 0 | 0 | 0 / 0 / 0 | 106 B (99.6%) | 1/2 |
| `tkr` | 2,280 (**85.0%**) | 3 | 2 | 1 | 0 | 0 | 0 / 0 / 0 | 356 B (98.7%) | 2/2 |

---

## 2. What Happened in Each Mode

- **`raw`:** clean run with no errors, cut-off outputs, or extra lookups.
- **`rtk`:** clean run with no errors, cut-off outputs, or extra lookups.
- **`tkr`:** clean run with no errors, cut-off outputs, or extra lookups.

---

## 3. Task-by-Task Results

### Repeat-Run Session Dedup Loop (`cargo test --locked` twice) (`dedup_repeat_loop`)

| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` | 15,166 (baseline) | 3 | 2 (1 / 0) | 0 | 0 / 0 / 0 | 26,840 B / 26,840 B (**0.0%**) | 2/2 |
| `rtk` | 1,905 (87.4%) | 3 | 2 (1 / 0) | 0 | 0 / 0 / 0 | 106 B / 26,684 B (**99.6%**) | 1/2 |
| `tkr` | 2,280 (85.0%) | 3 | 2 (1 / 0) | 0 | 0 / 0 / 0 | 356 B / 26,684 B (**98.7%**) | 2/2 |

<details><summary>Command-by-command trace</summary>

**`raw` shell calls:**
- `cargo test --locked`: 13,342 B -> 13,342 B
- `cargo test --locked`: 13,498 B -> 13,498 B _(REPEATED)_

**`rtk` shell calls:**
- `cargo test --locked`: 13,342 B -> 53 B
- `cargo test --locked`: 13,342 B -> 53 B _(REPEATED)_
- Missing expected facts: 0 failed

**`tkr` shell calls:**
- `cargo test --locked`: 13,342 B -> 270 B
- `cargo test --locked`: 13,342 B -> 86 B _(REPEATED)_

</details>


---

## 5. Reproduce This Evaluation

Anyone can run this exact 25-command benchmark using their own API key (Gemini, OpenAI / OpenRouter / Ollama, or Anthropic):

```bash
cargo build --release --locked

# Google AI Studio (Gemini)
export GEMINI_API_KEY="..."
python3 scripts/bench/agent_eval.py --provider gemini --model gemini-3.1-flash-lite-preview

# OpenAI / OpenRouter / Local Ollama (OpenAI-compatible)
export OPENAI_API_KEY="..."
python3 scripts/bench/agent_eval.py --provider openai --model gpt-4o-mini

# Anthropic (Claude)
export ANTHROPIC_API_KEY="..."
python3 scripts/bench/agent_eval.py --provider anthropic --model claude-3-5-haiku-latest
```

Optional flags: `--base-url <url>`, `--tool <gh|glab|kubectl|docker|curl_wget>`, `--only <task_id,...>`, `--resume`, `--tkr-bin <path>`, `--rtk-bin <path>`, `--report <path>`.
