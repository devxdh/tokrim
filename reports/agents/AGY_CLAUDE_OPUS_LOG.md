# Chronological Execution Log: `raw` vs `rtk 1.4.0` vs `tkr 1.22.0` (Antigravity / Claude Opus 5.5)

**Date:** 2026-12-24 13:31:44 IST  
**Binaries:** `rtk 1.4.0` (`/home/dev/.local/bin/rtk`) · `tkr 1.22.0` (`/home/dev/.cargo/bin/tkr`)

## `git_status` — `git status`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 394 B | ~99 | 0.01s | 0/1 | `fix/update-spinner` |
| `rtk` | 0 | 102 B | ~26 | 0.03s | 0/1 | `fix/update-spinner` |
| `tkr` | 0 | 143 B | ~36 | 0.01s | 0/1 | `fix/update-spinner` |

## `git_log_20` — `git log -n 20`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 4,520 B | ~1,130 | 0.01s | 0/2 | `deaabb3`, `parallel modes` |
| `rtk` | 0 | 1,793 B | ~449 | 0.02s | 0/2 | `deaabb3`, `parallel modes` |
| `tkr` | 0 | 1,836 B | ~459 | 0.01s | 0/2 | `deaabb3`, `parallel modes` |

## `git_diff_range` — `git diff HEAD~3..HEAD`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 232,643 B | ~58,161 | 0.04s | 2/2 | — |
| `rtk` | 0 | 32,961 B | ~8,241 | 0.05s | 1/2 | `render_readme_agent_eval` |
| `tkr` | 0 | 11,418 B | ~2,855 | 0.03s | 1/2 | `render_readme_agent_eval` |

## `git_show_head` — `git show HEAD`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 1,605 B | ~402 | 0.01s | 0/2 | `deaabb3`, `render_readme_bench_table` |
| `rtk` | 0 | 1,307 B | ~327 | 0.03s | 0/2 | `deaabb3`, `render_readme_bench_table` |
| `tkr` | 0 | 1,054 B | ~264 | 0.01s | 0/2 | `deaabb3`, `render_readme_bench_table` |

## `git_branch_a` — `git branch -a`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 181 B | ~46 | 0.00s | 2/2 | — |
| `rtk` | 0 | 102 B | ~26 | 0.02s | 2/2 | — |
| `tkr` | 0 | 109 B | ~28 | 0.01s | 2/2 | — |

## `git_diff_wt` — `git diff`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 6,453 B | ~1,614 | 0.01s | 1/1 | — |
| `rtk` | 0 | 6,336 B | ~1,584 | 0.03s | 1/1 | — |
| `tkr` | 0 | 6,219 B | ~1,555 | 0.01s | 1/1 | — |

## `rg_symbol` — `rg -n TargetTool src/`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 15,697 B | ~3,925 | 0.01s | 2/2 | — |
| `rtk` | 0 | 2,707 B | ~677 | 0.05s | 2/2 | — |
| `tkr` | 0 | 2,101 B | ~526 | 0.01s | 2/2 | — |

## `grep_symbol` — `grep -rn TargetTool src/`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 15,697 B | ~3,925 | 0.00s | 2/2 | — |
| `rtk` | 0 | 2,707 B | ~677 | 0.04s | 2/2 | — |
| `tkr` | 0 | 2,103 B | ~526 | 0.01s | 2/2 | — |

## `find_rs` — `find src tests -name *.rs`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 1,212 B | ~303 | 0.00s | 2/2 | — |
| `rtk` | 0 | 647 B | ~162 | 0.03s | 0/2 | `src/audit.rs`, `tests/audit_tests.rs` |
| `tkr` | 0 | 761 B | ~191 | 0.01s | 0/2 | `src/audit.rs`, `tests/audit_tests.rs` |

## `ls_la` — `ls -la src/transformer`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 1,091 B | ~273 | 0.00s | 2/2 | — |
| `rtk` | 0 | 404 B | ~101 | 0.02s | 2/2 | — |
| `tkr` | 0 | 248 B | ~62 | 0.01s | 2/2 | — |

## `tree_l2` — `tree -L 2 src`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 1,152 B | ~288 | 0.00s | 2/2 | — |
| `rtk` | 0 | 1,127 B | ~282 | 0.02s | 2/2 | — |
| `tkr` | 0 | 456 B | ~114 | 0.00s | 2/2 | — |

## `cargo_test` — `cargo test --locked`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 101 | 4,914 B | ~1,229 | 6.82s | 2/2 | — |
| `rtk` | 0 | 53 B | ~14 | 0.81s | 1/2 | `0 failed` |
| `tkr` | 0 | 270 B | ~68 | 0.77s | 2/2 | — |

## `cargo_clippy` — `cargo clippy --all-targets --locked -- -D warnings`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 128 B | ~32 | 3.55s | 0/0 | — |
| `rtk` | 0 | 30 B | ~8 | 0.11s | 0/0 | — |
| `tkr` | 0 | 11 B | ~3 | 0.09s | 0/0 | — |

## `cargo_fmt_check` — `cargo fmt --all -- --check`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 1 | 60,956 B | ~15,239 | 0.51s | 0/0 | — |
| `rtk` | 1 | 60,956 B | ~15,239 | 0.51s | 0/0 | — |
| `tkr` | 1 | 3,633 B | ~909 | 0.50s | 0/0 | — |

## `dedup_cargo_test_2nd` — `cargo test --locked`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 101 | 4,858 B | ~1,215 | 0.12s | 1/1 | — |
| `rtk` | 0 | 53 B | ~14 | 0.79s | 1/1 | — |
| `tkr` | 0 | 86 B | ~22 | 0.77s | 0/1 | `passed` |

## `pytest_pass` — `pytest -v test_pass.py`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 604 B | ~151 | 0.52s | 1/1 | — |
| `rtk` | 0 | 26 B | ~7 | 0.47s | 1/1 | — |
| `tkr` | 0 | 18 B | ~5 | 0.45s | 1/1 | — |

## `pytest_fail` — `pytest -v test_fail.py`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 1 | 1,221 B | ~306 | 0.47s | 4/4 | — |
| `rtk` | 1 | 227 B | ~57 | 0.48s | 3/4 | `DEBUG_TOKEN_42` |
| `tkr` | 1 | 328 B | ~82 | 0.45s | 4/4 | — |

## `ruff_check` — `ruff check --no-cache app.py`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 1 | 1,181 B | ~296 | 0.05s | 3/3 | — |
| `rtk` | 1 | 487 B | ~122 | 0.03s | 3/3 | — |
| `tkr` | 1 | 316 B | ~79 | 0.02s | 3/3 | — |

## `ruff_format_check` — `ruff format --check --no-cache app.py`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 1 | 197 B | ~50 | 0.02s | 1/1 | — |
| `rtk` | 1 | 197 B | ~50 | 0.03s | 1/1 | — |
| `tkr` | 1 | 29 B | ~8 | 0.02s | 1/1 | — |

## `go_test_pass` — `go test -count=1 -v ./passpkg/...`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 392 B | ~98 | 6.51s | 1/1 | — |
| `rtk` | 0 | 32 B | ~8 | 0.22s | 0/1 | `ok` |
| `tkr` | 0 | 23 B | ~6 | 0.19s | 1/1 | — |

## `go_test_fail` — `go test -count=1 -v ./failpkg/...`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 1 | 178 B | ~45 | 0.23s | 3/3 | — |
| `rtk` | 1 | 170 B | ~43 | 0.22s | 3/3 | — |
| `tkr` | 1 | 101 B | ~26 | 0.19s | 3/3 | — |

## `go_vet` — `go vet ./vetpkg/...`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 1 | 70 B | ~18 | 0.91s | 2/2 | — |
| `rtk` | 1 | 70 B | ~18 | 0.09s | 2/2 | — |
| `tkr` | 1 | 70 B | ~18 | 0.07s | 2/2 | — |

## `go_build_err` — `go build ./buildpkg/`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 1 | 62 B | ~16 | 0.02s | 0/2 | `undefined: missingFn`, `main.go` |
| `rtk` | 1 | 62 B | ~16 | 0.04s | 0/2 | `undefined: missingFn`, `main.go` |
| `tkr` | 1 | 62 B | ~16 | 0.02s | 0/2 | `undefined: missingFn`, `main.go` |

## `node_test` — `node --test`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 1 | 869 B | ~218 | 0.17s | 3/3 | — |
| `rtk` | 1 | 871 B | ~218 | 0.17s | 3/3 | — |
| `tkr` | 1 | 449 B | ~113 | 0.13s | 1/3 | `fail 1`, `pass 2` |

## `bun_test` — `bun test`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 1 | 589 B | ~148 | 0.10s | 3/3 | — |
| `rtk` | 1 | 296 B | ~74 | 0.04s | 2/3 | `BUN_LOG_TRACE` |
| `tkr` | 1 | 247 B | ~62 | 0.02s | 3/3 | — |

## `ninja_build` — `ninja -C build`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 566 B | ~142 | 0.06s | 2/2 | — |
| `rtk` | 0 | 566 B | ~142 | 0.10s | 2/2 | — |
| `tkr` | 0 | 113 B | ~29 | 0.05s | 2/2 | — |

## `ctest_fail` — `ctest --test-dir build --output-on-failure`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 8 | 418 B | ~105 | 0.03s | 3/3 | — |
| `rtk` | 8 | 144 B | ~36 | 0.03s | 2/3 | `50% tests passed` |
| `tkr` | 8 | 86 B | ~22 | 0.02s | 2/3 | `50% tests passed` |

## `docker_info` — `docker info`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 1,553 B | ~389 | 0.17s | 2/2 | — |
| `rtk` | 0 | 1,553 B | ~389 | 0.08s | 2/2 | — |
| `tkr` | 0 | 1,063 B | ~266 | 0.06s | 2/2 | — |

## `docker_images` — `docker images`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 680 B | ~170 | 0.07s | 2/2 | — |
| `rtk` | 0 | 143 B | ~36 | 0.14s | 2/2 | — |
| `tkr` | 0 | 166 B | ~42 | 0.06s | 2/2 | — |

## `docker_ps_a` — `docker ps -a`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 71 B | ~18 | 0.03s | 0/1 | `tokrim-lab` |
| `rtk` | 0 | 20 B | ~5 | 0.06s | 0/1 | `tokrim-lab` |
| `tkr` | 0 | 13 B | ~4 | 0.03s | 0/1 | `tokrim-lab` |

## `gh_pr_list` — `gh pr list -R cli/cli --limit 10`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 1,228 B | ~307 | 0.71s | 0/1 | `#` |
| `rtk` | 0 | 740 B | ~185 | 0.92s | 1/1 | — |
| `tkr` | 0 | 1,208 B | ~302 | 0.70s | 0/1 | `#` |

## `gh_api_repo` — `gh api repos/BurntSushi/ripgrep`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 5,485 B | ~1,372 | 0.72s | 2/2 | — |
| `rtk` | 0 | 5,485 B | ~1,372 | 0.83s | 2/2 | — |
| `tkr` | 0 | 1,407 B | ~352 | 0.71s | 2/2 | — |

## `gh_issue_view` — `gh issue view 2351 -R asyncapi/generator`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 3,303 B | ~826 | 1.43s | 1/1 | — |
| `rtk` | 0 | 3,363 B | ~841 | 1.14s | 1/1 | — |
| `tkr` | 0 | 3,185 B | ~797 | 1.21s | 1/1 | — |

## `gh_release_view` — `gh release view 14.1.0 -R BurntSushi/ripgrep`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 2,976 B | ~744 | 0.72s | 1/1 | — |
| `rtk` | 0 | 2,976 B | ~744 | 0.67s | 1/1 | — |
| `tkr` | 0 | 1,420 B | ~355 | 0.66s | 1/1 | — |

## `curl_docs_html` — `curl -sL https://docs.rs/serde/latest/serde/`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 18,972 B | ~4,743 | 0.41s | 2/2 | — |
| `rtk` | 0 | 18,973 B | ~4,744 | 0.39s | 2/2 | — |
| `tkr` | 0 | 5,465 B | ~1,367 | 0.13s | 2/2 | — |

## `curl_json_api` — `curl -s https://api.github.com/repos/rust-lang/rust`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 6,839 B | ~1,710 | 0.60s | 2/2 | — |
| `rtk` | 0 | 6,839 B | ~1,710 | 0.15s | 2/2 | — |
| `tkr` | 0 | 1,502 B | ~376 | 0.13s | 2/2 | — |

## `wget_html` — `wget -qO- https://www.rust-lang.org/`

| Mode | Exit | Bytes | Est. Tokens | Latency | Facts | Missing |
| :--- | ---: | ---: | ---: | ---: | :---: | :--- |
| `raw` | 0 | 18,595 B | ~4,649 | 0.51s | 2/2 | — |
| `rtk` | 0 | 18,595 B | ~4,649 | 0.51s | 2/2 | — |
| `tkr` | 0 | 3,370 B | ~843 | 0.45s | 2/2 | — |
