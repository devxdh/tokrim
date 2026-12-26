# Live Agent Benchmark Reports (`raw` vs `tkr`, optional `rtk`)

Reproducible paired benchmarks executed by contributors and AI coding agents following [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md).

## Paired Live Session Reports (Mode A)

| Agent / Model | Versions | Scope | Post-Tool Fresh Input | Est. USD Delta (Gem / S5.6) | Turns (`raw` → `tkr`) | Pass (`raw` / `tkr`) | Report |
| :--- | :--- | :--- | ---: | :---: | :---: | :---: | :--- |
| **Antigravity (`agy 1.6.4`) · Gemini Neon (High)** | `tkr 1.31.2` | 6 tasks × `k=3` (36 live runs: 3 Shell-Heavy, 3 Mixed) | **-29.7%** (`p=0.036`) | **-12.5%** / **-10.2%** (Shell-Heavy: **-24.3%** / **-20.2%**; Mixed: `-0.7%` / `-0.2%`) | 16 → **14** | 18/18 · **18/18** | [AGY_GEMINI_NEON_HIGH_TEST.md](./AGY_GEMINI_NEON_HIGH_TEST.md) · [log](./AGY_GEMINI_NEON_HIGH_LOG.md) |
| **Antigravity (`agy 1.6.4`) · Gemini Neon (Low)** | `tkr 1.31.2+dev (8935fc2)` | 6 tasks × `k=3` (36 live runs: 3 Shell-Heavy, 3 Mixed) | **-24.4%** (`p=0.834`) | **-4.0%** / **-4.7%** (Shell-Heavy: **-9.8%** / **-10.8%**; Mixed: `+1.3%` / `+1.2%`) | 14 → **14** | 18/18 · **18/18** | [AGY_GEMINI_NEON_LOW_TEST.md](./AGY_GEMINI_NEON_LOW_TEST.md) · [log](./AGY_GEMINI_NEON_LOW_LOG.md) |

## Legacy Command Byte-Cut Matrix (Mode C)

| Agent / Run | Versions | Commands | `rtk` Cut | **`tkr` Cut** | Fact Recall (`raw` / `rtk` / **`tkr`**) | Report |
| :--- | :--- | ---: | ---: | ---: | :---: | :--- |
| **Antigravity · Claude Opus 5.5** | `rtk 1.4.0` · `tkr 1.22.0` | 37 | 58.5% | **87.8%** | 58/67 · 51/67 · **51/67** | [AGY_CLAUDE_OPUS_TEST.md](./AGY_CLAUDE_OPUS_TEST.md) · [log](./AGY_CLAUDE_OPUS_LOG.md) |

To contribute a run from Claude Code, Codex, Cursor, OpenCode, or another agent, follow the [`agent-benchmark`](../../.agents/skills/agent-benchmark/SKILL.md) skill and add your `<HOST>_<MODEL>_TEST.md` + `<HOST>_<MODEL>_LOG.md` here.
