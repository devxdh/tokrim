# Gemini Helium Workflow Execution Log

**Date:** 2026-12-21 12:28:30 IST  
**Report:** [`GEMINI_HELIUM_TEST.md`](./GEMINI_HELIUM_TEST.md)  
**Binaries:** `raw` · `rtk 1.4.0` (`/home/dev/.local/bin/rtk`) · `tkr 1.7.0` (`target/release/tkr`)  

Chronological trace of all 36 identical commands across `raw`, `rtk 1.4.0`, and `tkr 1.7.0` (including exit codes, `stdout`/`stderr` byte sizes, latency, missing facts, and output previews).

---

## Pass: `raw (bare upstream)`

1. **`git_status`** (`git status` in `/home/dev/projects/dens`) — rc=`0` · stdout=`613 B` · stderr=`0 B` · total=`613 B` (~153.2 tok) · `2.9 ms` · facts=`0/1` | missing: `main`
   > On branch feat/agent-compare-and-opts
   > Changes not staged for commit:
   >   (use "git add <file>..." to update what will be committed)
   >   (use "git restore <file>..." to discard changes in working directory)
   > 	modified:   src/transformer/jstest.rs
2. **`git_log_20`** (`git log -n 20` in `/home/dev/projects/dens`) — rc=`0` · stdout=`5,204 B` · stderr=`0 B` · total=`5,204 B` (~1301.0 tok) · `2.3 ms` · facts=`1/1`
   > commit 97ee467c91a7c8d507531d1362121716acb3d1d2
   > Author: github-actions[bot] <41898282+github-actions[bot]@users.noreply.github.com>
   > Date:   Mon Dec 21 12:09:52 2026 +0530
   > 
   >     chore(main): release 1.7.0 (#76)
   >     
   >     Co-authored-by: github
3. **`git_diff_prev`** (`git diff HEAD~3..HEAD` in `/home/dev/projects/dens`) — rc=`0` · stdout=`56,786 B` · stderr=`0 B` · total=`56,786 B` (~14196.5 tok) · `7.0 ms` · facts=`1/1`
   > diff --git a/.release-please-manifest.json b/.release-please-manifest.json
   > index 0d1bebe..64e0684 100644
   > --- a/.release-please-manifest.json
   > +++ b/.release-please-manifest.json
   > @@ -1,3 +1,3 @@
   >  {
   > -  ".": "1.6.0"
   > +  ".": "1.7.0"
   >  }
   > diff --gi
4. **`git_show_head`** (`git show HEAD` in `/home/dev/projects/dens`) — rc=`0` · stdout=`1,688 B` · stderr=`0 B` · total=`1,688 B` (~422.0 tok) · `2.2 ms` · facts=`1/1`
   > commit 97ee467c91a7c8d507531d1362121716acb3d1d2
   > Author: github-actions[bot] <41898282+github-actions[bot]@users.noreply.github.com>
   > Date:   Mon Dec 21 12:09:52 2026 +0530
   > 
   >     chore(main): release 1.7.0 (#76)
   >     
   >     Co-authored-by: github
5. **`git_branch_a`** (`git branch -a` in `/home/dev/projects/dens`) — rc=`0` · stdout=`427 B` · stderr=`0 B` · total=`427 B` (~106.8 tok) · `2.2 ms` · facts=`1/1`
   > docs/sync-v1.5-tools
   > * feat/agent-compare-and-opts
   >   feat/infra-build-tools
   >   feat/stats-ui
   >   feat/tokrim-lab-fixtures
   >   fix/accuracy-and-jsdiag-delegation
   >   main
   >   remotes/origin/HEAD -> origin/main
   >   remotes/origin/docs/sync-v1.5-tools
6. **`cargo_test`** (`cargo test --locked` in `/home/dev/projects/dens`) — rc=`0` · stdout=`8,495 B` · stderr=`978 B` · total=`9,473 B` (~2368.2 tok) · `162.2 ms` · facts=`2/2`
   > running 0 tests
   > 
   > test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   > 
   > 
   > running 0 tests
   > 
   > test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   > 
   > 
   > running 9 tes
7. **`cargo_clippy`** (`cargo clippy --all-targets --locked -- -D warnings` in `/home/dev/projects/dens`) — rc=`0` · stdout=`0 B` · stderr=`72 B` · total=`72 B` (~18.0 tok) · `81.9 ms` · facts=`0/0`
   > Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.04s
8. **`cargo_fmt_check`** (`cargo fmt --all -- --check` in `/home/dev/projects/dens`) — rc=`1` · stdout=`34,848 B` · stderr=`0 B` · total=`34,848 B` (~8712.0 tok) · `142.4 ms` · facts=`0/0`
   > Diff in /home/dev/projects/dens/src/init/hooks.rs:56:
   >  }
   >  
   >  /// Installs the `PreToolUse` command-rewriting hook for Antigravity (`agy`) or Claude Code.
   > -pub fn apply_hook(home: &Path, target: AgentTarget, dry_run: bool) -> io::Result<InitO
9. **`go_test_v_pass`** (`go test -v ./passpkg/...` in `/tmp/go-bench`) — rc=`0` · stdout=`3,220 B` · stderr=`0 B` · total=`3,220 B` (~805.0 tok) · `49.8 ms` · facts=`1/1`
   > === RUN   TestCase1
   >     pass_test.go:6: verbose pass log 1
   > --- PASS: TestCase1 (0.00s)
   > === RUN   TestCase2
   >     pass_test.go:11: verbose pass log 2
   > --- PASS: TestCase2 (0.00s)
   > === RUN   TestCase3
   >     pass_test.go:16: verbose pass log 3
   > --- P
10. **`go_test_v_fail`** (`go test -v ./failpkg/...` in `/tmp/go-bench`) — rc=`1` · stdout=`302 B` · stderr=`0 B` · total=`302 B` (~75.5 tok) · `149.0 ms` · facts=`3/3`
   > === RUN   TestOk
   > --- PASS: TestOk (0.00s)
   > === RUN   TestAdd
   >     fail_test.go:8: debug before fail
   >     fail_test.go:11: got 4, want 5
   > --- FAIL: TestAdd (0.00s)
   > === RUN   TestDbConn
   >     fail_test.go:16: db connection refused
   > --- FAIL: TestDbC
11. **`go_test_all`** (`go test ./...` in `/tmp/go-bench`) — rc=`1` · stdout=`359 B` · stderr=`250 B` · total=`609 B` (~152.2 tok) · `146.5 ms` · facts=`3/3`
   > FAIL	example.com/gobench/builderr [build failed]
   > --- FAIL: TestAdd (0.00s)
   >     fail_test.go:8: debug before fail
   >     fail_test.go:11: got 4, want 5
   > --- FAIL: TestDbConn (0.00s)
   >     fail_test.go:16: db connection refused
   > FAIL
   > FAIL	example.co
12. **`go_vet`** (`go vet ./vetpkg/...` in `/tmp/go-bench`) — rc=`1` · stdout=`0 B` · stderr=`86 B` · total=`86 B` (~21.5 tok) · `48.8 ms` · facts=`2/2`
   > vetpkg/vet.go:6:22: fmt.Sprintf format %d has arg "not-a-number" of wrong type string
13. **`go_build_err`** (`go build ./builderr/...` in `/tmp/go-bench`) — rc=`1` · stdout=`0 B` · stderr=`135 B` · total=`135 B` (~33.8 tok) · `14.8 ms` · facts=`2/2`
   > # example.com/gobench/builderr
   > builderr/bad.go:4:9: cannot use "wrong-type" (untyped string constant) as int value in return statement
14. **`pytest_v_pass`** (`pytest -v test_pass.py` in `/tmp/pytest-sample`) — rc=`0` · stdout=`9,020 B` · stderr=`0 B` · total=`9,020 B` (~2255.0 tok) · `245.6 ms` · facts=`1/1`
   > ============================= test session starts ==============================
   > platform linux -- Python 3.15.2, pytest-9.2.0, pluggy-1.7.0 -- /home/dev/.local/share/uv/tools/pytest/bin/python
   > cachedir: .pytest_cache
   > rootdir: /tmp/pytest-s
15. **`pytest_v_fail`** (`pytest -v test_fail.py` in `/tmp/pytest-sample`) — rc=`1` · stdout=`1,542 B` · stderr=`0 B` · total=`1,542 B` (~385.5 tok) · `234.7 ms` · facts=`3/3`
   > ============================= test session starts ==============================
   > platform linux -- Python 3.15.2, pytest-9.2.0, pluggy-1.7.0 -- /home/dev/.local/share/uv/tools/pytest/bin/python
   > cachedir: .pytest_cache
   > rootdir: /tmp/pytest-s
16. **`ruff_check`** (`ruff check .` in `/tmp/py-bench`) — rc=`1` · stdout=`3,989 B` · stderr=`0 B` · total=`3,989 B` (~997.2 tok) · `8.9 ms` · facts=`3/3`
   > I001 [*] Import block is un-sorted or un-formatted
   >  --> app.py:1:1
   >   |
   > 1 | / import os
   > 2 | | import sys
   > 3 | | import json
   > 4 | | import math
   > 5 | | import re
   >   | |_________^
   > 6 |
   > 7 |   def greet(name: str) -> int:
   >   |
   > help: Organize imports
17. **`ruff_fmt_check`** (`ruff format --check .` in `/tmp/py-bench`) — rc=`1` · stdout=`370 B` · stderr=`0 B` · total=`370 B` (~92.5 tok) · `7.0 ms` · facts=`2/2`
   > unformatted: File would be reformatted
   >   --> app.py:7:1
   >    |
   > 6  |
   > 7  +
   > 8  | def greet(name: str) -> int:
   > --------------------------------------------------------------------------------
   > 17 |
   > 18 +
   > 19 | def helper(a: int, b: str) -> int:
   >    |
18. **`pip_list`** (`pip list` in `/tmp/py-bench`) — rc=`0` · stdout=`3,320 B` · stderr=`0 B` · total=`3,320 B` (~830.0 tok) · `241.6 ms` · facts=`1/1`
   > Package                  Version
   > ------------------------ -----------
   > anyio                    4.16.0
   > argcomplete              3.6.3
   > blivet                   3.14.2
   > Brlapi                   0.8.8
   > certifi                  2026.1.4
   > cffi
19. **`node_test_pass`** (`node --test pass.test.mjs` in `/tmp/jstest-sample`) — rc=`0` · stdout=`981 B` · stderr=`0 B` · total=`981 B` (~245.2 tok) · `101.9 ms` · facts=`1/1`
   > ✔ case 1 (0.957186ms)
   > ✔ case 2 (0.114104ms)
   > ✔ case 3 (0.097743ms)
   > ✔ case 4 (0.122931ms)
   > ✔ case 5 (0.109415ms)
   > ✔ case 6 (0.096621ms)
   > ✔ case 7 (0.100529ms)
   > ✔ case 8 (0.092534ms)
   > ✔ case 9 (0.114846ms)
   > ✔ case 10 (0.225363ms)
   > ✔ case 11 (0.099296
20. **`node_test_fail`** (`node --test fail.test.mjs` in `/tmp/jstest-sample`) — rc=`1` · stdout=`1,555 B` · stderr=`0 B` · total=`1,555 B` (~388.8 tok) · `88.7 ms` · facts=`3/3`
   > debug before assert
   > ✔ ok case (0.661652ms)
   > ✖ failing add (1.167791ms)
   > ✖ db conn (0.104967ms)
   > ℹ tests 3
   > ℹ suites 0
   > ℹ pass 1
   > ℹ fail 2
   > ℹ cancelled 0
   > ℹ skipped 0
   > ℹ todo 0
   > ℹ duration_ms 53.110444
   > 
   > ✖ failing tests:
   > 
   > test at fail.test.mjs:5:1
   > ✖ fa
21. **`bun_test_pass`** (`bun test pass.test.mjs` in `/tmp/jstest-sample`) — rc=`0` · stdout=`28 B` · stderr=`732 B` · total=`760 B` (~190.0 tok) · `27.4 ms` · facts=`1/1`
   > bun test v1.3.14 (0d9b296a)
   > 
   > pass.test.mjs:
   > (pass) case 1 [0.84ms]
   > (pass) case 2 [0.01ms]
   > (pass) case 3 [0.01ms]
   > (pass) case 4 [0.02ms]
   > (pass) case 5
   > (pass) case 6
   > (pass) case 7 [0.01ms]
   > (pass) case 8 [0.01ms]
   > (pass) case 9 [0.02ms]
   > (pass)
22. **`bun_test_fail`** (`bun test fail.test.mjs` in `/tmp/jstest-sample`) — rc=`1` · stdout=`48 B` · stderr=`959 B` · total=`1,007 B` (~251.8 tok) · `26.7 ms` · facts=`3/3`
   > bun test v1.3.14 (0d9b296a)
   > debug before assert
   > 
   > fail.test.mjs:
   > (pass) ok case [0.82ms]
   > 2 | import assert from "node:assert/strict";
   > 3 | 
   > 4 | test("ok case", () => { assert.equal(1, 1); });
   > 5 | test("failing add", () => {
   > 6 |   console.log(
23. **`ninja_clean_build`** (`ninja -C build` in `/tmp/cpp-bench`) — rc=`0` · stdout=`838 B` · stderr=`0 B` · total=`838 B` (~209.5 tok) · `40.6 ms` · facts=`2/2`
   > ninja: Entering directory `build'
   > [1/4] Building C object CMakeFiles/ok_bin.dir/ok.c.o
   > /tmp/cpp-bench/ok.c: In function ‘main’:
   > /tmp/cpp-bench/ok.c:2:34: warning: unused variable ‘u3’ [-Wunused-variable]
   >     2 | int main(void) { int u1=1, u
24. **`ctest_run`** (`ctest --test-dir build --output-on-failure` in `/tmp/cpp-bench`) — rc=`8` · stdout=`2,696 B` · stderr=`27 B` · total=`2,723 B` (~680.8 tok) · `42.4 ms` · facts=`3/3`
   > Test project /tmp/cpp-bench/build
   >       Start  1: pass_1
   >  1/26 Test  #1: pass_1 ...........................   Passed    0.00 sec
   >       Start  2: pass_2
   >  2/26 Test  #2: pass_2 ...........................   Passed    0.00 sec
   >       Start  3:
25. **`ctest_verbose`** (`ctest --test-dir build -V` in `/tmp/cpp-bench`) — rc=`8` · stdout=`6,779 B` · stderr=`190 B` · total=`6,969 B` (~1742.2 tok) · `41.1 ms` · facts=`3/3`
   > UpdateCTestConfiguration  from :/tmp/cpp-bench/build/DartConfiguration.tcl
   > Test project /tmp/cpp-bench/build
   > Constructing a list of tests
   > Done constructing a list of tests
   > Updating test list for fixtures
   > Added 0 tests to meet fixture requir
26. **`docker_info`** (`docker info` in `/home/dev/projects/dens`) — rc=`0` · stdout=`1,552 B` · stderr=`0 B` · total=`1,552 B` (~388.0 tok) · `59.9 ms` · facts=`1/1`
   > Client: Docker Engine - Community
   >  Version:    29.10.1
   >  Context:    default
   >  Debug Mode: false
   >  Plugins:
   >   buildx: Docker Buildx (Docker Inc.)
   >     Version:  v0.39.1
   >     Path:     /usr/libexec/docker/cli-plugins/docker-buildx
   >   compose: Dock
27. **`docker_info_json`** (`docker info --format json` in `/home/dev/projects/dens`) — rc=`0` · stdout=`10,422 B` · stderr=`0 B` · total=`10,422 B` (~2605.5 tok) · `52.4 ms` · facts=`1/1`
   > {"ID":"76722407-c513-44bf-b83e-6625aa95d151","Containers":0,"ContainersRunning":0,"ContainersPaused":0,"ContainersStopped":0,"Images":4,"Driver":"overlayfs","DriverStatus":[["driver-type","io.containerd.snapshotter.v1"]],"Plugins":{"Volume"
28. **`docker_images`** (`docker images` in `/home/dev/projects/dens`) — rc=`0` · stdout=`680 B` · stderr=`0 B` · total=`680 B` (~170.0 tok) · `45.8 ms` · facts=`1/1`
   > IMAGE                                                                                  ID             DISK USAGE   CONTENT SIZE   EXTRA
   > alpine:latest                                                                          f59abe656b69
29. **`docker_network_ls`** (`docker network ls` in `/home/dev/projects/dens`) — rc=`0` · stdout=`205 B` · stderr=`0 B` · total=`205 B` (~51.2 tok) · `17.4 ms` · facts=`1/1`
   > NETWORK ID     NAME      DRIVER    SCOPE
   > 3402a71d6c4a   bridge    bridge    local
   > f12238e1a559   host      host      local
   > 15a68ba098e9   kind      bridge    local
   > b566e463e6eb   none      null      local
30. **`gh_pr_list`** (`gh pr list -R devxdh/tokrim --limit 10` in `/home/dev/projects/dens`) — rc=`0` · stdout=`0 B` · stderr=`0 B` · total=`0 B` (~0.0 tok) · `799.3 ms` · facts=`0/0`
31. **`gh_api_repo`** (`gh api repos/BurntSushi/ripgrep` in `/home/dev/projects/dens`) — rc=`0` · stdout=`5,485 B` · stderr=`0 B` · total=`5,485 B` (~1371.2 tok) · `593.1 ms` · facts=`2/2`
   > {"id":53631945,"node_id":"MDEwOlJlcG9zaXRvcnk1MzYzMTk0NQ==","name":"ripgrep","full_name":"BurntSushi/ripgrep","private":false,"owner":{"login":"BurntSushi","id":456674,"node_id":"MDQ6VXNlcjQ1NjY3NA==","avatar_url":"https://avatars.githubuse
32. **`gh_issue_view`** (`gh issue view 2351 -R asyncapi/generator` in `/home/dev/projects/dens`) — rc=`0` · stdout=`3,303 B` · stderr=`0 B` · total=`3,303 B` (~825.8 tok) · `1250.0 ms` · facts=`1/1`
   > title:	[BUG] Any non-JS file in a template's hooks/ directory crashes generation with SyntaxError
   > state:	OPEN
   > author:	bedirhaneren (Bedirhan Eren)
   > labels:	Awaiting Approval
   > comments:	4
   > assignees:	
   > projects:	
   > milestone:	
   > issue-type:	
   > parent:
33. **`gh_release_view`** (`gh release view 14.1.0 -R BurntSushi/ripgrep` in `/home/dev/projects/dens`) — rc=`0` · stdout=`2,952 B` · stderr=`0 B` · total=`2,952 B` (~738.0 tok) · `616.1 ms` · facts=`1/1`
   > title:	14.1.0
   > tag:	14.1.0
   > draft:	false
   > prerelease:	false
   > immutable:	false
   > author:	github-actions[bot]
   > created:	2024-01-06T19:33:27Z
   > published:	2024-01-06T19:41:59Z
   > url:	https://github.com/BurntSushi/ripgrep/releases/tag/14.1.0
   > asset:	ripgre
34. **`curl_crates_json`** (`curl -sL https://crates.io/api/v1/crates/ripgrep` in `/home/dev/projects/dens`) — rc=`0` · stdout=`0 B` · stderr=`0 B` · total=`0 B` (~0.0 tok) · `109.5 ms` · facts=`0/1` | missing: `ripgrep`
35. **`curl_docs_rs`** (`curl -sL https://docs.rs/serde/latest/serde/` in `/home/dev/projects/dens`) — rc=`0` · stdout=`18,972 B` · stderr=`0 B` · total=`18,972 B` (~4743.0 tok) · `97.6 ms` · facts=`1/1`
   > <!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1.0"><meta name="generator" content="rustdoc"><meta name="description" content="Serde"><title>serde - Rust</title><s
36. **`wget_crates_json`** (`wget -qO- https://crates.io/api/v1/crates/ripgrep` in `/home/dev/projects/dens`) — rc=`8` · stdout=`0 B` · stderr=`0 B` · total=`0 B` (~0.0 tok) · `208.1 ms` · facts=`0/1` | missing: `ripgrep`

## Pass: `rtk 1.4.0`

1. **`git_status`** (`git status` in `/home/dev/projects/dens`) — rc=`0` · stdout=`259 B` · stderr=`0 B` · total=`259 B` (~64.8 tok) · `22.8 ms` · facts=`0/1` | missing: `main`
   > * feat/agent-compare-and-opts
   >  M src/transformer/jstest.rs
   >  M src/transformer/list.rs
   >  M tests/transformer_lang_tests.rs
   >  M tests/transformer_text_tests.rs
   > ?? .agents/skills/agent-benchmark/
   > ?? GEMINI_HELIUM_LOG.md
   > ?? GEMINI_HELIUM_TEST.md
2. **`git_log_20`** (`git log -n 20` in `/home/dev/projects/dens`) — rc=`0` · stdout=`1,987 B` · stderr=`0 B` · total=`1,987 B` (~496.8 tok) · `11.8 ms` · facts=`1/1`
   > 97ee467 chore(main): release 1.7.0 (#76) (18 minutes ago) <github-actions[bot]>
   > 554b055 feat: add dependency-free stats card UI with spill tracking and tool filter (#75) (21 minutes ago) <Dev Dhana...
   > 3d62ba3 chore(bench): add optional tokr
3. **`git_diff_prev`** (`git diff HEAD~3..HEAD` in `/home/dev/projects/dens`) — rc=`0` · stdout=`23,567 B` · stderr=`0 B` · total=`23,567 B` (~5891.8 tok) · `21.3 ms` · facts=`0/1` | missing: `diff --git`
   > .release-please-manifest.json        |   2 +-
   >  AGENTS.md                            |   2 +-
   >  ARCHITECTURE.md                      |   2 +-
   >  CHANGELOG.md                         |   7 +
   >  CONTRIBUTING.md                      |  13 +-
   >  Cargo.
4. **`git_show_head`** (`git show HEAD` in `/home/dev/projects/dens`) — rc=`0` · stdout=`1,277 B` · stderr=`0 B` · total=`1,277 B` (~319.2 tok) · `19.3 ms` · facts=`1/1`
   > 97ee467 chore(main): release 1.7.0 (#76) (18 minutes ago) <github-actions[bot]>
   > .release-please-manifest.json | 2 +-
   >  CHANGELOG.md                  | 7 +++++++
   >  Cargo.lock                    | 2 +-
   >  Cargo.toml                    | 2 +-
   >  4 f
5. **`git_branch_a`** (`git branch -a` in `/home/dev/projects/dens`) — rc=`0` · stdout=`165 B` · stderr=`0 B` · total=`165 B` (~41.2 tok) · `11.6 ms` · facts=`1/1`
   > * feat/agent-compare-and-opts
   >   docs/sync-v1.5-tools
   >   feat/infra-build-tools
   >   feat/stats-ui
   >   feat/tokrim-lab-fixtures
   >   fix/accuracy-and-jsdiag-delegation
   >   main
6. **`cargo_test`** (`cargo test --locked` in `/home/dev/projects/dens`) — rc=`0` · stdout=`53 B` · stderr=`0 B` · total=`53 B` (~13.2 tok) · `205.9 ms` · facts=`2/2`
   > cargo test: 104 passed, 6 ignored (10 suites, 0.03s)
7. **`cargo_clippy`** (`cargo clippy --all-targets --locked -- -D warnings` in `/home/dev/projects/dens`) — rc=`0` · stdout=`30 B` · stderr=`0 B` · total=`30 B` (~7.5 tok) · `95.2 ms` · facts=`0/0`
   > cargo clippy: No issues found
8. **`cargo_fmt_check`** (`cargo fmt --all -- --check` in `/home/dev/projects/dens`) — rc=`1` · stdout=`34,848 B` · stderr=`0 B` · total=`34,848 B` (~8712.0 tok) · `154.6 ms` · facts=`0/0`
   > Diff in /home/dev/projects/dens/src/init/hooks.rs:56:
   >  }
   >  
   >  /// Installs the `PreToolUse` command-rewriting hook for Antigravity (`agy`) or Claude Code.
   > -pub fn apply_hook(home: &Path, target: AgentTarget, dry_run: bool) -> io::Result<InitO
9. **`go_test_v_pass`** (`go test -v ./passpkg/...` in `/tmp/go-bench`) — rc=`0` · stdout=`33 B` · stderr=`0 B` · total=`33 B` (~8.2 tok) · `62.2 ms` · facts=`1/1`
   > Go test: 35 passed in 1 packages
10. **`go_test_v_fail`** (`go test -v ./failpkg/...` in `/tmp/go-bench`) — rc=`1` · stdout=`271 B` · stderr=`0 B` · total=`271 B` (~67.8 tok) · `169.1 ms` · facts=`3/3`
   > Go test: 1 passed, 2 failed in 1 packages
   > 
   > failpkg (1 passed, 2 failed)
   >   [FAIL] TestAdd
   >      fail_test.go:8: debug before fail
   >      fail_test.go:11: got 4, want 5
   >   [FAIL] TestDbConn
   >      fail_test.go:16: db connection refused
   > [full output
11. **`go_test_all`** (`go test ./...` in `/tmp/go-bench`) — rc=`1` · stdout=`514 B` · stderr=`0 B` · total=`514 B` (~128.5 tok) · `171.2 ms` · facts=`3/3`
   > Go test: 36 passed, 4 failed in 4 packages
   > 
   > builderr [build failed]
   >   builderr/bad.go:4:9: cannot use "wrong-type" (untyped string constant) as int value in return statement
   > 
   > vetpkg [build failed]
   >   vetpkg/vet.go:6:22: fmt.Sprintf format %d
12. **`go_vet`** (`go vet ./vetpkg/...` in `/tmp/go-bench`) — rc=`1` · stdout=`86 B` · stderr=`0 B` · total=`86 B` (~21.5 tok) · `62.8 ms` · facts=`2/2`
   > vetpkg/vet.go:6:22: fmt.Sprintf format %d has arg "not-a-number" of wrong type string
13. **`go_build_err`** (`go build ./builderr/...` in `/tmp/go-bench`) — rc=`1` · stdout=`126 B` · stderr=`0 B` · total=`126 B` (~31.5 tok) · `25.2 ms` · facts=`2/2`
   > Go build: 1 errors
   > 1. builderr/bad.go:4:9: cannot use "wrong-type" (untyped string constant) as int value in return statement
14. **`pytest_v_pass`** (`pytest -v test_pass.py` in `/tmp/pytest-sample`) — rc=`0` · stdout=`27 B` · stderr=`0 B` · total=`27 B` (~6.8 tok) · `255.2 ms` · facts=`1/1`
   > Pytest: 35 passed in 0.03s
15. **`pytest_v_fail`** (`pytest -v test_fail.py` in `/tmp/pytest-sample`) — rc=`1` · stdout=`367 B` · stderr=`0 B` · total=`367 B` (~91.8 tok) · `255.2 ms` · facts=`2/3` | missing: `debug before assert`
   > Pytest: 1 passed, 1 failed, 1 error in 0.03s
   > 
   > Failures:
   > 1. [ERROR] at setup of test_err
   >      test_fail.py:12: in broken_db
   >      raise RuntimeError("db connection refused")
   >      E   RuntimeError: db connection refused
   > 
   > 2. [FAIL] test_add
16. **`ruff_check`** (`ruff check .` in `/tmp/py-bench`) — rc=`1` · stdout=`1,087 B` · stderr=`0 B` · total=`1,087 B` (~271.8 tok) · `21.1 ms` · facts=`3/3`
   > Ruff: 15 issues in 2 files (15 fixable)
   > Top rules:
   >   F401 (8x)
   >   F841 (5x)
   >   I001 (2x): Import block is un-sorted or un-formatted
   > 
   > Top files:
   >   app.py (11 issues)
   >     F401 (5)
   >     F841 (5)
   >     I001 (1)
   >   utils.py (4 issues)
   >     F401 (3)
17. **`ruff_fmt_check`** (`ruff format --check .` in `/tmp/py-bench`) — rc=`1` · stdout=`370 B` · stderr=`0 B` · total=`370 B` (~92.5 tok) · `19.1 ms` · facts=`2/2`
   > unformatted: File would be reformatted
   >   --> app.py:7:1
   >    |
   > 6  |
   > 7  +
   > 8  | def greet(name: str) -> int:
   > --------------------------------------------------------------------------------
   > 17 |
   > 18 +
   > 19 | def helper(a: int, b: str) -> int:
   >    |
18. **`pip_list`** (`pip list` in `/tmp/py-bench`) — rc=`0` · stdout=`2,183 B` · stderr=`0 B` · total=`2,183 B` (~545.8 tok) · `213.4 ms` · facts=`1/1`
   > pip list: 104 packages
   > 
   > [A]
   >   anyio (4.16.0)
   >   argcomplete (3.6.3)
   > 
   > [B]
   >   blivet (3.14.2)
   >   Brlapi (0.8.8)
   > 
   > [C]
   >   certifi (2026.1.4)
   >   cffi (2.1.1)
   >   charset-normalizer (3.4.9)
   >   cli_helpers (2.15.4)
   >   click (8.4.2)
   >   cockpit (374)
   >   config
19. **`node_test_pass`** (`node --test pass.test.mjs` in `/tmp/jstest-sample`) — rc=`0` · stdout=`979 B` · stderr=`0 B` · total=`979 B` (~244.8 tok) · `132.6 ms` · facts=`1/1`
   > ✔ case 1 (0.962005ms)
   > ✔ case 2 (0.123001ms)
   > ✔ case 3 (0.096641ms)
   > ✔ case 4 (0.102913ms)
   > ✔ case 5 (0.112631ms)
   > ✔ case 6 (0.095208ms)
   > ✔ case 7 (0.098965ms)
   > ✔ case 8 (0.092644ms)
   > ✔ case 9 (0.114765ms)
   > ✔ case 10 (0.217858ms)
   > ✔ case 11 (0.11224m
20. **`node_test_fail`** (`node --test fail.test.mjs` in `/tmp/jstest-sample`) — rc=`1` · stdout=`1,554 B` · stderr=`0 B` · total=`1,554 B` (~388.5 tok) · `118.7 ms` · facts=`3/3`
   > debug before assert
   > ✔ ok case (0.66636ms)
   > ✖ failing add (1.077171ms)
   > ✖ db conn (0.107281ms)
   > ℹ tests 3
   > ℹ suites 0
   > ℹ pass 1
   > ℹ fail 2
   > ℹ cancelled 0
   > ℹ skipped 0
   > ℹ todo 0
   > ℹ duration_ms 54.883801
   > 
   > ✖ failing tests:
   > 
   > test at fail.test.mjs:5:1
   > ✖ fai
21. **`bun_test_pass`** (`bun test pass.test.mjs` in `/tmp/jstest-sample`) — rc=`0` · stdout=`70 B` · stderr=`0 B` · total=`70 B` (~17.5 tok) · `38.8 ms` · facts=`1/1`
   > SUMMARY:
   >    35 pass
   >    0 fail
   >   Ran 35 tests across 1 file. [25.00ms]
22. **`bun_test_fail`** (`bun test fail.test.mjs` in `/tmp/jstest-sample`) — rc=`1` · stdout=`301 B` · stderr=`0 B` · total=`301 B` (~75.2 tok) · `44.1 ms` · facts=`2/3` | missing: `debug before assert`
   > [FAIL] FAILURES:
   >   (fail) failing add [0.84ms]
   >   (fail) db conn [0.05ms]
   >   error: db connection refused
   >   at <anonymous> (/tmp/jstest-sample/fail.test.mjs:10:13)
   >   at fn (node:test:215:18)
   > 
   > SUMMARY:
   >    1 pass
   >    2 fail
   >   Ran 3 tests across
23. **`ninja_clean_build`** (`ninja -C build` in `/tmp/cpp-bench`) — rc=`0` · stdout=`838 B` · stderr=`0 B` · total=`838 B` (~209.5 tok) · `68.3 ms` · facts=`2/2`
   > ninja: Entering directory `build'
   > [1/4] Building C object CMakeFiles/ok_bin.dir/ok.c.o
   > /tmp/cpp-bench/ok.c: In function ‘main’:
   > /tmp/cpp-bench/ok.c:2:34: warning: unused variable ‘u3’ [-Wunused-variable]
   >     2 | int main(void) { int u1=1, u
24. **`ctest_run`** (`ctest --test-dir build --output-on-failure` in `/tmp/cpp-bench`) — rc=`8` · stdout=`195 B` · stderr=`0 B` · total=`195 B` (~48.8 tok) · `58.7 ms` · facts=`3/3`
   > ctest: 25/26 passed, 1 failed (0.03 sec)
   > failed:
   >   #26 fail_case (Failed, 0.00 sec)
   >     assertion failed: expected 42 got 7
   > 
   > Errors while running CTest
   > [full output: rtk recall a66498f46c9d9ad3]
25. **`ctest_verbose`** (`ctest --test-dir build -V` in `/tmp/cpp-bench`) — rc=`8` · stdout=`6,779 B` · stderr=`190 B` · total=`6,969 B` (~1742.2 tok) · `53.6 ms` · facts=`3/3`
   > UpdateCTestConfiguration  from :/tmp/cpp-bench/build/DartConfiguration.tcl
   > Test project /tmp/cpp-bench/build
   > Constructing a list of tests
   > Done constructing a list of tests
   > Updating test list for fixtures
   > Added 0 tests to meet fixture requir
26. **`docker_info`** (`docker info` in `/home/dev/projects/dens`) — rc=`0` · stdout=`1,552 B` · stderr=`0 B` · total=`1,552 B` (~388.0 tok) · `57.7 ms` · facts=`1/1`
   > Client: Docker Engine - Community
   >  Version:    29.10.1
   >  Context:    default
   >  Debug Mode: false
   >  Plugins:
   >   buildx: Docker Buildx (Docker Inc.)
   >     Version:  v0.39.1
   >     Path:     /usr/libexec/docker/cli-plugins/docker-buildx
   >   compose: Dock
27. **`docker_info_json`** (`docker info --format json` in `/home/dev/projects/dens`) — rc=`0` · stdout=`10,422 B` · stderr=`0 B` · total=`10,422 B` (~2605.5 tok) · `55.2 ms` · facts=`1/1`
   > {"ID":"76722407-c513-44bf-b83e-6625aa95d151","Containers":0,"ContainersRunning":0,"ContainersPaused":0,"ContainersStopped":0,"Images":4,"Driver":"overlayfs","DriverStatus":[["driver-type","io.containerd.snapshotter.v1"]],"Plugins":{"Volume"
28. **`docker_images`** (`docker images` in `/home/dev/projects/dens`) — rc=`0` · stdout=`143 B` · stderr=`0 B` · total=`143 B` (~35.8 tok) · `95.0 ms` · facts=`1/1`
   > [docker] 4 images (3.4GB)
   >   tokrim-lab:latest [1.99GB]
   >   alpine:latest [14MB]
   >   kindest/node:<none> [1.31GB]
   >   rhysd/actionlint:latest [103MB]
29. **`docker_network_ls`** (`docker network ls` in `/home/dev/projects/dens`) — rc=`0` · stdout=`205 B` · stderr=`0 B` · total=`205 B` (~51.2 tok) · `28.4 ms` · facts=`1/1`
   > NETWORK ID     NAME      DRIVER    SCOPE
   > 3402a71d6c4a   bridge    bridge    local
   > f12238e1a559   host      host      local
   > 15a68ba098e9   kind      bridge    local
   > b566e463e6eb   none      null      local
30. **`gh_pr_list`** (`gh pr list -R devxdh/tokrim --limit 10` in `/home/dev/projects/dens`) — rc=`0` · stdout=`3 B` · stderr=`0 B` · total=`3 B` (~0.8 tok) · `521.9 ms` · facts=`0/0`
   > []
31. **`gh_api_repo`** (`gh api repos/BurntSushi/ripgrep` in `/home/dev/projects/dens`) — rc=`0` · stdout=`5,485 B` · stderr=`0 B` · total=`5,485 B` (~1371.2 tok) · `611.0 ms` · facts=`2/2`
   > {"id":53631945,"node_id":"MDEwOlJlcG9zaXRvcnk1MzYzMTk0NQ==","name":"ripgrep","full_name":"BurntSushi/ripgrep","private":false,"owner":{"login":"BurntSushi","id":456674,"node_id":"MDQ6VXNlcjQ1NjY3NA==","avatar_url":"https://avatars.githubuse
32. **`gh_issue_view`** (`gh issue view 2351 -R asyncapi/generator` in `/home/dev/projects/dens`) — rc=`0` · stdout=`3,363 B` · stderr=`0 B` · total=`3,363 B` (~840.8 tok) · `710.7 ms` · facts=`1/1`
   > {"author":{"id":"U_kgDOCcWNSw","is_bot":false,"login":"bedirhaneren","name":"Bedirhan Eren"},"body":"### Describe the bug.\n\n`registerLocalHooks` in `apps/generator/lib/hooksRegistry.js` walks the template's `hooks/` directory and calls `r
33. **`gh_release_view`** (`gh release view 14.1.0 -R BurntSushi/ripgrep` in `/home/dev/projects/dens`) — rc=`0` · stdout=`2,952 B` · stderr=`0 B` · total=`2,952 B` (~738.0 tok) · `699.9 ms` · facts=`1/1`
   > title:	14.1.0
   > tag:	14.1.0
   > draft:	false
   > prerelease:	false
   > immutable:	false
   > author:	github-actions[bot]
   > created:	2024-01-06T19:33:27Z
   > published:	2024-01-06T19:41:59Z
   > url:	https://github.com/BurntSushi/ripgrep/releases/tag/14.1.0
   > asset:	ripgre
34. **`curl_crates_json`** (`curl -sL https://crates.io/api/v1/crates/ripgrep` in `/home/dev/projects/dens`) — rc=`0` · stdout=`0 B` · stderr=`0 B` · total=`0 B` (~0.0 tok) · `79.8 ms` · facts=`0/1` | missing: `ripgrep`
35. **`curl_docs_rs`** (`curl -sL https://docs.rs/serde/latest/serde/` in `/home/dev/projects/dens`) — rc=`0` · stdout=`18,973 B` · stderr=`0 B` · total=`18,973 B` (~4743.2 tok) · `111.1 ms` · facts=`1/1`
   > <!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1.0"><meta name="generator" content="rustdoc"><meta name="description" content="Serde"><title>serde - Rust</title><s
36. **`wget_crates_json`** (`wget -qO- https://crates.io/api/v1/crates/ripgrep` in `/home/dev/projects/dens`) — rc=`8` · stdout=`0 B` · stderr=`0 B` · total=`0 B` (~0.0 tok) · `189.3 ms` · facts=`0/1` | missing: `ripgrep`

## Pass: `tkr 1.7.0`

1. **`git_status`** (`git status` in `/home/dev/projects/dens`) — rc=`0` · stdout=`348 B` · stderr=`0 B` · total=`348 B` (~87.0 tok) · `5.6 ms` · facts=`0/1` | missing: `main`
   > On branch feat/agent-compare-and-opts
   > Changes not staged for commit:
   > 	modified:   src/transformer/jstest.rs
   > 	modified:   src/transformer/list.rs
   > 	modified:   tests/transformer_lang_tests.rs
   > 	modified:   tests/transformer_text_tests.rs
   > 
   > Untr
2. **`git_log_20`** (`git log -n 20` in `/home/dev/projects/dens`) — rc=`0` · stdout=`2,187 B` · stderr=`0 B` · total=`2,187 B` (~546.8 tok) · `4.4 ms` · facts=`1/1`
   > 97ee467c91 | 2026-12-21 | github-actions[bot] | chore(main): release 1.7.0 (#76)
   > 554b0556ad | 2026-12-21 | Dev Dhanadiya | feat: add dependency-free stats card UI with spill tracking and tool filter (#75)
   > 3d62ba349c | 2026-12-21 | Dev Dhana
3. **`git_diff_prev`** (`git diff HEAD~3..HEAD` in `/home/dev/projects/dens`) — rc=`0` · stdout=`11,215 B` · stderr=`0 B` · total=`11,215 B` (~2803.8 tok) · `8.2 ms` · facts=`1/1`
   > diff --git a/.release-please-manifest.json b/.release-please-manifest.json
   > index 0d1bebe..64e0684 100644
   > --- a/.release-please-manifest.json
   > +++ b/.release-please-manifest.json
   > @@ -1,3 +1,3 @@
   >  {
   > -  ".": "1.6.0"
   > +  ".": "1.7.0"
   >  }
   > diff --gi
4. **`git_show_head`** (`git show HEAD` in `/home/dev/projects/dens`) — rc=`0` · stdout=`1,491 B` · stderr=`0 B` · total=`1,491 B` (~372.8 tok) · `3.5 ms` · facts=`1/1`
   > commit 97ee467c91a7c8d507531d1362121716acb3d1d2
   > Author: github-actions[bot] <41898282+github-actions[bot]@users.noreply.github.com>
   > Date:   Mon Dec 21 12:09:52 2026 +0530
   > 
   >     chore(main): release 1.7.0 (#76)
   >     
   >     Co-authored-by: github
5. **`git_branch_a`** (`git branch -a` in `/home/dev/projects/dens`) — rc=`0` · stdout=`173 B` · stderr=`0 B` · total=`173 B` (~43.2 tok) · `2.4 ms` · facts=`1/1`
   > docs/sync-v1.5-tools
   > * feat/agent-compare-and-opts
   > feat/infra-build-tools
   > feat/stats-ui
   > feat/tokrim-lab-fixtures
   > fix/accuracy-and-jsdiag-delegation
   > main
   > (remotes: 6 synced)
6. **`cargo_test`** (`cargo test --locked` in `/home/dev/projects/dens`) — rc=`0` · stdout=`227 B` · stderr=`73 B` · total=`300 B` (~75.0 tok) · `193.6 ms` · facts=`2/2`
   > ok: 104 passed, 6 ignored [9 passed; 0 passed, 6 ignored; 20 passed; 19 passed; 18 passed; 15 passed; 23 passed]
   > [tkr: compacted 8.3KB -> 113B (98% saved, -159 lines) | raw: /run/user/1000/tokrim/cargo-1797836304-bb5a9f0c.raw]
   >     Finished
7. **`cargo_clippy`** (`cargo clippy --all-targets --locked -- -D warnings` in `/home/dev/projects/dens`) — rc=`0` · stdout=`0 B` · stderr=`72 B` · total=`72 B` (~18.0 tok) · `82.7 ms` · facts=`0/0`
   > Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.04s
8. **`cargo_fmt_check`** (`cargo fmt --all -- --check` in `/home/dev/projects/dens`) — rc=`1` · stdout=`2,489 B` · stderr=`0 B` · total=`2,489 B` (~622.2 tok) · `142.3 ms` · facts=`0/0`
   > cargo fmt --check: 31 file(s), 78 diff hunk(s) need formatting
   >   /home/dev/projects/dens/src/init/hooks.rs (4 hunks, lines 56, 67, 74, 132)
   >   /home/dev/projects/dens/src/init/rtk.rs (3 hunks, lines 113, 224, 238)
   >   /home/dev/projects/dens/s
9. **`go_test_v_pass`** (`go test -v ./passpkg/...` in `/tmp/go-bench`) — rc=`0` · stdout=`24 B` · stderr=`0 B` · total=`24 B` (~6.0 tok) · `51.8 ms` · facts=`1/1`
   > ok: 35 passed, 1 pkg ok
10. **`go_test_v_fail`** (`go test -v ./failpkg/...` in `/tmp/go-bench`) — rc=`1` · stdout=`188 B` · stderr=`0 B` · total=`188 B` (~47.0 tok) · `155.4 ms` · facts=`3/3`
   > FAIL TestAdd
   > fail_test.go:8: debug before fail
   > fail_test.go:11: got 4, want 5
   > FAIL TestDbConn
   > fail_test.go:16: db connection refused
   > FAIL failpkg
   > summary: 1 passed, 2 failed, 1 pkg failed
11. **`go_test_all`** (`go test ./...` in `/tmp/go-bench`) — rc=`1` · stdout=`245 B` · stderr=`190 B` · total=`435 B` (~108.8 tok) · `153.2 ms` · facts=`3/3`
   > FAIL TestAdd
   > fail_test.go:8: debug before fail
   > fail_test.go:11: got 4, want 5
   > FAIL TestDbConn
   > fail_test.go:16: db connection refused
   > FAIL builderr [build failed]
   > FAIL failpkg
   > FAIL vetpkg [build failed]
   > summary: 2 failed, 1 pkg ok, 3 pkgs fa
12. **`go_vet`** (`go vet ./vetpkg/...` in `/tmp/go-bench`) — rc=`1` · stdout=`0 B` · stderr=`86 B` · total=`86 B` (~21.5 tok) · `50.7 ms` · facts=`2/2`
   > vetpkg/vet.go:6:22: fmt.Sprintf format %d has arg "not-a-number" of wrong type string
13. **`go_build_err`** (`go build ./builderr/...` in `/tmp/go-bench`) — rc=`1` · stdout=`0 B` · stderr=`104 B` · total=`104 B` (~26.0 tok) · `15.5 ms` · facts=`2/2`
   > builderr/bad.go:4:9: cannot use "wrong-type" (untyped string constant) as int value in return statement
14. **`pytest_v_pass`** (`pytest -v test_pass.py` in `/tmp/pytest-sample`) — rc=`0` · stdout=`311 B` · stderr=`0 B` · total=`311 B` (~77.8 tok) · `251.2 ms` · facts=`1/1`
   > warning: /tmp/pytest-sample/test_pass.py:3: DeprecationWarning: deprecated helper
   > warning: /tmp/pytest-sample/test_pass.py:7: DeprecationWarning: deprecated helper
   > 35 passed, 35 warnings in 0.03s
   > [tkr: compacted 8.8KB -> 196B (97% saved, -1
15. **`pytest_v_fail`** (`pytest -v test_fail.py` in `/tmp/pytest-sample`) — rc=`1` · stdout=`408 B` · stderr=`0 B` · total=`408 B` (~102.0 tok) · `228.5 ms` · facts=`3/3`
   > === ERRORS ===
   > [ERROR at setup of test_err]
   > @pytest.fixture
   > def broken_db():
   > > raise RuntimeError("db connection refused")
   > E RuntimeError: db connection refused
   > test_fail.py:12: RuntimeError
   > === FAILURES ===
   > [test_add]
   > def test_add():
   >     p
16. **`ruff_check`** (`ruff check .` in `/tmp/py-bench`) — rc=`1` · stdout=`503 B` · stderr=`0 B` · total=`503 B` (~125.8 tok) · `10.0 ms` · facts=`3/3`
   > app.py:
   >   I001 [*] (line 1): Import block is un-sorted or un-formatted
   >   F401 [*] (x5, lines 1, 2, 3, 4, 5): `os`, `sys`, `json`, `math`, `re` imported but unused
   >   F841 (x5, lines 9, 10, 18, 19, 20): Local variable `y`, `z`, `unused_a`, `u
17. **`ruff_fmt_check`** (`ruff format --check .` in `/tmp/py-bench`) — rc=`1` · stdout=`40 B` · stderr=`0 B` · total=`40 B` (~10.0 tok) · `8.7 ms` · facts=`2/2`
   > unformatted: app.py, utils.py (2 files)
18. **`pip_list`** (`pip list` in `/tmp/py-bench`) — rc=`0` · stdout=`1,762 B` · stderr=`0 B` · total=`1,762 B` (~440.5 tok) · `229.9 ms` · facts=`1/1`
   > 104 packages:
   > anyio==4.16.0
   > argcomplete==3.6.3
   > blivet==3.14.2
   > Brlapi==0.8.8
   > certifi==2026.1.4
   > cffi==2.1.1
   > charset-normalizer==3.4.9
   > cli_helpers==2.15.4
   > click==8.4.2
   > cockpit==374
   > configobj==5.0.9
   > crypt_r==3.13.1
   > cupshelpers==1.0
   > dasbus==1.7
19. **`node_test_pass`** (`node --test pass.test.mjs` in `/tmp/jstest-sample`) — rc=`0` · stdout=`25 B` · stderr=`0 B` · total=`25 B` (~6.2 tok) · `97.2 ms` · facts=`1/1`
   > tests 35: 35 pass (65ms)
20. **`node_test_fail`** (`node --test fail.test.mjs` in `/tmp/jstest-sample`) — rc=`1` · stdout=`615 B` · stderr=`0 B` · total=`615 B` (~153.8 tok) · `87.3 ms` · facts=`3/3`
   > debug before assert
   > ✖ failing add (1.065479ms)
   > ✖ db conn (0.102051ms)
   > 
   > tests 3: 1 pass, 2 fail (51ms)
   > failing tests:
   > 
   > test at fail.test.mjs:5:1
   > ✖ failing add (1.065479ms)
   >   AssertionError [ERR_ASSERTION]: Expected values to be strictly equa
21. **`bun_test_pass`** (`bun test pass.test.mjs` in `/tmp/jstest-sample`) — rc=`0` · stdout=`28 B` · stderr=`55 B` · total=`83 B` (~20.8 tok) · `29.1 ms` · facts=`1/1`
   > bun test v1.3.14 (0d9b296a)
   >  35 pass
   >  0 fail
   > Ran 35 tests across 1 file. [25.00ms]
22. **`bun_test_fail`** (`bun test fail.test.mjs` in `/tmp/jstest-sample`) — rc=`1` · stdout=`20 B` · stderr=`413 B` · total=`433 B` (~108.2 tok) · `28.2 ms` · facts=`3/3`
   > debug before assert
   > fail.test.mjs:
   > AssertionError: Expected values to be strictly equal:
   > 
   > 4 !== 5
   > 
   >      actual: 4,
   >    expected: 5,
   >    operator: "strictEqual",
   >        code: "ERR_ASSERTION"
   > 
   >       at /tmp/jstest-sample/fail.test.mjs:7:10
   > (fai
23. **`ninja_clean_build`** (`ninja -C build` in `/tmp/cpp-bench`) — rc=`0` · stdout=`256 B` · stderr=`0 B` · total=`256 B` (~64.0 tok) · `42.1 ms` · facts=`2/2`
   > /tmp/cpp-bench/ok.c:2:34: warning: unused variable ‘u3’ [-Wunused-variable]
   > /tmp/cpp-bench/ok.c:2:28: warning: unused variable ‘u2’ [-Wunused-variable]
   > /tmp/cpp-bench/ok.c:2:22: warning: unused variable ‘u1’ [-Wunused-variable]
   > (4 build ste
24. **`ctest_run`** (`ctest --test-dir build --output-on-failure` in `/tmp/cpp-bench`) — rc=`8` · stdout=`93 B` · stderr=`0 B` · total=`93 B` (~23.2 tok) · `43.8 ms` · facts=`3/3`
   > FAIL #26 fail_case (0.00 sec)
   > assertion failed: expected 42 got 7
   > ctest: 25 passed, 1 failed
25. **`ctest_verbose`** (`ctest --test-dir build -V` in `/tmp/cpp-bench`) — rc=`8` · stdout=`210 B` · stderr=`163 B` · total=`373 B` (~93.2 tok) · `43.2 ms` · facts=`3/3`
   > FAIL #26 fail_case (0.00 sec)
   > 26: assertion failed: expected 42 got 7
   > ctest: 25 passed, 1 failed
   > [tkr: compacted 6.6KB -> 97B (98% saved, -220 lines) | raw: /run/user/1000/tokrim/ctest-1797836306-a823d7a9.raw]
   > Output from these tests are in
26. **`docker_info`** (`docker info` in `/home/dev/projects/dens`) — rc=`0` · stdout=`1,535 B` · stderr=`0 B` · total=`1,535 B` (~383.8 tok) · `47.0 ms` · facts=`1/1`
   > Client: Docker Engine - Community
   >  Version: 29.10.1
   >  Context: default
   >  Debug Mode: false
   >  Plugins:
   >   buildx: Docker Buildx (Docker Inc.)
   >     Version: v0.39.1
   >     Path: /usr/libexec/docker/cli-plugins/docker-buildx
   >   compose: Docker Compose
27. **`docker_info_json`** (`docker info --format json` in `/home/dev/projects/dens`) — rc=`0` · stdout=`2,594 B` · stderr=`105 B` · total=`2,699 B` (~674.8 tok) · `48.3 ms` · facts=`1/1`
   > {"Architecture":"x86_64","CDISpecDirs":["/etc/cdi","/var/run/cdi"],"CPUSet":true,"CPUShares":true,"CgroupDriver":"systemd","CgroupVersion":"2","ClientInfo":{"Arch":"amd64","BuildTime":"Tue Nov 24 19:44:34 2026","Context":"default","Debug":f
28. **`docker_images`** (`docker images` in `/home/dev/projects/dens`) — rc=`0` · stdout=`255 B` · stderr=`0 B` · total=`255 B` (~63.8 tok) · `42.5 ms` · facts=`1/1`
   > IMAGE | ID | DISK USAGE | CONTENT SIZE
   > alpine:latest | f59abe656b69 | 14MB | 3.94MB
   > kindest/node@sha256:3489c7674813 | 3489c7674813 | 1.31GB | 383MB
   > rhysd/actionlint:latest | b1934ee5f1c5 | 103MB | 25.3MB
   > tokrim-lab:latest | 1674f747b464 |
29. **`docker_network_ls`** (`docker network ls` in `/home/dev/projects/dens`) — rc=`0` · stdout=`181 B` · stderr=`0 B` · total=`181 B` (~45.2 tok) · `20.3 ms` · facts=`1/1`
   > NETWORK ID | NAME | DRIVER | SCOPE
   > 3402a71d6c4a | bridge | bridge | local
   > f12238e1a559 | host | host | local
   > 15a68ba098e9 | kind | bridge | local
   > b566e463e6eb | none | null | local
30. **`gh_pr_list`** (`gh pr list -R devxdh/tokrim --limit 10` in `/home/dev/projects/dens`) — rc=`0` · stdout=`0 B` · stderr=`0 B` · total=`0 B` (~0.0 tok) · `577.1 ms` · facts=`0/0`
31. **`gh_api_repo`** (`gh api repos/BurntSushi/ripgrep` in `/home/dev/projects/dens`) — rc=`0` · stdout=`1,514 B` · stderr=`100 B` · total=`1,614 B` (~403.5 tok) · `602.1 ms` · facts=`2/2`
   > {"allow_forking":true,"archived":false,"clone_url":"https://github.com/BurntSushi/ripgrep.git","created_at":"2016-03-11T02:02:33Z","default_branch":"master","description":"ripgrep recursively searches directories for a regex pattern while r
32. **`gh_issue_view`** (`gh issue view 2351 -R asyncapi/generator` in `/home/dev/projects/dens`) — rc=`0` · stdout=`3,293 B` · stderr=`0 B` · total=`3,293 B` (~823.2 tok) · `1137.8 ms` · facts=`1/1`
   > title:	[BUG] Any non-JS file in a template's hooks/ directory crashes generation with SyntaxError
   > state:	OPEN
   > author:	bedirhaneren (Bedirhan Eren)
   > labels:	Awaiting Approval
   > comments:	4
   > assignees:
   > projects:
   > milestone:
   > issue-type:
   > parent:
   > sub
33. **`gh_release_view`** (`gh release view 14.1.0 -R BurntSushi/ripgrep` in `/home/dev/projects/dens`) — rc=`0` · stdout=`2,952 B` · stderr=`0 B` · total=`2,952 B` (~738.0 tok) · `616.8 ms` · facts=`1/1`
   > title:	14.1.0
   > tag:	14.1.0
   > draft:	false
   > prerelease:	false
   > immutable:	false
   > author:	github-actions[bot]
   > created:	2024-01-06T19:33:27Z
   > published:	2024-01-06T19:41:59Z
   > url:	https://github.com/BurntSushi/ripgrep/releases/tag/14.1.0
   > asset:	ripgre
34. **`curl_crates_json`** (`curl -sL https://crates.io/api/v1/crates/ripgrep` in `/home/dev/projects/dens`) — rc=`0` · stdout=`0 B` · stderr=`0 B` · total=`0 B` (~0.0 tok) · `86.6 ms` · facts=`0/1` | missing: `ripgrep`
35. **`curl_docs_rs`** (`curl -sL https://docs.rs/serde/latest/serde/` in `/home/dev/projects/dens`) — rc=`0` · stdout=`5,540 B` · stderr=`0 B` · total=`5,540 B` (~1385.0 tok) · `93.9 ms` · facts=`1/1`
   > # Crate serde Copy item path
   > [Source](../src/serde/lib.rs.html#1-279)
   > Expand description
   > ## Serde
   > Serde is a framework for serializing and deserializing Rust data structures efficiently and generically.
   > The Serde ecosystem consists of data
36. **`wget_crates_json`** (`wget -qO- https://crates.io/api/v1/crates/ripgrep` in `/home/dev/projects/dens`) — rc=`8` · stdout=`0 B` · stderr=`0 B` · total=`0 B` (~0.0 tok) · `161.1 ms` · facts=`0/1` | missing: `ripgrep`

