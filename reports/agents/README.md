# Agent Head-to-Head Reports (`raw` vs `rtk` vs `tkr`)

Real, reproducible 3-pass workflow benchmarks executed by contributors and AI coding agents following [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md).

| Agent / Run | Versions | Commands | `rtk` Cut | **`tkr` Cut** | Fact Recall (`raw` / `rtk` / **`tkr`**) | Report |
| :--- | :--- | ---: | ---: | ---: | :---: | :--- |
| **Antigravity (`agy 1.6.4`) · Gemini Neon (High)** | `rtk 1.4.0` · `tkr 1.30.2` | 38 + 4 live sessions | 53.8% | **82.3%** | 56/58 · 52/58 · **56/58** | [AGY_GEMINI_NEON_HIGH_TEST.md](./AGY_GEMINI_NEON_HIGH_TEST.md) · [log](./AGY_GEMINI_NEON_HIGH_LOG.md) |
| **Antigravity · Claude Opus 5.5** | `rtk 1.4.0` · `tkr 1.22.0` | 37 | 58.5% | **87.8%** | 58/67 · 51/67 · **51/67** | [AGY_CLAUDE_OPUS_TEST.md](./AGY_CLAUDE_OPUS_TEST.md) · [log](./AGY_CLAUDE_OPUS_LOG.md) |
| **Gemini Helium** | `rtk 1.4.0` · `tkr 1.7.0` | 36 | 36.2% | **77.9%** | 52/55 · 49/55 · **52/55** | [GEMINI_HELIUM_TEST.md](./GEMINI_HELIUM_TEST.md) · [log](./GEMINI_HELIUM_LOG.md) |

To contribute a run from Claude Code, Codex, Cursor, OpenCode, or another agent, follow the [`agent-benchmark`](../../.agents/skills/agent-benchmark/SKILL.md) skill and add your `<AGENT>_TEST.md` + `<AGENT>_LOG.md` here.
