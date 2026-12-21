# Agent Head-to-Head Reports (`raw` vs `rtk` vs `tkr`)

Real, reproducible 3-pass workflow benchmarks executed by contributors and AI coding agents following [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md).

| Agent / Run | Versions | Commands | `rtk` Cut | **`tkr` Cut** | Fact Recall (`raw` / `rtk` / **`tkr`**) | Report |
| :--- | :--- | ---: | ---: | ---: | :---: | :--- |
| **Gemini Helium** | `rtk 1.4.0` · `tkr 1.7.0` | 36 | 36.2% | **77.9%** | 52/55 · 49/55 · **52/55** | [GEMINI_HELIUM_TEST.md](./GEMINI_HELIUM_TEST.md) · [log](./GEMINI_HELIUM_LOG.md) |

To contribute a run from Claude Code, Codex, Cursor, OpenCode, or another agent, follow the [`agent-benchmark`](../../.agents/skills/agent-benchmark/SKILL.md) skill and add your `<AGENT>_TEST.md` + `<AGENT>_LOG.md` here.
