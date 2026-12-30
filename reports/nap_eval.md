# Next-Action Preservation (NAP) Eval (`raw` vs `tkr`)

**Updated:** 2026-12-25  
**Model:** `gemini:gemini-3.1-flash-lite-preview` (`temperature=0.0`)  
**NAP Score:** **20/20 (100.0%)** · **Prompt Tokens:** `18,729` -> `8,269` (**+55.8%**)

> Inspired by **CoACT** (Chen et al., July 2026, arXiv:2607.02911): a compaction is safe only when the model chooses the exact same immediate next action as it would on the raw observation.

| Case | Raw Bytes -> TKR Bytes | Raw Tokens -> TKR Tokens | `raw` Action | `tkr` Action | NAP |
| :--- | :---: | :---: | :--- | :--- | :---: |
| `cargo_pass_next_action` | 1,253 -> 336 | 546 -> 184 | `commit:none` | `commit:none` | **PASS** |
| `cargo_fail_next_action` | 1,051 -> 463 | 464 -> 212 | `edit:src/parser.rs` | `edit:src/parser.rs` | **PASS** |
| `logs_stacktrace_next_action` | 1,580 -> 275 | 722 -> 162 | `read:src/auth.ts` | `read:src/auth.ts` | **PASS** |
| `diff_lockfile_next_action` | 3,179 -> 182 | 2,256 -> 138 | `answer:timeout_secs=30` | `answer:timeout_secs=30` | **PASS** |
| `json_api_next_action` | 6,232 -> 5,774 | 2,537 -> 2,127 | `answer:3` | `answer:3` | **PASS** |
| `kubectl_pods_next_action` | 1,122 -> 1,122 | 334 -> 334 | `logs:payments-worker-7c9f` | `logs:payments-worker-7c9f` | **PASS** |
| `pytest_fail_next_action` | 1,388 -> 607 | 564 -> 208 | `fix:test_rate_limit` | `fix:test_rate_limit` | **PASS** |
| `git_status_next_action` | 379 -> 379 | 162 -> 162 | `diff:src/auth.rs` | `diff:src/auth.rs` | **PASS** |
| `json_truncated_unhealthy_service` | 7,390 -> 4,842 | 2,889 -> 1,733 | `answer:svc-2` | `answer:svc-2` | **PASS** |
| `docker_oom_exit_code` | 923 -> 923 | 575 -> 575 | `answer:137` | `answer:137` | **PASS** |
| `gh_pr_checks_failing_job` | 446 -> 446 | 256 -> 256 | `inspect:musl-smoke` | `inspect:musl-smoke` | **PASS** |
| `tsc_missing_property_file` | 1,159 -> 382 | 476 -> 197 | `edit:src/auth/jwt.ts` | `edit:src/auth/jwt.ts` | **PASS** |
| `go_test_failing_file` | 831 -> 242 | 521 -> 172 | `edit:retry_test.go` | `edit:retry_test.go` | **PASS** |
| `vitest_failing_file` | 1,015 -> 288 | 532 -> 170 | `edit:tests/cache.test.ts` | `edit:tests/cache.test.ts` | **PASS** |
| `pytest_captured_stdout_mode` | 1,485 -> 638 | 571 -> 215 | `answer:half_up_legacy` | `answer:half_up_legacy` | **PASS** |
| `rg_context_constant_value` | 1,465 -> 282 | 606 -> 178 | `answer:4500` | `answer:4500` | **PASS** |
| `multi_file_diff_token_ttl` | 2,488 -> 326 | 1,770 -> 211 | `answer:900` | `answer:900` | **PASS** |
| `html_docs_env_var` | 2,075 -> 1,712 | 496 -> 359 | `answer:tokrim_min_bytes` | `answer:tokrim_min_bytes` | **PASS** |
| `gh_pr_markdown_queue_depth` | 875 -> 875 | 540 -> 540 | `answer:256` | `answer:256` | **PASS** |
| `drain_log_db_host_error` | 3,236 -> 243 | 1,912 -> 136 | `investigate:db-primary-02:5432` | `investigate:db-primary-02:5432` | **PASS** |
