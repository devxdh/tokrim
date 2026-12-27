# Live Agent Benchmark Reports (`raw` vs `tkr`, optional `rtk`)

Reproducible paired benchmarks executed by contributors and AI coding agents following [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md).

## Paired Live Session Reports (Mode A)

| Agent / Model | Versions | Scope | Post-Tool Fresh Input | Est. USD Delta (Gem / S5.6) | Turns (`raw` → `tkr`) | Pass (`raw` / `tkr`) | Report |
| :--- | :--- | :--- | ---: | :---: | :---: | :---: | :--- |
| **Antigravity (`agy 1.6.4`) · Gemini Neon (High)** | `tkr 1.33.0+dev (e60de32)` | 6 tasks × `k=3` (36 live runs: 3 Shell-Heavy, 3 Mixed) | **-24.4%** (`p=0.675`) | **-8.7%** / **-6.6%** (Shell-Heavy: **-20.3%** / **-15.5%**; Mixed: `+2.6%` / `+2.1%`) | 16 → **14** | 18/18 · **18/18** | [AGY_GEMINI_NEON_HIGH_TEST.md](./AGY_GEMINI_NEON_HIGH_TEST.md) · [log](./AGY_GEMINI_NEON_HIGH_LOG.md) |
| **Antigravity (`agy 1.6.4`) · Gemini Neon (Low)** | `tkr 1.33.0+dev (e60de32)` | 6 tasks × `k=3` (36 live runs: 3 Shell-Heavy, 3 Mixed) | **-9.3%** (Shell-Heavy: **-30.9%**; Mixed: `+14.7%`) | **-4.6%** / **-2.8%** (Shell-Heavy: **-11.1%** / **-8.1%**; Mixed: `+1.6%` / `+2.4%`) | 15 → **14** | 18/18 · **18/18** | [AGY_GEMINI_NEON_LOW_TEST.md](./AGY_GEMINI_NEON_LOW_TEST.md) · [log](./AGY_GEMINI_NEON_LOW_LOG.md) |

### Why Mixed Coding shows `+1.6%` to `+2.6%` (baseline variance)

Do not read the small positive Mixed Coding deltas above as `tkr` making file-reading sessions more expensive. Even on identical prompts, the model varies in which `read_file` line ranges it opens and how many thinking tokens it emits:

- **`0` `tkr` hooks fired on `mixed_registry_audit` in both runs:** yet it swung **`+6.2%` Gem / `+4.6%` S5.6** on Neon High (`$0.0497 → $0.0528`) and **`+6.5%` Gem / `+8.8%` S5.6** (`+69.7%` fresh input: `3,060 → 5,192`) on Neon Low (`$0.0386 → $0.0411`). The other two Mixed Coding tasks on Neon Low both finished slightly below `raw` (`-1.0%` and `-0.2%`).
- **Small-sample range:** With `n = 3` tasks per bucket (`k = 3`), aggregate Mixed Coding swings of `+1.6%` to `+2.6%` sit inside normal model variance (and total USD deltas sit above `p = 0.05`). The unedited runs stay in the table to show the full picture rather than filtering out unfavorable draws.
- **Note on rule overhead:** Turn-1 plugin rules add only `~80–85` tokens per task (`~$0.0001–$0.0002`).

## Legacy Command Byte-Cut Matrix (Mode C)

| Agent / Run | Versions | Commands | `rtk` Cut | **`tkr` Cut** | Fact Recall (`raw` / `rtk` / **`tkr`**) | Report |
| :--- | :--- | ---: | ---: | ---: | :---: | :--- |
| **Antigravity · Claude Opus 5.5** | `rtk 1.4.0` · `tkr 1.22.0` | 37 | 58.5% | **87.8%** | 58/67 · 51/67 · **51/67** | [AGY_CLAUDE_OPUS_TEST.md](./AGY_CLAUDE_OPUS_TEST.md) · [log](./AGY_CLAUDE_OPUS_LOG.md) |

To contribute a run from Claude Code, Codex, Cursor, OpenCode, or another agent, follow the [`agent-benchmark`](../../.agents/skills/agent-benchmark/SKILL.md) skill and add your `<HOST>_<MODEL>_TEST.md` + `<HOST>_<MODEL>_LOG.md` here.
