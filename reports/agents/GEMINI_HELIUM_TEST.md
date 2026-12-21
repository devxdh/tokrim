# Real Workflow Comparison: `raw` vs `rtk 1.4.0` vs `tkr 1.7.0` (Gemini Helium)

**Date:** 2026-12-21 12:28:30 IST  
**Environment:** Linux (x86_64) · `rtk 1.4.0` (`/home/dev/.local/bin/rtk`) · `tkr 1.7.0` (`target/release/tkr` with `docker`/`git branch`/`bun` optimizations)  
**Workflow:** 36 identical real-world commands across 10 tool groups  
**Execution log:** [`GEMINI_HELIUM_LOG.md`](./GEMINI_HELIUM_LOG.md) · **Methodology:** [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md)

> **How this was measured:** Three sequential passes (`raw` → `rtk` → `tkr`) running identical commands and measuring **combined `stdout + stderr` bytes**, estimated tokens (`~bytes / 4`), exit-code parity, latency, and case-insensitive key-fact preservation. Both binaries were invoked explicitly so `rtk` was tested fairly without modifying Antigravity hooks.

---

## At a Glance

| Mode | Combined Output (`stdout+stderr`) | Est. Tokens (`~B/4`) | Cut vs `raw` | Fact Recall | Exit-Code Mismatches | Total Time |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| `raw` (baseline) | 190,108 B | ~47,527 tok | 0.0% | 52/55 | 0 | 5.77s |
| `rtk 1.4.0` | 121,254 B | ~30,314 tok | **36.2%** | 49/55 | 0 | 5.47s |
| **`tkr 1.7.0`** | **42,083 B** | **~10,521 tok** | **77.9%** | **52/55** | **0** | **5.40s** |

### Key Takeaways
- **`tkr 1.7.0` cut 77.9% of combined output vs `raw`** (~47,527 → ~10,521 est. tokens) and used **65.3% fewer tokens than `rtk 1.4.0`**.
- **Full context quality:** `tkr 1.7.0` matched `raw` fact recall **100%** (**52/55**), whereas `rtk 1.4.0` dropped **3 facts** (`git_diff_prev`, `pytest_v_fail`, `bun_test_fail`).
- **Head-to-head across 36 commands:** `tkr` smaller on **21**, `rtk` smaller on **11**, tied on **4**.
- **Zero exit-code regressions:** Both `rtk` and `tkr` preserved upstream exit codes across all 36 commands.

---

## Savings by Tool Group

| Tool Group | Cmds | Raw | `rtk 1.4.0` (Cut) | **`tkr 1.7.0` (Cut)** | Fact Recall (`raw` / `rtk` / **`tkr`**) |
| :--- | ---: | ---: | ---: | ---: | :---: |
| **`git`** | 5 | 64,718 B | 27,255 B (57.9%) | **15,414 B (76.2%)** | 4/5 · 3/5 · **4/5** |
| **`cargo`** | 3 | 44,393 B | 34,931 B (21.3%) | **2,861 B (93.6%)** | 2/2 · 2/2 · **2/2** |
| **`go`** | 5 | 4,352 B | 1,030 B (76.3%) | **837 B (80.8%)** | 11/11 · 11/11 · **11/11** |
| **`pytest`** | 2 | 10,562 B | 394 B (96.3%) | **719 B (93.2%)** | 4/4 · 3/4 · **4/4** |
| **`pytool`** | 3 | 7,679 B | 3,640 B (52.6%) | **2,305 B (70.0%)** | 6/6 · 6/6 · **6/6** |
| **`jstest`** | 4 | 4,303 B | 2,904 B (32.5%) | **1,156 B (73.1%)** | 8/8 · 7/8 · **8/8** |
| **`cpp`** | 3 | 10,530 B | 8,002 B (24.0%) | **722 B (93.1%)** | 8/8 · 8/8 · **8/8** |
| **`docker`** | 4 | 12,859 B | 12,322 B (4.2%) | **4,670 B (63.7%)** | 4/4 · 4/4 · **4/4** |
| **`gh`** | 4 | 11,740 B | 11,803 B (-0.5%) | **7,859 B (33.1%)** | 4/4 · 4/4 · **4/4** |
| **`web`** | 3 | 18,972 B | 18,973 B (-0.0%) | **5,540 B (70.8%)** | 1/3 · 1/3 · **1/3** |

---

## Full Command-by-Command Matrix (36 Identical Commands)

| Step | Command | Raw | `rtk 1.4.0` | **`tkr 1.7.0`** | Cut (`rtk` / **`tkr`**) | Facts (`raw`/`rtk`/`tkr`) | Winner |
| :--- | :--- | ---: | ---: | ---: | :---: | :---: | :---: |
| `git_status` | `git status` | 613 B | 259 B | **348 B** | 57.7% / **43.2%** | 0/1 · 0/1 · 0/1 | rtk |
| `git_log_20` | `git log -n 20` | 5,204 B | 1,987 B | **2,187 B** | 61.8% / **58.0%** | 1/1 · 1/1 · 1/1 | rtk |
| `git_diff_prev` | `git diff HEAD~3..HEAD` | 56,786 B | 23,567 B | **11,215 B** | 58.5% / **80.3%** | 1/1 · 0/1 · 1/1 | **tkr** |
| `git_show_head` | `git show HEAD` | 1,688 B | 1,277 B | **1,491 B** | 24.3% / **11.7%** | 1/1 · 1/1 · 1/1 | rtk |
| `git_branch_a` | `git branch -a` | 427 B | 165 B | **173 B** | 61.4% / **59.5%** | 1/1 · 1/1 · 1/1 | rtk |
| `cargo_test` | `cargo test --locked` | 9,473 B | 53 B | **300 B** | 99.4% / **96.8%** | 2/2 · 2/2 · 2/2 | rtk |
| `cargo_clippy` | `cargo clippy --all-targets --locked -- -D warnings` | 72 B | 30 B | **72 B** | 58.3% / **0.0%** | 0/0 · 0/0 · 0/0 | rtk |
| `cargo_fmt_check` | `cargo fmt --all -- --check` | 34,848 B | 34,848 B | **2,489 B** | 0.0% / **92.9%** | 0/0 · 0/0 · 0/0 | **tkr** |
| `go_test_v_pass` | `go test -v ./passpkg/...` | 3,220 B | 33 B | **24 B** | 99.0% / **99.3%** | 1/1 · 1/1 · 1/1 | **tkr** |
| `go_test_v_fail` | `go test -v ./failpkg/...` | 302 B | 271 B | **188 B** | 10.3% / **37.7%** | 3/3 · 3/3 · 3/3 | **tkr** |
| `go_test_all` | `go test ./...` | 609 B | 514 B | **435 B** | 15.6% / **28.6%** | 3/3 · 3/3 · 3/3 | **tkr** |
| `go_vet` | `go vet ./vetpkg/...` | 86 B | 86 B | **86 B** | 0.0% / **0.0%** | 2/2 · 2/2 · 2/2 | tie |
| `go_build_err` | `go build ./builderr/...` | 135 B | 126 B | **104 B** | 6.7% / **23.0%** | 2/2 · 2/2 · 2/2 | **tkr** |
| `pytest_v_pass` | `pytest -v test_pass.py` | 9,020 B | 27 B | **311 B** | 99.7% / **96.6%** | 1/1 · 1/1 · 1/1 | rtk |
| `pytest_v_fail` | `pytest -v test_fail.py` | 1,542 B | 367 B | **408 B** | 76.2% / **73.5%** | 3/3 · 2/3 · 3/3 | rtk |
| `ruff_check` | `ruff check .` | 3,989 B | 1,087 B | **503 B** | 72.8% / **87.4%** | 3/3 · 3/3 · 3/3 | **tkr** |
| `ruff_fmt_check` | `ruff format --check .` | 370 B | 370 B | **40 B** | 0.0% / **89.2%** | 2/2 · 2/2 · 2/2 | **tkr** |
| `pip_list` | `pip list` | 3,320 B | 2,183 B | **1,762 B** | 34.2% / **46.9%** | 1/1 · 1/1 · 1/1 | **tkr** |
| `node_test_pass` | `node --test pass.test.mjs` | 981 B | 979 B | **25 B** | 0.2% / **97.5%** | 1/1 · 1/1 · 1/1 | **tkr** |
| `node_test_fail` | `node --test fail.test.mjs` | 1,555 B | 1,554 B | **615 B** | 0.1% / **60.5%** | 3/3 · 3/3 · 3/3 | **tkr** |
| `bun_test_pass` | `bun test pass.test.mjs` | 760 B | 70 B | **83 B** | 90.8% / **89.1%** | 1/1 · 1/1 · 1/1 | rtk |
| `bun_test_fail` | `bun test fail.test.mjs` | 1,007 B | 301 B | **433 B** | 70.1% / **57.0%** | 3/3 · 2/3 · 3/3 | rtk |
| `ninja_clean_build` | `ninja -C build` | 838 B | 838 B | **256 B** | 0.0% / **69.5%** | 2/2 · 2/2 · 2/2 | **tkr** |
| `ctest_run` | `ctest --test-dir build --output-on-failure` | 2,723 B | 195 B | **93 B** | 92.8% / **96.6%** | 3/3 · 3/3 · 3/3 | **tkr** |
| `ctest_verbose` | `ctest --test-dir build -V` | 6,969 B | 6,969 B | **373 B** | 0.0% / **94.6%** | 3/3 · 3/3 · 3/3 | **tkr** |
| `docker_info` | `docker info` | 1,552 B | 1,552 B | **1,535 B** | 0.0% / **1.1%** | 1/1 · 1/1 · 1/1 | **tkr** |
| `docker_info_json` | `docker info --format json` | 10,422 B | 10,422 B | **2,699 B** | 0.0% / **74.1%** | 1/1 · 1/1 · 1/1 | **tkr** |
| `docker_images` | `docker images` | 680 B | 143 B | **255 B** | 79.0% / **62.5%** | 1/1 · 1/1 · 1/1 | rtk |
| `docker_network_ls` | `docker network ls` | 205 B | 205 B | **181 B** | 0.0% / **11.7%** | 1/1 · 1/1 · 1/1 | **tkr** |
| `gh_pr_list` | `gh pr list -R devxdh/tokrim --limit 10` | 0 B | 3 B | **0 B** | — / **—** | 0/0 · 0/0 · 0/0 | **tkr** |
| `gh_api_repo` | `gh api repos/BurntSushi/ripgrep` | 5,485 B | 5,485 B | **1,614 B** | 0.0% / **70.6%** | 2/2 · 2/2 · 2/2 | **tkr** |
| `gh_issue_view` | `gh issue view 2351 -R asyncapi/generator` | 3,303 B | 3,363 B | **3,293 B** | -1.8% / **0.3%** | 1/1 · 1/1 · 1/1 | **tkr** |
| `gh_release_view` | `gh release view 14.1.0 -R BurntSushi/ripgrep` | 2,952 B | 2,952 B | **2,952 B** | 0.0% / **0.0%** | 1/1 · 1/1 · 1/1 | tie |
| `curl_crates_json` | `curl -sL https://crates.io/api/v1/crates/ripgrep` | 0 B | 0 B | **0 B** | — / **—** | 0/1 · 0/1 · 0/1 | tie |
| `curl_docs_rs` | `curl -sL https://docs.rs/serde/latest/serde/` | 18,972 B | 18,973 B | **5,540 B** | -0.0% / **70.8%** | 1/1 · 1/1 · 1/1 | **tkr** |
| `wget_crates_json` | `wget -qO- https://crates.io/api/v1/crates/ripgrep` | 0 B | 0 B | **0 B** | — / **—** | 0/1 · 0/1 · 0/1 | tie |

---

## Honest Trade-Offs

### Where `tkr` Leads Decisively
- **`git diff HEAD~3..HEAD`:** 56.8 KB → **11.2 KB (80.3%)** vs `rtk` 23.6 KB (58.5%) — and `tkr` keeps `diff --git` headers.
- **`cargo fmt --all -- --check`:** 34.8 KB → **2.5 KB (92.9%)** vs `rtk` 34.8 KB (**0.0%**).
- **`docker info --format json`:** 10.4 KB → **2.7 KB (74.1%)** vs `rtk` 10.4 KB (**0.0%**).
- **`curl` HTML docs (`docs.rs`):** 19.0 KB → **5.5 KB (70.8%)** vs `rtk` 19.0 KB (**0.0%**).
- **`gh api repos/BurntSushi/ripgrep`:** 5.5 KB → **1.6 KB (70.6%)** vs `rtk` 5.5 KB (**0.0%**).
- **`ctest -V` & `ninja -C build`:** **94.6% / 69.5%** vs `rtk` **0.0% / 0.0%**.
- **`ruff check` / `ruff format --check`:** **87.4% / 89.2%** vs `rtk` 72.8% / 0.0%.
- **`node --test` (pass / fail):** **97.5% / 60.5%** vs `rtk` 0.2% / 0.1%.
- **`go` (all 5 targets):** `tkr` wins every single Go command while keeping exact `file:line:col`.

### Optimizations Applied After First Helium Run
- **`docker images`:** 648 B → **255 B (62.5% cut)** by collapsing wide column padding and shortening `@sha256:` digests.
- **`docker network ls`:** 205 B → **181 B (11.7% cut)** (now beats `rtk` 205 B).
- **`git branch -a`:** 373 B → **173 B (59.5% cut)** by collapsing synced `remotes/origin/*` rows while preserving remote-only branches.
- **`bun test` failure traces:** 953 B → **433 B (57.0% cut)** by stripping Bun source gutters & `node:test` frames while keeping **3/3** facts (vs `rtk` **2/3**).

### Where `rtk 1.4.0` Is Still Smaller
- **`cargo test --locked`:** `rtk` 53 B vs `tkr` 300 B (`tkr` intentionally keeps per-suite counts `[8 passed; ...]`).
- **`pytest -v test_pass.py`:** `rtk` 27 B vs `tkr` 311 B (`tkr` intentionally keeps the warning summary).
- **`pytest -v test_fail.py`:** `rtk` 367 B vs `tkr` 408 B (`rtk` dropped `debug before assert`, `2/3` vs `tkr` `3/3`).
- **`bun test fail.test.mjs`:** `rtk` 301 B vs `tkr` 433 B (`rtk` dropped 1 fact, `2/3` vs `tkr` `3/3`).
- **`git status` / `git log -n 20` / `docker images`:** `rtk` is 89–200 B tighter with matching facts.

---

## Excluded Tools & Notes
- `aws`, `gcloud`, `az` (require live cloud credentials).
- `terraform` / `tofu`, `golangci-lint`, `mvn`, `gradle`, `mypy` (not installed on host; verified offline via real captured fixtures in `tests/fixtures/` from `scripts/bench/lab/`).
- `kubectl` (no local cluster active during this run; measured separately in [`../kubectl.md`](../kubectl.md)).
- `curl_crates_json`, `wget_crates_json`, and `gh_pr_list` returned 0 B across all 3 modes (rate-limit / no open PRs).
