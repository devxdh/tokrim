# Next-Action Preservation (NAP) Eval (`raw` vs `tkr`)

**Updated:** 2026-12-25  
**Model:** `gemini:gemini-3.1-flash-lite-preview` (`temperature=0.0`)  
**NAP Score:** **8/8 (100.0%)** · **Prompt Tokens:** `7,585` -> `3,527` (**+53.5%**)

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
