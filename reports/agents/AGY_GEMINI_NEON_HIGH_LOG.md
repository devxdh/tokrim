# Execution Log: `raw` vs `tkr 1.31.2` (Antigravity `1.6.4` / Gemini Neon High)

**Date:** 2026-12-26 11:16 IST  
**Summary report:** [`AGY_GEMINI_NEON_HIGH_TEST.md`](./AGY_GEMINI_NEON_HIGH_TEST.md)  
**Environment:** `agy 1.6.4`, `tkr 1.31.2`, `gemini-4-neon-high` (High effort), repo `main` (`6cf18e7`, `HEAD~1=9b2ff91`)

---

## Step 0 — `tkr discover --replay` (7d local transcripts, $0)

- Sessions scanned: `331` · Total tool calls: `10,803` (`2,142` tkr-covered shell, `1,308` uncovered/skipped shell, `7,353` built-in Read/Edit/Grep -> **19% surface ceiling**).
- Replayed tool results (24 KB cap): `11,584` (`381` compacted) · Delivered chars: `21,162,104 -> 20,571,553` (`2% saved`, resend-weighted `3% saved`) · `Outputs grown: 0` · Already truncated in logs: `1,207`.

## Step 1 — Wiring Check (`mixed_codebase_debug`, `k=1`)

- **`raw`** (`conv=82a12d46-e0bc-4e27-a0da-b74a44687a27`, `36.47s`): ok=True, turns=3, in=23,164, cr=31,833, out=922 (think=591), gem=$0.0481, hooks=0, trunc=0, facts=3/3
- **`tkr`** (`conv=a5dbdcab-8cba-4b0a-9044-9eb015e8d699`, `22.57s`): ok=True, turns=3, in=22,612, cr=31,818, out=810 (think=473), gem=$0.0463, hooks=2, trunc=0, facts=3/3

---

## Step 2 — All 36 Paired Trials (`6 tasks × 2 arms × k=3`)

### `git_cargo_triage` (Shell-Heavy)

- **r1 `raw`** (`conv=dd11a66c-e122-4e72-a520-47e90fe72353`, status=`SUCCESS`, `33.26s`): turns=3, in=25,118 (turn1=16,725, post_tool=8,393), cr=38,112, out=1,086 (think=803), usd=$0.0542 (Gem) / $0.0649 (S5.6), shells=3, reads=0, hooks=0, tkr_ptrs=0, trunc=1, recalls=0, pass=True (4/4)
  - Response: `- **(a) Offline tests:** `210` passed, `0` failed (`cargo test --locked --test offline`). - **(b) Short commit hash of `HEAD~1`:** `9b2ff91` (`chore(main): release 1.31.2 (#177)`). - **(c) Modified tracked files in `git status`:** No (`nothing to commit, worki`
- **r1 `tkr`** (`conv=2d828bef-ae0b-4586-ad58-e751020acbf5`, status=`SUCCESS`, `21.8s`): turns=2, in=21,250 (turn1=16,801, post_tool=4,449), cr=16,802, out=848 (think=599), usd=$0.0403 (Gem) / $0.0527 (S5.6), shells=4, reads=0, hooks=4, tkr_ptrs=3, trunc=1, recalls=0, pass=True (4/4)
  - Response: `- **(a) Offline tests:** `210` passed, `0` failed - **(b) Short commit hash of `HEAD~1`:** `9b2ff91` - **(c) Modified tracked files in `git status`:** No (`nothing to commit, working tree clean`) `
- **r2 `raw`** (`conv=4c6386d6-c62c-40fc-9be4-cd6987c5c644`, status=`SUCCESS`, `20.81s`): turns=2, in=23,912 (turn1=16,724, post_tool=7,188), cr=16,725, out=962 (think=702), usd=$0.0447 (Gem) / $0.0591 (S5.6), shells=2, reads=0, hooks=0, tkr_ptrs=0, trunc=2, recalls=0, pass=True (4/4)
  - Response: `- **(a) Offline tests:** 210 passed, 0 failed (`cargo test --locked --test offline`). - **(b) Short commit hash of `HEAD~1`:** `9b2ff91` (`9b2ff9163b17626432e9c16f2bd6e16e5a0c9c71` — `chore(main): release 1.31.2 (#177)`). - **(c) Modified tracked files in `git`
- **r2 `tkr`** (`conv=9711486a-53d3-4d05-a747-58537454bcb1`, status=`SUCCESS`, `18.27s`): turns=2, in=20,805 (turn1=16,809, post_tool=3,996), cr=16,810, out=635 (think=414), usd=$0.0376 (Gem) / $0.0496 (S5.6), shells=2, reads=0, hooks=2, tkr_ptrs=3, trunc=1, recalls=0, pass=True (4/4)
  - Response: `- **(a) Offline tests (`cargo test --locked --test offline`):** `210 passed`, `0 failed` - **(b) Short commit hash of `HEAD~1`:** `9b2ff91` (`chore(main): release 1.31.2 (#177)`) - **(c) Modified tracked files in `git status`:** None (`nothing to commit, worki`
- **r3 `raw`** (`conv=d503625b-e3c2-48c4-9523-73b87fd17f35`, status=`SUCCESS`, `24.49s`): turns=3, in=26,187 (turn1=16,727, post_tool=9,460), cr=38,627, out=774 (think=485), usd=$0.0525 (Gem) / $0.0640 (S5.6), shells=3, reads=0, hooks=0, tkr_ptrs=0, trunc=2, recalls=0, pass=True (4/4)
  - Response: `- **(a) Offline tests:** `210` passed, `0` failed (`cargo test --locked --test offline`). - **(b) Short commit hash of `HEAD~1`:** `9b2ff91` (`chore(main): release 1.31.2 (#177)`). - **(c) Modified tracked files in `git status`:** None (`nothing to commit, wor`
- **r3 `tkr`** (`conv=3203e849-6c2d-41d4-ac73-930d0ed050e9`, status=`SUCCESS`, `21.29s`): turns=2, in=21,321 (turn1=16,809, post_tool=4,512), cr=16,810, out=870 (think=597), usd=$0.0406 (Gem) / $0.0530 (S5.6), shells=4, reads=0, hooks=4, tkr_ptrs=3, trunc=1, recalls=0, pass=True (4/4)
  - Response: `- **(a) Offline tests:** `210` passed, `0` failed. - **(b) Short commit hash of `HEAD~1`:** `9b2ff91` (`chore(main): release 1.31.2 (#177)`). - **(c) Modified tracked files in `git status`:** No (`nothing to commit, working tree clean`). `

### `gh_web_audit` (Shell-Heavy)

- **r1 `raw`** (`conv=36654596-4f64-46c5-aeff-abaa2c83f31f`, status=`SUCCESS`, `23.95s`): turns=3, in=28,219 (turn1=16,722, post_tool=11,497), cr=39,342, out=780 (think=571), usd=$0.0554 (Gem) / $0.0682 (S5.6), shells=2, reads=1, hooks=0, tkr_ptrs=0, trunc=1, recalls=0, pass=True (4/4)
  - Response: `(a) `master` (b) `Rust` (c) `Serialize` and `Deserialize` `
- **r1 `tkr`** (`conv=055f8427-a2fa-493f-8735-a883c673eb00`, status=`SUCCESS`, `16.85s`): turns=2, in=19,067 (turn1=16,809, post_tool=2,258), cr=16,810, out=374 (think=224), usd=$0.0328 (Gem) / $0.0436 (S5.6), shells=2, reads=0, hooks=2, tkr_ptrs=2, trunc=0, recalls=0, pass=True (4/4)
  - Response: `- **(a) Default branch:** `master` - **(b) Primary language:** `Rust` - **(c) Core serde traits:** `Serialize` and `Deserialize` `
- **r2 `raw`** (`conv=133d8f5c-5c6e-49c5-bb7b-08ce5e33ee66`, status=`SUCCESS`, `21.46s`): turns=3, in=28,121 (turn1=16,724, post_tool=11,397), cr=39,250, out=699 (think=474), usd=$0.0544 (Gem) / $0.0672 (S5.6), shells=2, reads=1, hooks=0, tkr_ptrs=0, trunc=1, recalls=0, pass=True (4/4)
  - Response: `- **(a) Default branch name:** `master` - **(b) Primary language:** `Rust` - **(c) Two core serde traits:** `Serialize` and `Deserialize` `
- **r2 `tkr`** (`conv=08f93a34-e014-4c2c-9836-95f3d6191a61`, status=`SUCCESS`, `18.34s`): turns=2, in=19,141 (turn1=16,813, post_tool=2,328), cr=16,814, out=418 (think=274), usd=$0.0334 (Gem) / $0.0441 (S5.6), shells=2, reads=0, hooks=2, tkr_ptrs=2, trunc=0, recalls=0, pass=True (4/4)
  - Response: `- **(a) Default branch:** `master` - **(b) Primary language:** `Rust` - **(c) Core traits:** `Serialize` and `Deserialize` `
- **r3 `raw`** (`conv=51f12d3c-1aa1-4b15-8f36-e2fc19ab5f8f`, status=`SUCCESS`, `22.1s`): turns=3, in=27,942 (turn1=16,724, post_tool=11,218), cr=39,127, out=495 (think=272), usd=$0.0521 (Gem) / $0.0647 (S5.6), shells=2, reads=1, hooks=0, tkr_ptrs=0, trunc=1, recalls=0, pass=True (4/4)
  - Response: `- **(a) Default branch:** `master` - **(b) Primary language:** `Rust` - **(c) Two core traits:** `Serialize` and `Deserialize` `
- **r3 `tkr`** (`conv=bede4114-e8fa-4c48-97d1-0c26f7eb86c1`, status=`SUCCESS`, `16.5s`): turns=2, in=19,078 (turn1=16,803, post_tool=2,275), cr=16,804, out=354 (think=210), usd=$0.0326 (Gem) / $0.0434 (S5.6), shells=2, reads=0, hooks=2, tkr_ptrs=2, trunc=0, recalls=0, pass=True (4/4)
  - Response: `- **(a) Default branch:** `master` - **(b) Primary language:** `Rust` - **(c) Core traits:** `Serialize` and `Deserialize` `

### `repo_search_and_clippy` (Shell-Heavy)

- **r1 `raw`** (`conv=5f97ff64-4175-4748-9973-ef8d65b3601d`, status=`SUCCESS`, `23.74s`): turns=2, in=20,554 (turn1=16,742, post_tool=3,812), cr=14,457, out=825 (think=438), usd=$0.0385 (Gem) / $0.0508 (S5.6), shells=3, reads=0, hooks=0, tkr_ptrs=0, trunc=0, recalls=0, pass=True (3/3)
  - Response: `- **(a)** `uses_cli_hook_flags` is defined in [src/hook.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/hook.rs#L258). - **(b)** `format_hook_command` is defined in [src/init/hooks.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/init/hooks.rs#L31). - **(c)`
- **r1 `tkr`** (`conv=da78fa34-4f2c-47f5-8e31-c1da47be19f1`, status=`SUCCESS`, `17.84s`): turns=2, in=20,423 (turn1=16,820, post_tool=3,603), cr=14,535, out=651 (think=347), usd=$0.0366 (Gem) / $0.0488 (S5.6), shells=3, reads=0, hooks=3, tkr_ptrs=1, trunc=0, recalls=0, pass=True (3/3)
  - Response: `(a) `uses_cli_hook_flags`: [src/hook.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/hook.rs#L258) (b) `format_hook_command`: [src/init/hooks.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/init/hooks.rs#L31) (c) Yes — `cargo clippy --all-targets --locked `
- **r2 `raw`** (`conv=2517dd8d-a7b0-441f-aca7-08bde32e84c6`, status=`SUCCESS`, `17.5s`): turns=2, in=20,752 (turn1=16,736, post_tool=4,016), cr=14,451, out=929 (think=557), usd=$0.0397 (Gem) / $0.0522 (S5.6), shells=2, reads=0, hooks=0, tkr_ptrs=0, trunc=0, recalls=0, pass=True (3/3)
  - Response: `- **(a)** `uses_cli_hook_flags` is defined in [src/hook.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/hook.rs#L258). - **(b)** `format_hook_command` is defined in [src/init/hooks.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/init/hooks.rs#L31). - **(c)`
- **r2 `tkr`** (`conv=02fbe3b0-ee4c-46eb-af62-eba552bd7e61`, status=`SUCCESS`, `18.53s`): turns=2, in=20,461 (turn1=16,813, post_tool=3,648), cr=14,528, out=888 (think=545), usd=$0.0390 (Gem) / $0.0513 (S5.6), shells=2, reads=0, hooks=2, tkr_ptrs=1, trunc=0, recalls=0, pass=True (3/3)
  - Response: `(a) `uses_cli_hook_flags` is defined in [src/hook.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/hook.rs#L258) (`src/hook.rs`).   (b) `format_hook_command` is defined in [src/init/hooks.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/init/hooks.rs#L31) (``
- **r3 `raw`** (`conv=93d49436-6e65-4379-890d-37d6a7bd9f78`, status=`SUCCESS`, `18.2s`): turns=2, in=20,698 (turn1=16,744, post_tool=3,954), cr=14,459, out=815 (think=440), usd=$0.0385 (Gem) / $0.0510 (S5.6), shells=2, reads=0, hooks=0, tkr_ptrs=0, trunc=0, recalls=0, pass=True (3/3)
  - Response: `- **(a)** [src/hook.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/hook.rs#L258) (`fn uses_cli_hook_flags`) - **(b)** [src/init/hooks.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/init/hooks.rs#L31) (`pub fn format_hook_command`) - **(c)** Yes — `cargo `
- **r3 `tkr`** (`conv=eaad929b-7461-4773-80de-6c6b98a9cb1a`, status=`SUCCESS`, `16.54s`): turns=2, in=20,366 (turn1=16,820, post_tool=3,546), cr=14,535, out=697 (think=425), usd=$0.0370 (Gem) / $0.0492 (S5.6), shells=2, reads=0, hooks=2, tkr_ptrs=1, trunc=0, recalls=0, pass=True (3/3)
  - Response: `- **(a) `uses_cli_hook_flags`:** [src/hook.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/hook.rs#L258) - **(b) `format_hook_command`:** [src/init/hooks.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/init/hooks.rs#L31) - **(c) `cargo clippy`:** Yes, exit`

### `mixed_codebase_debug` (Mixed Coding)

- **r1 `raw`** (`conv=aae5d5fe-60f2-4be8-bf8d-7c5831a0d37f`, status=`SUCCESS`, `21.58s`): turns=3, in=22,598 (turn1=16,744, post_tool=5,854), cr=31,734, out=825 (think=505), usd=$0.0464 (Gem) / $0.0566 (S5.6), shells=2, reads=1, hooks=0, tkr_ptrs=0, trunc=0, recalls=0, pass=True (3/3)
  - Response: `(a) **File path:** [src/transformer.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/transformer.rs#L200-L204) (b) **Default raw byte threshold:** `1536` bytes (`raw.len() < 1_536`) (c) **Targeted test outcome:** **PASS** — `test hooks::hook_and_output_floor:`
- **r1 `tkr`** (`conv=d0c96cd0-edcb-4ff6-a6ce-5d8cb2fedda2`, status=`SUCCESS`, `27.27s`): turns=3, in=22,691 (turn1=16,818, post_tool=5,873), cr=31,859, out=825 (think=513), usd=$0.0466 (Gem) / $0.0568 (S5.6), shells=2, reads=1, hooks=2, tkr_ptrs=0, trunc=0, recalls=0, pass=True (3/3)
  - Response: `- **(a) File path:** [src/transformer.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/transformer.rs#L200-L204) (inside `apply_pipeline_with_pointer`) - **(b) Default raw byte threshold in `hook_low_roi`:** `1536` bytes (`raw.len() < 1_536`, alongside `saved`
- **r2 `raw`** (`conv=5be50b2c-7500-47de-a1ae-94bc4044b92e`, status=`SUCCESS`, `23.03s`): turns=3, in=22,558 (turn1=16,746, post_tool=5,812), cr=31,708, out=718 (think=401), usd=$0.0453 (Gem) / $0.0555 (S5.6), shells=2, reads=1, hooks=0, tkr_ptrs=0, trunc=0, recalls=0, pass=True (3/3)
  - Response: `(a) **File path:** [src/transformer.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/transformer.rs#L200-L204) (b) **Default raw byte threshold:** `1536` bytes (`raw.len() < 1_536`) (c) **Targeted test outcome:** **PASS** — `hooks::hook_and_output_floor::hook`
- **r2 `tkr`** (`conv=1d701342-1aa8-4d20-8260-fd8a0c08bb2b`, status=`SUCCESS`, `24.39s`): turns=3, in=22,644 (turn1=16,831, post_tool=5,813), cr=31,837, out=870 (think=540), usd=$0.0470 (Gem) / $0.0572 (S5.6), shells=2, reads=1, hooks=2, tkr_ptrs=0, trunc=0, recalls=0, pass=True (3/3)
  - Response: `(a) **File path:** [src/transformer.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/transformer.rs#L200-L204) (inside `apply_pipeline_with_pointer`). (b) **Default raw byte threshold:** `1536` bytes (`raw.len() < 1_536`, paired with `saved < 512` and `pct < `
- **r3 `raw`** (`conv=ba607c04-2d5e-4cde-ba9b-b8bbd5fe23e1`, status=`SUCCESS`, `25.02s`): turns=3, in=22,931 (turn1=16,739, post_tool=6,192), cr=31,996, out=1,190 (think=867), usd=$0.0506 (Gem) / $0.0610 (S5.6), shells=2, reads=1, hooks=0, tkr_ptrs=0, trunc=0, recalls=0, pass=True (3/3)
  - Response: `- **(a) File path:** [src/transformer.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/transformer.rs#L200-L204) - **(b) Default raw byte threshold:** `1536` bytes (`raw.len() < 1_536`) - **(c) Targeted test outcome:** Passed (`test hooks::hook_and_output_flo`
- **r3 `tkr`** (`conv=8c89ed94-67a5-4f5d-9fdd-33f5bcba7079`, status=`SUCCESS`, `21.96s`): turns=3, in=22,629 (turn1=16,827, post_tool=5,802), cr=31,812, out=752 (think=462), usd=$0.0457 (Gem) / $0.0560 (S5.6), shells=2, reads=1, hooks=2, tkr_ptrs=0, trunc=0, recalls=0, pass=True (3/3)
  - Response: `- **(a) File path:** [src/transformer.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/transformer.rs#L200-L204) - **(b) Default raw byte threshold in `hook_low_roi`:** `1536` bytes (`raw.len() < 1_536`) - **(c) Targeted test outcome:** Passed (`ok: 1 passed,`

### `mixed_registry_audit` (Mixed Coding)

- **r1 `raw`** (`conv=bf8eaa4e-2a25-4a23-aa5f-d1fe13973643`, status=`SUCCESS`, `19.48s`): turns=2, in=27,624 (turn1=16,760, post_tool=10,864), cr=16,761, out=1,195 (think=788), usd=$0.0517 (Gem) / $0.0689 (S5.6), shells=1, reads=2, hooks=0, tkr_ptrs=0, trunc=0, recalls=0, pass=True (6/6)
  - Response: `- **(a) `PRIMARY_BINARIES` count:** **49** (defined in [src/router.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/router.rs#L32-L82)). - **(b) `ALL_COMMAND_NAMES` count & extra commands:** **52** (defined in [src/router.rs](file:///tmp/tkr-agy-bench-0tculr3`
- **r1 `tkr`** (`conv=6c7a6a11-f095-473c-a7a2-f431b360b6f7`, status=`SUCCESS`, `26.67s`): turns=2, in=27,593 (turn1=16,854, post_tool=10,739), cr=16,855, out=1,101 (think=718), usd=$0.0508 (Gem) / $0.0679 (S5.6), shells=1, reads=2, hooks=1, tkr_ptrs=0, trunc=0, recalls=0, pass=True (6/6)
  - Response: `- **(a) `PRIMARY_BINARIES` count:** `49` ([src/router.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/router.rs#L33-L83)) - **(b) `ALL_COMMAND_NAMES` count (and `TKR_OWNED_TOOLS` alias in [src/init/rtk.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/init/r`
- **r2 `raw`** (`conv=e77a4d1d-d2a1-4f8b-b10b-32f5adddd83c`, status=`SUCCESS`, `20.76s`): turns=2, in=27,661 (turn1=16,764, post_tool=10,897), cr=16,765, out=1,473 (think=1,085), usd=$0.0545 (Gem) / $0.0717 (S5.6), shells=1, reads=2, hooks=0, tkr_ptrs=0, trunc=0, recalls=0, pass=True (6/6)
  - Response: `- **(a) `PRIMARY_BINARIES` count:** **49** ([router.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/router.rs#L32-L82)) - **(b) `ALL_COMMAND_NAMES` count (also re-exported as `TKR_OWNED_TOOLS` in [rtk.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/init/rt`
- **r2 `tkr`** (`conv=c372a1df-c59c-428a-b586-e44f0bb63adc`, status=`SUCCESS`, `50.39s`): turns=2, in=27,648 (turn1=16,845, post_tool=10,803), cr=16,846, out=1,090 (think=730), usd=$0.0507 (Gem) / $0.0679 (S5.6), shells=1, reads=2, hooks=1, tkr_ptrs=0, trunc=0, recalls=0, pass=True (6/6)
  - Response: `From [src/router.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/router.rs#L33-L139) and [src/init/rtk.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/init/rtk.rs#L15) (where `TKR_OWNED_TOOLS` re-exports `ALL_COMMAND_NAMES`):  - **(a) `PRIMARY_BINARIES` co`
- **r3 `raw`** (`conv=a15bc675-0f76-4557-aefc-bdc55325f166`, status=`SUCCESS`, `24.5s`): turns=2, in=27,597 (turn1=16,760, post_tool=10,837), cr=16,761, out=1,072 (think=682), usd=$0.0505 (Gem) / $0.0676 (S5.6), shells=1, reads=2, hooks=0, tkr_ptrs=0, trunc=0, recalls=0, pass=True (6/6)
  - Response: `- **(a) `PRIMARY_BINARIES`:** **49** entries ([src/router.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/router.rs#L31-L81)) - **(b) `ALL_COMMAND_NAMES` (re-exported as `TKR_OWNED_TOOLS` in [src/init/rtk.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/ini`
- **r3 `tkr`** (`conv=ac220bc4-d18c-417f-ac30-4b761d4e46ea`, status=`SUCCESS`, `22.43s`): turns=2, in=27,813 (turn1=16,845, post_tool=10,968), cr=16,846, out=1,636 (think=1,251), usd=$0.0564 (Gem) / $0.0737 (S5.6), shells=1, reads=2, hooks=1, tkr_ptrs=0, trunc=0, recalls=0, pass=True (6/6)
  - Response: `- **(a)** `PRIMARY_BINARIES` ([src/router.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/router.rs#L31-L81)): **49** entries. - **(b)** `ALL_COMMAND_NAMES` ([src/router.rs](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/src/router.rs#L84-L137), re-exported as `T`

### `mixed_script_and_repeat_test` (Mixed Coding)

- **r1 `raw`** (`conv=97740c9b-78c4-4497-b362-f897c820e303`, status=`SUCCESS`, `22.6s`): turns=3, in=22,428 (turn1=16,774, post_tool=5,654), cr=34,637, out=1,001 (think=717), usd=$0.0489 (Gem) / $0.0583 (S5.6), shells=2, reads=1, hooks=0, tkr_ptrs=0, trunc=0, recalls=0, pass=True (5/5)
  - Response: `- **(a) Run 1:** 3 passed (0 failed, 0 ignored, 207 filtered out). - **(b) [builtins.toml](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/filters/builtins.toml):** 15 `[[filters]]` definitions total; the two `dotnet` filter names are `dotnet-build` and `dotnet-test`
- **r1 `tkr`** (`conv=6e14343c-cbf5-4d57-abe4-e417fcea4c4a`, status=`SUCCESS`, `24.99s`): turns=3, in=22,400 (turn1=16,845, post_tool=5,555), cr=30,284, out=1,114 (think=704), usd=$0.0486 (Gem) / $0.0590 (S5.6), shells=3, reads=0, hooks=2, tkr_ptrs=0, trunc=0, recalls=0, pass=True (5/5)
  - Response: `- **(a) Run 1:** 3 passed, 0 failed. - **(b) [builtins.toml](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/filters/builtins.toml):** 15 `[[filters]]` definitions total; the two `dotnet` filter names are `dotnet-build` and `dotnet-test`. - **(c) Run 2:** Yes, match`
- **r2 `raw`** (`conv=97339a6f-a70e-4a09-9db0-221496a01140`, status=`SUCCESS`, `25.13s`): turns=3, in=22,540 (turn1=16,772, post_tool=5,768), cr=34,747, out=1,010 (think=723), usd=$0.0491 (Gem) / $0.0587 (S5.6), shells=2, reads=1, hooks=0, tkr_ptrs=0, trunc=0, recalls=0, pass=True (5/5)
  - Response: `- **(a) Run 1:** 3 tests passed (`0 failed`, `0 ignored`, `207 filtered out`). - **(b) [builtins.toml](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/filters/builtins.toml):** **15** `[[filters]]` definitions total; the two `dotnet` filter names are `dotnet-build` `
- **r2 `tkr`** (`conv=9072942a-1ac3-40a2-a985-9da1276043e4`, status=`SUCCESS`, `23.83s`): turns=3, in=22,321 (turn1=16,853, post_tool=5,468), cr=34,640, out=1,043 (think=760), usd=$0.0492 (Gem) / $0.0585 (S5.6), shells=2, reads=1, hooks=2, tkr_ptrs=0, trunc=0, recalls=0, pass=True (5/5)
  - Response: `- **(a) Run 1:** 3 tests passed, 0 failed. - **(b) [builtins.toml](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/filters/builtins.toml):** 15 `[[filters]]` definitions total; the two `dotnet` filter names are `dotnet-build` and `dotnet-test`. - **(c) Run 2:** Yes,`
- **r3 `raw`** (`conv=e7ed8ec7-02b1-481e-8243-cfc22a801f2f`, status=`SUCCESS`, `21.64s`): turns=3, in=22,238 (turn1=16,765, post_tool=5,473), cr=34,449, out=716 (think=431), usd=$0.0457 (Gem) / $0.0551 (S5.6), shells=2, reads=1, hooks=0, tkr_ptrs=0, trunc=0, recalls=0, pass=True (5/5)
  - Response: `- **(a) Run 1:** `3` tests passed (`0` failed, `207` filtered out). - **(b) [builtins.toml](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/filters/builtins.toml):** `15` total `[[filters]]` definitions; the two `dotnet` filter names are `dotnet-build` and `dotnet-t`
- **r3 `tkr`** (`conv=b899531c-8e65-4520-b08e-4dbde66a8775`, status=`SUCCESS`, `23.81s`): turns=3, in=22,350 (turn1=16,852, post_tool=5,498), cr=30,260, out=1,099 (think=729), usd=$0.0484 (Gem) / $0.0587 (S5.6), shells=3, reads=0, hooks=2, tkr_ptrs=0, trunc=0, recalls=0, pass=True (5/5)
  - Response: `- **(a) Run 1:** 3 passed, 0 failed. - **(b) [builtins.toml](file:///tmp/tkr-agy-bench-0tculr3m/tokrim/filters/builtins.toml):** 15 `[[filters]]` definitions total; the two `dotnet` filter names are `dotnet-build` and `dotnet-test`. - **(c) Run 2:** Yes, match`

