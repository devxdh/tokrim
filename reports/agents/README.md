# Live Agent Benchmark Reports (`raw` vs `tkr`, optional `rtk`)

Reproducible paired benchmarks executed by contributors and AI coding agents following [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md).

## Paired Live Session Reports (Mode A)

| Agent / Model | Versions | Scope | Post-Tool Fresh Input | Est. USD Delta (Gem / S5.6) | Turns (`raw` → `tkr`) | Pass (`raw` / `tkr`) | Report |
| :--- | :--- | :--- | ---: | :---: | :---: | :---: | :--- |
| **Antigravity (`agy 1.6.4`) · Gemini Neon (High)** | `tkr 1.32.1` | 6 tasks × `k=3` (36 live runs: 3 Shell-Heavy, 3 Mixed) | **-30.3%** (`p=0.142`) | **-13.3%** / **-10.9%** (Shell-Heavy: **-25.1%** / **-20.7%**; Mixed: `-1.6%` / `-1.2%`) | 16 → **14** | 18/18 · **18/18** | [AGY_GEMINI_NEON_HIGH_TEST.md](./AGY_GEMINI_NEON_HIGH_TEST.md) · [log](./AGY_GEMINI_NEON_HIGH_LOG.md) |
| **Antigravity (`agy 1.6.4`) · Gemini Neon (Low)** | `tkr 1.33.0` | 6 tasks × `k=3` (36 live runs: 3 Shell-Heavy, 3 Mixed) | **-16.4%** (Shell-Heavy: **-34.0%**; Mixed: `-1.3%`) | **-3.4%** / **-3.6%** (Shell-Heavy: **-7.1%** / **-7.2%**; Mixed: `-0.2%` / `-0.3%`) | 14 → **14** | 18/18 · **18/18** | [AGY_GEMINI_NEON_LOW_TEST.md](./AGY_GEMINI_NEON_LOW_TEST.md) · [log](./AGY_GEMINI_NEON_LOW_LOG.md) |

## Legacy Command Byte-Cut Matrix (Mode C)

| Agent / Run | Versions | Commands | `rtk` Cut | **`tkr` Cut** | Fact Recall (`raw` / `rtk` / **`tkr`**) | Report |
| :--- | :--- | ---: | ---: | ---: | :---: | :--- |
| **Antigravity · Claude Opus 5.5** | `rtk 1.4.0` · `tkr 1.22.0` | 37 | 58.5% | **87.8%** | 58/67 · 51/67 · **51/67** | [AGY_CLAUDE_OPUS_TEST.md](./AGY_CLAUDE_OPUS_TEST.md) · [log](./AGY_CLAUDE_OPUS_LOG.md) |

To contribute a run from Claude Code, Codex, Cursor, OpenCode, or another agent, follow the [`agent-benchmark`](../../.agents/skills/agent-benchmark/SKILL.md) skill and add your `<HOST>_<MODEL>_TEST.md` + `<HOST>_<MODEL>_LOG.md` here.
