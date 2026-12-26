# Execution Log: `raw` vs `rtk 1.4.0` vs `tkr 1.30.2` (Antigravity `1.6.4` / Gemini Neon High)

**Date:** 2026-12-25 21:59:35 IST  
**Summary report:** [`AGY_GEMINI_NEON_HIGH_TEST.md`](./AGY_GEMINI_NEON_HIGH_TEST.md)  
**Binaries:** `agy 1.6.4`, `rtk 1.4.0`, `tkr 1.30.2` (`gemini-4-neon-high`)

---

## Part A — Live `agy 1.6.4` Session Logs (12 Runs)

### Task: `git_cargo_triage`

- **`raw`** (`conv=fe3fbce7-4616-45da-a7a7-197253be3515`, status=`SUCCESS`, `37.99s`): turns=3, uncached_in=25,209, post_tool_in=8,514, cache_read=38,229, out=864 (think=614), shells=2, reads=0, update_steps=0, rewritten=0, truncations=2, tool_bytes=21,064 B, est_usd=$0.0521 (Gem) / $0.1001 (Sonnet), facts=3/3
  - Response: `Running `cargo test --locked --test offline` in the background; I will report the final results as soon as it finishes. - **(a) Offline tests passed:** `203` (`203 passed; 0 failed; 0 ignored`) - **(b) Short commit hash of `HEAD~1`:** `51ad`
- **`rtk`** (`conv=9821b765-493e-4d4c-be12-d2c29df5bad1`, status=`SUCCESS`, `18.41s`): turns=2, uncached_in=21,496, post_tool_in=4,798, cache_read=16,699, out=899 (think=637), shells=3, reads=0, update_steps=0, rewritten=3, truncations=1, tool_bytes=12,590 B, est_usd=$0.0411 (Gem) / $0.0830 (Sonnet), facts=2/3 (missing: ['clean|no modified|none|nothing'])
  - Response: `- **(a) Offline tests passed:** `203` - **(b) Short commit hash of `HEAD~1`:** `51ad429` - **(c) Modified tracked files in `git status`:** No (only untracked files `.agents/hooks.json` and `.agents/rtk_agy_hook.py` are present).`
- **`tkr`** (`conv=a4c5d2f4-6ccf-49f4-8ec4-7e7afe35f6af`, status=`SUCCESS`, `18.93s`): turns=2, uncached_in=20,402, post_tool_in=3,626, cache_read=16,777, out=907 (think=644), shells=4, reads=0, update_steps=0, rewritten=4, truncations=0, tool_bytes=9,071 B, est_usd=$0.0398 (Gem) / $0.0798 (Sonnet), facts=3/3
  - Response: `- **(a) Offline tests passed:** 203 (`203 passed, 0 failed`) - **(b) Short commit hash of `HEAD~1`:** `51ad429` - **(c) Modified tracked files in `git status`:** No — working tree is clean (`nothing to commit, working tree clean`).`

### Task: `gh_web_audit`

- **`raw`** (`conv=7f6748d8-9711-4e5c-8832-f394edfa2eab`, status=`SUCCESS`, `19.89s`): turns=2, uncached_in=22,411, post_tool_in=5,721, cache_read=16,691, out=480 (think=301), shells=2, reads=0, update_steps=0, rewritten=0, truncations=1, tool_bytes=16,627 B, est_usd=$0.0380 (Gem) / $0.0794 (Sonnet), facts=4/4
  - Response: `- **(a) Default branch:** `master` - **(b) Primary language:** Rust - **(c) Core Serde traits:** `Serialize` (serializes a data structure into any Serde-supported data format) and `Deserialize` (deserializes a data structure from any Serde-`
- **`rtk`** (`conv=628538fd-dd4d-4434-8557-0b6d7cceab21`, status=`SUCCESS`, `26.91s`): turns=3, uncached_in=22,117, post_tool_in=5,420, cache_read=34,421, out=814 (think=589), shells=3, reads=0, update_steps=0, rewritten=2, truncations=0, tool_bytes=7,360 B, est_usd=$0.0465 (Gem) / $0.0889 (Sonnet), facts=4/4
  - Response: `- **(a) Default branch:** `master` - **(b) Primary language:** `Rust` - **(c) Core `serde` traits:** `Serialize` and `Deserialize``
- **`tkr`** (`conv=19218d3a-921d-41ea-8fcf-2a58ee69d0a4`, status=`SUCCESS`, `16.24s`): turns=2, uncached_in=19,046, post_tool_in=2,273, cache_read=16,774, out=369 (think=215), shells=2, reads=0, update_steps=0, rewritten=2, truncations=0, tool_bytes=7,396 B, est_usd=$0.0327 (Gem) / $0.0677 (Sonnet), facts=4/4
  - Response: `- **(a) ripgrep default branch:** `master` - **(b) ripgrep primary language:** `Rust` - **(c) serde core traits:** `Serialize` and `Deserialize``

### Task: `mixed_codebase_debug`

- **`raw`** (`conv=b357b7f6-2bd4-410e-9785-86595f639ccd`, status=`SUCCESS`, `36.05s`): turns=3, uncached_in=22,278, post_tool_in=5,581, cache_read=30,892, out=1,034 (think=720), shells=2, reads=1, update_steps=0, rewritten=0, truncations=0, tool_bytes=5,643 B, est_usd=$0.0478 (Gem) / $0.0916 (Sonnet), facts=3/3
  - Response: `- **(a) File path:** [src/transformer.rs](file:///tmp/tkr-agy-bench-8oafyhea/tokrim/src/transformer.rs#L179-L204) - **(b) Default hook-mode raw byte threshold:** `1536` bytes (`raw.len() < 1_536` in `hook_low_roi`, alongside `saved < 512` a`
- **`rtk`** (`conv=34965025-0f1c-441a-aa1e-a680d91685cb`, status=`SUCCESS`, `21.62s`): turns=3, uncached_in=22,522, post_tool_in=5,822, cache_read=30,898, out=799 (think=479), shells=2, reads=1, update_steps=0, rewritten=2, truncations=0, tool_bytes=5,781 B, est_usd=$0.0458 (Gem) / $0.0888 (Sonnet), facts=3/3
  - Response: `- **(a) File path:** [src/transformer.rs](file:///tmp/tkr-agy-bench-8oafyhea/tokrim/src/transformer.rs#L181-L205) - **(b) Default hook-mode raw byte threshold:** `1536` bytes (`raw.len() < 1_536`, combined with `saved < 512 && pct < 60` whe`
- **`tkr`** (`conv=f83847d0-3303-48a9-b49f-982f7ed8ae1f`, status=`SUCCESS`, `22.31s`): turns=3, uncached_in=22,265, post_tool_in=5,483, cache_read=31,062, out=792 (think=476), shells=2, reads=1, update_steps=0, rewritten=2, truncations=0, tool_bytes=5,321 B, est_usd=$0.0455 (Gem) / $0.0880 (Sonnet), facts=3/3
  - Response: `- **(a) File path:** [src/transformer.rs](file:///tmp/tkr-agy-bench-8oafyhea/tokrim/src/transformer.rs#L181-L208) - **(b) Default hook-mode raw byte threshold:** `1536` bytes (`raw.len() < 1_536` in `hook_low_roi`, paired with `saved < 512 `

### Task: `repeat_test_loop`

- **`raw`** (`conv=8f26313e-7142-4ccc-9edf-740b2cc1fab8`, status=`SUCCESS`, `25.12s`): turns=4, uncached_in=24,920, post_tool_in=8,214, cache_read=49,335, out=1,174 (think=897), shells=2, reads=1, update_steps=0, rewritten=0, truncations=0, tool_bytes=8,918 B, est_usd=$0.0583 (Gem) / $0.1072 (Sonnet), facts=3/3
  - Response: `- **(a) Run 1:** 3 tests passed (0 failed, 0 ignored). - **(b) `[filters.` sections in [builtins.toml](file:///tmp/tkr-agy-bench-8oafyhea/tokrim/filters/builtins.toml):** **15** `[[filters.tests]]` sections (one per each of the 15 `[[filter`
- **`rtk`** (`conv=d6149d09-ac13-4231-adce-95f776079205`, status=`SUCCESS`, `35.1s`): turns=4, uncached_in=24,742, post_tool_in=8,029, cache_read=49,097, out=1,614 (think=1,315), shells=2, reads=1, update_steps=0, rewritten=2, truncations=0, tool_bytes=8,116 B, est_usd=$0.0624 (Gem) / $0.1132 (Sonnet), facts=3/3
  - Response: `(a) **Run 1:** 3 tests passed (0 failed, 200 filtered out). (b) **`[filters.` sections in [builtins.toml](file:///tmp/tkr-agy-bench-8oafyhea/tokrim/filters/builtins.toml):** **15** `[[filters.tests]]` sections (matching `[filters.` as a sub`
- **`tkr`** (`conv=47be87ef-4c83-4fbd-be9e-2acc249c58b6`, status=`SUCCESS`, `37.19s`): turns=5, uncached_in=27,975, post_tool_in=11,186, cache_read=69,032, out=2,287 (think=1,571), shells=2, reads=1, update_steps=4, rewritten=2, truncations=0, tool_bytes=8,074 B, est_usd=$0.0794 (Gem) / $0.1389 (Sonnet), facts=3/3
  - Response: `Run 1 completed with 3 tests passing and 0 failed. Next, I'll inspect `filters/builtins.toml` to count the `[filters.` sections. Counted 15 `[[filters.tests]]` sections (alongside 15 `[[filters]]` definitions) in [builtins.toml](file:///tmp`

---

## Part B — 38-Command 3-Pass Execution Log

### 1. `git_status` (`git`) — `git status`
- `raw`: exit=0, bytes=333 B (~84 tok, 24KB-cap=333 B), time=0.007s, facts=1/1
- `rtk`: exit=0, bytes=136 B (~34 tok, 24KB-cap=136 B), time=0.056s, facts=0/1 missing=['branch']
- `tkr`: exit=0, bytes=333 B (~84 tok, 24KB-cap=333 B), time=0.01s, facts=1/1

### 2. `git_log_20` (`git`) — `git log -n 20`
- `raw`: exit=0, bytes=4,604 B (~1,151 tok, 24KB-cap=4,604 B), time=0.005s, facts=1/1
- `rtk`: exit=0, bytes=2,012 B (~503 tok, 24KB-cap=2,012 B), time=0.023s, facts=1/1
- `tkr`: exit=0, bytes=2,113 B (~529 tok, 24KB-cap=2,113 B), time=0.008s, facts=1/1

### 3. `git_diff_3` (`git`) — `git diff HEAD~3..HEAD`
- `raw`: exit=0, bytes=57,347 B (~14,337 tok, 24KB-cap=24,000 B), time=0.009s, facts=1/1
- `rtk`: exit=0, bytes=44,438 B (~11,110 tok, 24KB-cap=24,000 B), time=0.037s, facts=1/1
- `tkr`: exit=0, bytes=6,343 B (~1,586 tok, 24KB-cap=6,343 B), time=0.015s, facts=1/1

### 4. `git_show_head` (`git`) — `git show HEAD`
- `raw`: exit=0, bytes=13,190 B (~3,298 tok, 24KB-cap=13,190 B), time=0.007s, facts=1/1
- `rtk`: exit=0, bytes=12,922 B (~3,231 tok, 24KB-cap=12,922 B), time=0.046s, facts=1/1
- `tkr`: exit=0, bytes=12,734 B (~3,184 tok, 24KB-cap=12,734 B), time=0.01s, facts=1/1

### 5. `git_branch_a` (`git`) — `git branch -a`
- `raw`: exit=0, bytes=620 B (~155 tok, 24KB-cap=620 B), time=0.005s, facts=1/1
- `rtk`: exit=0, bytes=305 B (~77 tok, 24KB-cap=305 B), time=0.025s, facts=1/1
- `tkr`: exit=0, bytes=620 B (~155 tok, 24KB-cap=620 B), time=0.007s, facts=1/1

### 6. `rg_symbol` (`fs`) — `rg -n TargetTool src/`
- `raw`: exit=0, bytes=15,873 B (~3,969 tok, 24KB-cap=15,873 B), time=0.009s, facts=2/2
- `rtk`: exit=0, bytes=2,859 B (~715 tok, 24KB-cap=2,859 B), time=0.056s, facts=2/2
- `tkr`: exit=0, bytes=2,252 B (~563 tok, 24KB-cap=2,252 B), time=0.012s, facts=2/2

### 7. `grep_symbol` (`fs`) — `grep -rn TargetTool src/`
- `raw`: exit=0, bytes=15,873 B (~3,969 tok, 24KB-cap=15,873 B), time=0.005s, facts=2/2
- `rtk`: exit=0, bytes=2,859 B (~715 tok, 24KB-cap=2,859 B), time=0.04s, facts=2/2
- `tkr`: exit=0, bytes=2,254 B (~564 tok, 24KB-cap=2,254 B), time=0.009s, facts=2/2

### 8. `find_rs` (`fs`) — `find src tests -name *.rs`
- `raw`: exit=0, bytes=1,926 B (~482 tok, 24KB-cap=1,926 B), time=0.004s, facts=2/2
- `rtk`: exit=0, bytes=603 B (~151 tok, 24KB-cap=603 B), time=0.034s, facts=2/2
- `tkr`: exit=0, bytes=1,108 B (~277 tok, 24KB-cap=1,108 B), time=0.007s, facts=2/2

### 9. `ls_la` (`fs`) — `ls -la src/transformer`
- `raw`: exit=0, bytes=1,193 B (~299 tok, 24KB-cap=1,193 B), time=0.006s, facts=2/2
- `rtk`: exit=0, bytes=449 B (~113 tok, 24KB-cap=449 B), time=0.027s, facts=2/2
- `tkr`: exit=0, bytes=276 B (~69 tok, 24KB-cap=276 B), time=0.006s, facts=2/2

### 10. `tree_l2` (`fs`) — `tree -L 2 src`
- `raw`: exit=0, bytes=1,369 B (~343 tok, 24KB-cap=1,369 B), time=0.004s, facts=2/2
- `rtk`: exit=0, bytes=1,344 B (~336 tok, 24KB-cap=1,344 B), time=0.02s, facts=2/2
- `tkr`: exit=0, bytes=553 B (~139 tok, 24KB-cap=553 B), time=0.005s, facts=2/2

### 11. `cargo_test` (`cargo`) — `cargo test --locked --test offline`
- `raw`: exit=0, bytes=18,088 B (~4,522 tok, 24KB-cap=18,088 B), time=0.431s, facts=2/2
- `rtk`: exit=0, bytes=40 B (~10 tok, 24KB-cap=40 B), time=0.438s, facts=1/2 missing=['0 failed']
- `tkr`: exit=0, bytes=126 B (~32 tok, 24KB-cap=126 B), time=0.414s, facts=2/2

### 12. `cargo_clippy` (`cargo`) — `cargo clippy --all-targets --locked -- -D warnings`
- `raw`: exit=0, bytes=72 B (~18 tok, 24KB-cap=72 B), time=0.162s, facts=0/0
- `rtk`: exit=0, bytes=30 B (~8 tok, 24KB-cap=30 B), time=0.125s, facts=0/0
- `tkr`: exit=0, bytes=72 B (~18 tok, 24KB-cap=72 B), time=0.114s, facts=0/0

### 13. `cargo_fmt_check` (`cargo`) — `cargo fmt --all -- --check`
- `raw`: exit=1, bytes=80,773 B (~20,194 tok, 24KB-cap=24,000 B), time=0.627s, facts=0/0
- `rtk`: exit=0, bytes=0 B (~0 tok, 24KB-cap=0 B), time=0.659s, facts=0/0
- `tkr`: exit=1, bytes=4,516 B (~1,129 tok, 24KB-cap=4,516 B), time=0.655s, facts=0/0

### 14. `dedup_cargo_2nd` (`dedup`) — `cargo test --locked --test offline`
- `raw`: exit=0, bytes=18,088 B (~4,522 tok, 24KB-cap=18,088 B), time=0.452s, facts=1/1
- `rtk`: exit=0, bytes=40 B (~10 tok, 24KB-cap=40 B), time=0.418s, facts=1/1
- `tkr`: exit=0, bytes=126 B (~32 tok, 24KB-cap=126 B), time=0.4s, facts=1/1

### 15. `go_test_pass` (`go`) — `go test -count=1 -v ./passpkg/...`
- `raw`: exit=0, bytes=2,300 B (~575 tok, 24KB-cap=2,300 B), time=0.716s, facts=1/1
- `rtk`: exit=0, bytes=33 B (~9 tok, 24KB-cap=33 B), time=0.296s, facts=1/1
- `tkr`: exit=0, bytes=24 B (~6 tok, 24KB-cap=24 B), time=0.284s, facts=1/1

### 16. `go_test_fail` (`go`) — `go test -count=1 -v ./failpkg/...`
- `raw`: exit=1, bytes=136 B (~34 tok, 24KB-cap=136 B), time=0.315s, facts=3/3
- `rtk`: exit=1, bytes=179 B (~45 tok, 24KB-cap=179 B), time=0.287s, facts=3/3
- `tkr`: exit=1, bytes=136 B (~34 tok, 24KB-cap=136 B), time=0.278s, facts=3/3

### 17. `go_test_all` (`go`) — `go test -count=1 ./...`
- `raw`: exit=1, bytes=277 B (~70 tok, 24KB-cap=277 B), time=0.267s, facts=2/2
- `rtk`: exit=1, bytes=288 B (~72 tok, 24KB-cap=288 B), time=0.289s, facts=2/2
- `tkr`: exit=1, bytes=277 B (~70 tok, 24KB-cap=277 B), time=0.267s, facts=2/2

### 18. `go_vet` (`go`) — `go vet ./vetpkg/...`
- `raw`: exit=1, bytes=83 B (~21 tok, 24KB-cap=83 B), time=0.103s, facts=2/2
- `rtk`: exit=1, bytes=83 B (~21 tok, 24KB-cap=83 B), time=0.11s, facts=2/2
- `tkr`: exit=1, bytes=83 B (~21 tok, 24KB-cap=83 B), time=0.093s, facts=2/2

### 19. `pytest_pass` (`python`) — `pytest -v test_pass.py`
- `raw`: exit=0, bytes=2,773 B (~694 tok, 24KB-cap=2,773 B), time=0.596s, facts=1/1
- `rtk`: exit=0, bytes=27 B (~7 tok, 24KB-cap=27 B), time=0.491s, facts=1/1
- `tkr`: exit=0, bytes=19 B (~5 tok, 24KB-cap=19 B), time=0.462s, facts=1/1

### 20. `pytest_fail` (`python`) — `pytest -v test_fail.py`
- `raw`: exit=1, bytes=1,110 B (~278 tok, 24KB-cap=1,110 B), time=0.435s, facts=2/3 missing=['6 == 7']
- `rtk`: exit=1, bytes=218 B (~55 tok, 24KB-cap=218 B), time=0.455s, facts=1/3 missing=['debug_marker_before_assert', '6 == 7']
- `tkr`: exit=1, bytes=244 B (~61 tok, 24KB-cap=244 B), time=0.477s, facts=2/3 missing=['6 == 7']

### 21. `ruff_check` (`python`) — `ruff check --no-cache bad_style.py`
- `raw`: exit=1, bytes=5,036 B (~1,259 tok, 24KB-cap=5,036 B), time=0.022s, facts=3/3
- `rtk`: exit=1, bytes=1,669 B (~418 tok, 24KB-cap=1,669 B), time=0.033s, facts=3/3
- `tkr`: exit=1, bytes=637 B (~160 tok, 24KB-cap=637 B), time=0.017s, facts=3/3

### 22. `ruff_fmt_check` (`python`) — `ruff format --check --no-cache bad_style.py`
- `raw`: exit=1, bytes=1,505 B (~377 tok, 24KB-cap=1,505 B), time=0.016s, facts=1/1
- `rtk`: exit=1, bytes=1,505 B (~377 tok, 24KB-cap=1,505 B), time=0.029s, facts=1/1
- `tkr`: exit=1, bytes=35 B (~9 tok, 24KB-cap=35 B), time=0.017s, facts=1/1

### 23. `node_test_pass` (`jstest`) — `node --test pass.test.mjs`
- `raw`: exit=0, bytes=477 B (~120 tok, 24KB-cap=477 B), time=0.188s, facts=1/1
- `rtk`: exit=0, bytes=482 B (~121 tok, 24KB-cap=482 B), time=0.236s, facts=1/1
- `tkr`: exit=0, bytes=26 B (~7 tok, 24KB-cap=26 B), time=0.161s, facts=1/1

### 24. `node_test_fail` (`jstest`) — `node --test fail.test.mjs`
- `raw`: exit=1, bytes=983 B (~246 tok, 24KB-cap=983 B), time=0.15s, facts=3/3
- `rtk`: exit=1, bytes=983 B (~246 tok, 24KB-cap=983 B), time=0.184s, facts=3/3
- `tkr`: exit=1, bytes=437 B (~110 tok, 24KB-cap=437 B), time=0.141s, facts=3/3

### 25. `bun_test_pass` (`jstest`) — `bun test bun_pass.test.js`
- `raw`: exit=0, bytes=503 B (~126 tok, 24KB-cap=503 B), time=0.099s, facts=1/1
- `rtk`: exit=0, bytes=70 B (~18 tok, 24KB-cap=70 B), time=0.035s, facts=1/1
- `tkr`: exit=0, bytes=83 B (~21 tok, 24KB-cap=83 B), time=0.02s, facts=1/1

### 26. `bun_test_fail` (`jstest`) — `bun test bun_fail.test.js`
- `raw`: exit=1, bytes=587 B (~147 tok, 24KB-cap=587 B), time=0.019s, facts=2/2
- `rtk`: exit=1, bytes=297 B (~75 tok, 24KB-cap=297 B), time=0.042s, facts=1/2 missing=['bun_debug_marker_77']
- `tkr`: exit=1, bytes=587 B (~147 tok, 24KB-cap=587 B), time=0.02s, facts=2/2

### 27. `ninja_build` (`cpp`) — `ninja -C build`
- `raw`: exit=0, bytes=2,186 B (~547 tok, 24KB-cap=2,186 B), time=0.124s, facts=1/1
- `rtk`: exit=0, bytes=2,186 B (~547 tok, 24KB-cap=2,186 B), time=0.1s, facts=1/1
- `tkr`: exit=0, bytes=124 B (~31 tok, 24KB-cap=124 B), time=0.059s, facts=1/1

### 28. `ctest_fail` (`cpp`) — `ctest --test-dir build --output-on-failure`
- `raw`: exit=8, bytes=1,823 B (~456 tok, 24KB-cap=1,823 B), time=0.066s, facts=2/2
- `rtk`: exit=8, bytes=189 B (~48 tok, 24KB-cap=189 B), time=0.071s, facts=2/2
- `tkr`: exit=8, bytes=114 B (~29 tok, 24KB-cap=114 B), time=0.051s, facts=2/2

### 29. `ctest_verbose` (`cpp`) — `ctest --test-dir build -V`
- `raw`: exit=8, bytes=4,515 B (~1,129 tok, 24KB-cap=4,515 B), time=0.051s, facts=2/2
- `rtk`: exit=8, bytes=4,515 B (~1,129 tok, 24KB-cap=4,515 B), time=0.071s, facts=2/2
- `tkr`: exit=8, bytes=435 B (~109 tok, 24KB-cap=435 B), time=0.055s, facts=2/2

### 30. `docker_info` (`docker`) — `docker info`
- `raw`: exit=0, bytes=1,553 B (~389 tok, 24KB-cap=1,553 B), time=0.182s, facts=1/1
- `rtk`: exit=0, bytes=1,553 B (~389 tok, 24KB-cap=1,553 B), time=0.1s, facts=1/1
- `tkr`: exit=0, bytes=1,063 B (~266 tok, 24KB-cap=1,063 B), time=0.091s, facts=1/1

### 31. `docker_info_json` (`docker`) — `docker info --format json`
- `raw`: exit=0, bytes=10,423 B (~2,606 tok, 24KB-cap=10,423 B), time=0.091s, facts=1/1
- `rtk`: exit=0, bytes=10,423 B (~2,606 tok, 24KB-cap=10,423 B), time=0.109s, facts=1/1
- `tkr`: exit=0, bytes=2,725 B (~682 tok, 24KB-cap=2,725 B), time=0.096s, facts=1/1

### 32. `docker_images` (`docker`) — `docker images`
- `raw`: exit=0, bytes=680 B (~170 tok, 24KB-cap=680 B), time=0.102s, facts=1/1
- `rtk`: exit=0, bytes=143 B (~36 tok, 24KB-cap=143 B), time=0.19s, facts=1/1
- `tkr`: exit=0, bytes=166 B (~42 tok, 24KB-cap=166 B), time=0.084s, facts=1/1

### 33. `gh_api_repo` (`gh`) — `gh api repos/BurntSushi/ripgrep`
- `raw`: exit=0, bytes=5,485 B (~1,372 tok, 24KB-cap=5,485 B), time=5.78s, facts=2/2
- `rtk`: exit=0, bytes=5,485 B (~1,372 tok, 24KB-cap=5,485 B), time=0.717s, facts=2/2
- `tkr`: exit=0, bytes=1,433 B (~359 tok, 24KB-cap=1,433 B), time=0.655s, facts=2/2

### 34. `gh_issue_view` (`gh`) — `gh issue view 2351 -R asyncapi/generator`
- `raw`: exit=0, bytes=3,303 B (~826 tok, 24KB-cap=3,303 B), time=1.22s, facts=1/1
- `rtk`: exit=0, bytes=3,363 B (~841 tok, 24KB-cap=3,363 B), time=0.96s, facts=1/1
- `tkr`: exit=0, bytes=3,185 B (~797 tok, 24KB-cap=3,185 B), time=1.071s, facts=1/1

### 35. `gh_release_view` (`gh`) — `gh release view 14.1.0 -R BurntSushi/ripgrep`
- `raw`: exit=0, bytes=2,976 B (~744 tok, 24KB-cap=2,976 B), time=0.68s, facts=1/1
- `rtk`: exit=0, bytes=2,976 B (~744 tok, 24KB-cap=2,976 B), time=0.657s, facts=1/1
- `tkr`: exit=0, bytes=1,420 B (~355 tok, 24KB-cap=1,420 B), time=0.587s, facts=1/1

### 36. `curl_docs_html` (`web`) — `curl -sL https://docs.rs/serde/latest/serde/`
- `raw`: exit=0, bytes=18,972 B (~4,743 tok, 24KB-cap=18,972 B), time=1.02s, facts=2/2
- `rtk`: exit=0, bytes=18,973 B (~4,744 tok, 24KB-cap=18,973 B), time=0.154s, facts=2/2
- `tkr`: exit=0, bytes=5,491 B (~1,373 tok, 24KB-cap=5,491 B), time=0.571s, facts=2/2

### 37. `curl_json_api` (`web`) — `curl -sL https://api.github.com/repos/rust-lang/rust`
- `raw`: exit=0, bytes=6,839 B (~1,710 tok, 24KB-cap=6,839 B), time=0.475s, facts=1/2 missing=['master']
- `rtk`: exit=0, bytes=6,839 B (~1,710 tok, 24KB-cap=6,839 B), time=0.145s, facts=1/2 missing=['master']
- `tkr`: exit=0, bytes=1,528 B (~382 tok, 24KB-cap=1,528 B), time=0.13s, facts=1/2 missing=['master']

### 38. `wget_html` (`web`) — `wget -qO- https://www.rust-lang.org/`
- `raw`: exit=0, bytes=18,595 B (~4,649 tok, 24KB-cap=18,595 B), time=0.924s, facts=1/1
- `rtk`: exit=0, bytes=18,595 B (~4,649 tok, 24KB-cap=18,595 B), time=0.495s, facts=1/1
- `tkr`: exit=0, bytes=3,396 B (~849 tok, 24KB-cap=3,396 B), time=0.428s, facts=1/1
