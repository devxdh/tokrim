# Live Agent Benchmark Reports (`raw` vs `tkr`, optional `rtk`)

Reproducible paired benchmarks executed by contributors and AI coding agents following [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md).

## Canonical 3-Way Paired Reports on Independent Repo (`rtk-ai/rtk` @ `71ee8894`)

| Agent / Model | Build | Scope | Post-Tool Fresh In (`tkr` vs `raw`) | Shell-Heavy Gem / S5.6 (`tkr` vs `raw`) | Overall Gem / S5.6 (`raw` / `rtk` / **`tkr`**) | Truncs (`raw` / `rtk` / **`tkr`**) | Pass (`raw` / `rtk` / **`tkr`**) | Report |
| :--- | :--- | :--- | ---: | :---: | :---: | :---: | :---: | :--- |
| **Antigravity (`agy 1.6.7`) · Gemini Helium (High)** | Final Tracks 1-6 (`tkr 1.39.1` vs `rtk 1.4.0`) | 12 tasks x `k=3` (108 runs) | **-11.2%** (`p=0.0522`; Shell: **-21.2%**) | **-9.3% / -8.0% (`p=0.0312`)** (`rtk`: -6.7% / -5.7%) | $0.5765 / $0.5452 (-5.4%) / **$0.5626 (-2.4%)** | 15 / 10 / **0** | 35/36 · 36/36 · **36/36** | [TEST](./AGY_GEMINI_HELIUM_HIGH_RTK_REPO_V3_TEST.md) · [log](./AGY_GEMINI_HELIUM_HIGH_RTK_REPO_V3_LOG.md) |
| **Antigravity (`agy 1.6.7`) · Gemini Helium (Low)** | Final Tracks 1-6 (`tkr 1.39.1` vs `rtk 1.4.0`) | 12 tasks x `k=3` (108 runs) | **-11.6%** (`p=0.0073`; Shell: **-21.0%**) | **-10.9% / -8.2%** (`rtk`: -10.7% / -6.9%) | $0.4678 / $0.4350 (-7.0%) / **$0.4435 (-5.2%)** | 12 / 4 / **0** | 35/36 · 36/36 · **36/36** | [TEST](./AGY_GEMINI_HELIUM_LOW_RTK_REPO_V2_TEST.md) · [log](./AGY_GEMINI_HELIUM_LOW_RTK_REPO_V2_LOG.md) |
| *Earlier High V2 (P0-P2)* | *Before Tracks 1-6* | *12 tasks x `k=3` (108 runs)* | *-4.3%* | *-2.6% / -1.5%* | *$0.5552 / $0.5799 (+4.4%) / $0.5428 (-2.2%)* | *13 / 6 / 0* | *36/36 · 36/36 · 36/36* | [TEST](./AGY_GEMINI_HELIUM_HIGH_RTK_REPO_V2_TEST.md) · [log](./AGY_GEMINI_HELIUM_HIGH_RTK_REPO_V2_LOG.md) |
| *Baseline High V1 (`tkr 1.39.1`)* | *Unmodified baseline* | *12 tasks x `k=3` (108 runs)* | *-8.2%* | *+2.0% / -1.7%* | *$0.5711 / $0.5716 (+0.1%) / $0.5934 (+3.9%)* | *13 / 9 / 0* | *36/36 · 36/36 · 34/36* | [TEST](./AGY_GEMINI_HELIUM_HIGH_RTK_REPO_TEST.md) · [log](./AGY_GEMINI_HELIUM_HIGH_RTK_REPO_LOG.md) |

**Pooled Final Build (`n=24` task x effort medians, `216` live trials: High V3 + Low V2):**
- **Overall post-tool fresh input (`tkr` vs `raw`):** `-11.4%` (`187,157 -> 165,782`, exact Wilcoxon **`p=0.0027`**, `18/24` wins)
- **Shell-Heavy (`n=12` task x effort medians, `tkr` vs `raw`):** Fresh input **`-21.1%` (`p=0.0054`, `11/12` wins)** · Gem USD **`-10.0%` (`p=0.0108`, `9/12` wins)** · Sonnet 5.6 USD **`-8.1%` (`p=0.0054`, `11/12` wins)**
- **Shell-Heavy head-to-head (`tkr` vs `rtk 1.4.0`):** Fresh input **`-9.8%`** · Gem USD **`-1.7%`** · S5.6 USD **`-2.0%`** · Host truncations **`0` vs `13`** · Recalls **`1` vs `4`**
- **Overall accuracy & truncations (`72` runs/arm):** `raw` `70/72` (`27` truncs) · `rtk` `72/72` (`14` truncs) · **`tkr` `72/72` (`0` truncs)**

## Paired Live Session Reports (Mode A, `tokrim` repo)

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
