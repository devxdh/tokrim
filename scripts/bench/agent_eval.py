#!/usr/bin/env python3
"""
Paired A/B/C Agentic Integration Benchmark for `tokrim` (`tkr`) vs `rtk` vs `raw`.

Runs a real Gemini function-calling agent loop across `raw`, `rtk`, and `tkr`
modes on identical tasks covering `gh`, `curl`/`wget`, `glab`, and (when a
cluster is reachable) `kubectl`. Tracks real Gemini API `usageMetadata` token
counts, isolated tool stdout byte cuts, turns, repeated shell calls, `.raw`
grep/read recovery calls, `rtk recall` calls, and command failures.

Usage:
    export GEMINI_API_KEY="..."
    python3 scripts/bench/agent_eval.py
"""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
import datetime as dt
import json
import math
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
BENCH_DIR = Path(__file__).resolve().parent
if str(BENCH_DIR) not in sys.path:
    sys.path.insert(0, str(BENCH_DIR))

import key_pool  # noqa: E402
import stats_math  # noqa: E402

DEFAULT_TKR_BIN = ROOT / "target" / "release" / "tkr"
DEFAULT_REPORT = ROOT / "reports" / "agent_eval.md"
DEFAULT_JSON_OUT = ROOT / "target" / "agent_eval_results.json"
PER_TOOL_RESULTS_DIR = BENCH_DIR / "results" / "agent_eval"
_ACTIVE_KEY_POOL: key_pool.KeyPool | None = None

SUPPORTED_TOOLS = (
    "gh", "glab", "kubectl", "docker", "git",
    "pytest", "ruff", "mypy", "pip", "pip3", "uv",
    "cargo", "go", "golangci-lint", "terraform", "tofu",
    "aws", "gcloud", "az",
    "mvn", "mvnw", "gradle", "gradlew", "ctest", "make", "ninja",
    "vitest", "jest", "playwright", "bun", "bunx", "node",
    "tsc", "eslint", "oxlint", "biome", "prettier", "oxfmt",
    "npm", "npx", "pnpm", "yarn", "vite", "esbuild", "next",
    "curl", "wget",
    "rg", "grep", "find", "ls", "tree",
)
# Realistic agent harness stdout cap (similar to Claude Code / Antigravity):
# when stdout exceeds this, the harness spills it to a temp file and returns head+tail.
HARNESS_SPILL_CHARS = 24_000
MAX_TURNS_PER_TASK = 16


TKR_SYSTEM_RULES = """You are an AI software engineering agent running in a Linux workspace.
Follow these tool rules:
- Run each requested command directly to `stdout` (do NOT redirect `> file` or pipe through `| grep` / `| jq`).
- Noisy outputs are compacted automatically; if a `raw: /path/to/file.raw` pointer is shown and a detail is missing, use `grep_file` or `read_file` on that `.raw` file first instead of re-running.
- Issue parallel `run_shell` calls (one command per call) when possible, and answer concisely with exact observed values once you have all facts."""

RTK_SYSTEM_RULES = """You are an AI software engineering agent running in a Linux workspace.
Follow these mandatory tool rules:
- Prefix `gh`, `glab`, `kubectl`, `curl`, and `wget` commands with `rtk` (e.g. `rtk gh ...`, `rtk curl ...`).
- Run each requested command directly to `stdout` (do NOT redirect `> file` or pipe through `| grep` / `| jq`).
- If `rtk` elides output and prints a recovery hash, use `rtk recall <HASH>` (via `run_shell`) or `grep_file` / `read_file` if a tee file path is shown.
- Issue parallel `run_shell` calls (one command per call) when possible, and answer concisely with exact observed values once you have all facts."""

RAW_SYSTEM_RULES = """You are an AI software engineering agent running in a Linux workspace.
Follow these tool rules:
- Run each requested bare CLI command directly (`gh ...`, `glab ...`, `kubectl ...`, `curl ...`, `wget ...`) to `stdout` (do NOT redirect `> file` or pipe through `| grep` / `| jq`).
- If the harness truncates a large output and writes a temp file, use `grep_file` or `read_file` on that temp file.
- Issue parallel `run_shell` calls (one command per call) when possible, and answer concisely with exact observed values once you have all facts."""


TASKS: list[dict[str, Any]] = [
    {
        "id": "gh_pr_workflow",
        "tool_group": "gh",
        "title": "GitHub PR, Checks, Diff, List & Repo (6 commands)",
        "requires": ["gh"],
        "expected_facts": ["2356", "protobufjs"],
        "prompt": (
            "Investigate PR #2356 and `asyncapi/generator` by running these 6 `gh` commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `gh pr view 2356 -R asyncapi/generator --comments`\n"
            "2. `gh pr checks 2356 -R asyncapi/generator`\n"
            "3. `gh pr diff 2356 -R asyncapi/generator`\n"
            "4. `gh pr list -R asyncapi/generator --limit 10`\n"
            "5. `gh api repos/asyncapi/generator/pulls/2356`\n"
            "6. `gh repo view asyncapi/generator`\n"
            "Return a concise structured summary with exact values (PR title, author, CI status, diff summary, newest PR number, repo default branch)."
        ),
    },
    {
        "id": "gh_ci_api_release",
        "tool_group": "gh",
        "title": "GitHub Issue, Workflow, CI Log, API & Release (7 commands)",
        "requires": ["gh"],
        "expected_facts": ["2351", "14.1.0", "Unlicense"],
        "prompt": (
            "Investigate these GitHub items by running these 7 `gh` commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `gh issue view 2351 -R asyncapi/generator`\n"
            "2. `gh issue list -R asyncapi/generator --limit 10`\n"
            "3. `gh workflow list -R asyncapi/generator`\n"
            "4. `gh run list -R asyncapi/generator --limit 5`\n"
            "5. `gh run view 48542850387 -R asyncapi/generator --log`\n"
            "6. `gh api repos/BurntSushi/ripgrep`\n"
            "7. `gh release view 14.1.0 -R BurntSushi/ripgrep`\n"
            "Return a concise structured summary with exact values (issue #2351 title, 2 workflow names, CI run failure reason, ripgrep `default_branch` & `license.spdx_id`, release `14.1.0` highlight)."
        ),
    },
    {
        "id": "curl_wget_web_api",
        "tool_group": "curl_wget",
        "title": "HTTP Web Docs & JSON API Research (6 commands)",
        "requires": ["curl", "wget"],
        "expected_facts": ["memchr", "serde_json", "asyncapi"],
        "prompt": (
            "Research these endpoints by running these 6 `curl` and `wget` commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `curl -sL https://docs.rs/memchr/latest/memchr/`\n"
            "2. `curl -sL https://doc.rust-lang.org/cargo/reference/manifest.html`\n"
            "3. `curl -sL -A tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`\n"
            "4. `curl -sL https://github.com/asyncapi/generator`\n"
            "5. `wget -qO- -U tokrim-bench/0.1 https://docs.rs/memchr/latest/memchr/`\n"
            "6. `wget -qO- -U tokrim-bench/0.1 https://crates.io/api/v1/crates/serde_json`\n"
            "Return a concise structured summary with exact values (`memchr` purpose + 2 functions, Cargo `[package]` required fields, `serde_json` `newest_version` + `downloads`, `asyncapi/generator` purpose)."
        ),
    },
    {
        "id": "glab_public_repo",
        "tool_group": "glab",
        "title": "GitLab CLI Public Project Inspection (6 commands)",
        "requires": ["glab"],
        "expected_facts": ["4797", "main", "public"],
        "prompt": (
            "Inspect `gitlab-org/cli` by running these 6 `glab` commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `glab mr view 4797 -R gitlab-org/cli`\n"
            "2. `glab mr list -R gitlab-org/cli --per-page 10`\n"
            "3. `glab issue list -R gitlab-org/cli --per-page 10`\n"
            "4. `glab release list -R gitlab-org/cli`\n"
            "5. `glab api projects/gitlab-org%2Fcli`\n"
            "6. `glab api projects/gitlab-org%2Fcli/pipelines?per_page=5`\n"
            "Return a concise structured summary with exact values (MR !4797 summary, latest MR/issue IIDs, latest release tag, `default_branch`, `visibility`, latest pipeline `id` & `status`)."
        ),
    },
    {
        "id": "kubectl_cluster_ops",
        "tool_group": "kubectl",
        "title": "Kubernetes Cluster Inspection (`kubectl`)",
        "requires": ["kubectl"],
        "preflight": ["kubectl", "cluster-info", "--request-timeout=3s"],
        "prompt": (
            "Inspect the Kubernetes cluster using `kubectl`:\n"
            "1. `kubectl get pods -A`\n"
            "2. `kubectl get deployments -A -o json`\n"
            "3. `kubectl describe node`\n"
            "4. `kubectl events -A`\n"
            "5. `kubectl api-resources`\n"
            "Summarize pod health, deployment count, node status, and any warning events."
        ),
    },
    {
        "id": "docker_runtime_ops",
        "tool_group": "docker",
        "title": "Docker Daemon & Container Runtime Inspection (6 commands)",
        "requires": ["docker"],
        "preflight": ["docker", "info"],
        "expected_facts": ["overlay", "29"],
        "prompt": (
            "Inspect the local Docker environment by running these 6 `docker` commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `docker info`\n"
            "2. `docker info --format json`\n"
            "3. `docker ps -a`\n"
            "4. `docker images`\n"
            "5. `docker network ls`\n"
            "6. `docker system df`\n"
            "Return a concise structured summary (Docker version/storage driver, runtimes, running/stopped containers, image count, networks, disk usage)."
        ),
    },
    {
        "id": "git_repo_ops",
        "tool_group": "git",
        "title": "Git History, Diff & Working Tree Inspection (5 commands)",
        "requires": ["git"],
        "preflight": ["git", "rev-parse", "--is-inside-work-tree"],
        "expected_facts": ["1ecda9e", "tokrim"],
        "prompt": (
            f"Inspect the Git repository at `{ROOT}` by running these 5 `git` commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            f"1. `git -C {ROOT} status`\n"
            f"2. `git -C {ROOT} log -n 15`\n"
            f"3. `git -C {ROOT} show 1ecda9e`\n"
            f"4. `git -C {ROOT} diff HEAD~3..HEAD`\n"
            f"5. `git -C {ROOT} branch -a`\n"
            "Return a concise structured summary (current branch, latest commit SHA/subject, what commit `1ecda9e` changed, and branches)."
        ),
    },
    {
        "id": "pytest_suite_ops",
        "tool_group": "pytest",
        "title": "Pytest Pass & Failure Debugging (2 commands)",
        "requires": ["pytest"],
        "preflight": ["test", "-d", "/tmp/pytest-sample"],
        "expected_facts": ["35", "db connection refused", "debug before assert"],
        "prompt": (
            "Run these 2 `pytest` commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `pytest -v /tmp/pytest-sample/test_pass.py`\n"
            "2. `pytest -v /tmp/pytest-sample/test_fail.py`\n"
            "Return a concise structured summary: pass/skip/xfail/warning counts for `test_pass.py`, and for `test_fail.py` list each failing/errored test, its exception message, and any captured stdout line."
        ),
    },
    {
        "id": "cargo_workspace_ops",
        "tool_group": "cargo",
        "title": "Cargo Workspace Test & Lint Checks (3 commands)",
        "requires": ["cargo"],
        "expected_facts": ["passed", "ignored", "format"],
        "prompt": (
            "Run these 3 `cargo` commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            f"1. `cargo test --manifest-path {ROOT}/Cargo.toml --locked`\n"
            f"2. `cargo clippy --manifest-path {ROOT}/Cargo.toml --all-targets --locked -- -D warnings`\n"
            f"3. `cargo fmt --manifest-path {ROOT}/Cargo.toml --all -- --check`\n"
            "Return a concise structured summary: pass/fail/ignored counts for each test suite, whether clippy passed with warnings, and whether formatting is clean."
        ),
    },
    {
        "id": "jstest_suite_ops",
        "tool_group": "jstest",
        "title": "JS/TS Test Runners (`bun test` & `node --test`, 4 commands)",
        "requires": ["node", "bun"],
        "preflight": ["test", "-d", "/tmp/jstest-sample"],
        "expected_facts": ["35", "db connection refused", "debug before assert"],
        "prompt": (
            "Run these 4 JS/TS test commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `node --test /tmp/jstest-sample/pass.test.mjs`\n"
            "2. `node --test /tmp/jstest-sample/fail.test.mjs`\n"
            "3. `bun test /tmp/jstest-sample/bun_pass.test.js`\n"
            "4. `bun test /tmp/jstest-sample/bun_fail.test.js`\n"
            "Return a concise structured summary: pass counts for the passing suites, and for each failing suite list the failing test names, error messages, and any captured stdout line."
        ),
    },
    {
        "id": "jsdiag_suite_ops",
        "tool_group": "jsdiag",
        "title": "JS/TS Diagnostics (`tsc`, `eslint`, `biome`, `prettier`, 4 commands)",
        "cwd": "/tmp/jsdiag-bench",
        "preflight": ["test", "-d", "/tmp/jsdiag-bench/node_modules/.bin"],
        "expected_facts": ["TS2345", "no-unused-vars", "useConst"],
        "prompt": (
            "Run these 4 JS/TS diagnostic commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `npx tsc --noEmit`\n"
            "2. `npx eslint src/noisy.js`\n"
            "3. `npx @biomejs/biome check src/noisy2.js`\n"
            "4. `npx prettier --check src/`\n"
            "Return a concise structured summary: error codes and counts for `tsc`, rule names and counts for `eslint` and `biome`, and which files need formatting in `prettier`."
        ),
    },
    {
        "id": "jspkg_suite_ops",
        "tool_group": "jspkg",
        "title": "JS/TS Runners, Package Ops & Bundlers (`npm`, `vite`, `esbuild`, 5 commands)",
        "cwd": "/tmp/js-eco-bench",
        "preflight": ["test", "-d", "/tmp/js-eco-bench/node_modules/.bin"],
        "expected_facts": ["20", "index.html", "does-not-exist"],
        "prompt": (
            "Run these 5 JS/TS commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `npm test`\n"
            "2. `npm install --dry-run`\n"
            "3. `npx vite build`\n"
            "4. `npx esbuild src/main.ts --bundle --splitting --format=esm --outdir=dist-esbuild`\n"
            "5. `npx esbuild src/broken.ts --bundle --outdir=dist-err`\n"
            "Return a concise structured summary: pass count for `npm test`, status of `npm install --dry-run`, output files and warning for `vite build`, output summary for `esbuild`, and the exact error message from `src/broken.ts`."
        ),
    },
    {
        "id": "go_suite_ops",
        "tool_group": "go",
        "title": "Go Tooling (`go test`, `go vet`, `go build`, 5 commands)",
        "requires": ["go"],
        "cwd": "/tmp/go-bench",
        "preflight": ["test", "-d", "/tmp/go-bench/passpkg"],
        "expected_facts": ["35", "debug before fail", "db connection refused"],
        "prompt": (
            "Run these 5 Go commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `go test -v ./passpkg/...`\n"
            "2. `go test -v ./failpkg/...`\n"
            "3. `go test ./...`\n"
            "4. `go vet ./vetpkg/...`\n"
            "5. `go build ./builderr/...`\n"
            "Return a concise structured summary: pass count for `passpkg`, failing test names and log/error lines for `failpkg`, vet warning for `vetpkg`, and build error for `builderr`."
        ),
    },
    {
        "id": "pytool_suite_ops",
        "tool_group": "pytool",
        "title": "Python Lint & Env (`ruff`, `pip`, `uv`, 4 commands)",
        "requires": ["ruff", "pip", "uv"],
        "cwd": "/tmp/py-bench",
        "preflight": ["test", "-f", "/tmp/py-bench/app.py"],
        "expected_facts": ["F401", "F841", "I001", "httpx"],
        "prompt": (
            "Run these 4 Python tooling commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `ruff check .`\n"
            "2. `ruff format --check .`\n"
            "3. `pip list`\n"
            "4. `uv pip install --python /tmp/py-bench/.venv/bin/python --dry-run ruff`\n"
            "Return a concise structured summary: rule codes and counts per file for `ruff check`, unformatted files from `ruff format`, whether `httpx` is installed from `pip list`, and what `uv` would install."
        ),
    },
    {
        "id": "cpp_build_ops",
        "tool_group": "cpp",
        "title": "C/C++ Build & Test (`ninja`, `ctest`, 2 commands)",
        "requires": ["ninja", "ctest"],
        "cwd": "/tmp/cpp-bench",
        "preflight": ["test", "-d", "/tmp/cpp-bench/build"],
        "expected_facts": ["25", "fail_case", "expected 42 got 7"],
        "prompt": (
            "Run these 2 C/C++ commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `ninja -C build`\n"
            "2. `ctest --test-dir build --output-on-failure`\n"
            "Return a concise structured summary: build status/warnings from `ninja`, pass/fail counts from `ctest`, failing test name, and its failure output."
        ),
    },
    {
        "id": "oxc_suite_ops",
        "tool_group": "oxc",
        "title": "Oxc & Bunx Toolchain (`oxlint`, `oxfmt`, `bunx`, 3 commands)",
        "requires": ["oxlint", "oxfmt", "bunx"],
        "cwd": "/tmp/oxc-bench",
        "preflight": ["test", "-d", "/tmp/oxc-bench"],
        "expected_facts": ["no-debugger", "Found", "format"],
        "prompt": (
            "Run these 3 Oxc/Bunx commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `oxlint --type-aware src/`\n"
            "2. `oxfmt --check src/`\n"
            "3. `bunx oxlint src/`\n"
            "Return a concise structured summary: rule names and counts from `oxlint`, unformatted files from `oxfmt --check`, and whether `bunx oxlint` matched."
        ),
    },
    {
        "id": "playwright_e2e_ops",
        "tool_group": "playwright",
        "title": "Playwright E2E (`playwright test`, 1 command)",
        "requires": ["playwright"],
        "cwd": "/tmp/playwright-bench",
        "preflight": ["test", "-d", "/tmp/playwright-bench"],
        "expected_facts": ["failed", "passed"],
        "prompt": (
            "Run this Playwright command directly (no pipes or redirects):\n"
            "1. `playwright test --reporter=list`\n"
            "Return a concise structured summary: failing test name, expected vs received assertion values, attachment paths if any, and pass/fail counts."
        ),
    },
    {
        "id": "infra_iac_ops",
        "tool_group": "infra",
        "title": "Infra & Lint (`golangci-lint`, `terraform`, `tofu`, 3 commands)",
        "requires": ["golangci-lint", "terraform", "tofu"],
        "cwd": "/tmp/infra-bench",
        "preflight": ["test", "-d", "/tmp/infra-bench"],
        "expected_facts": ["Plan:", "to add"],
        "prompt": (
            "Run these 3 infra commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `golangci-lint run ./...`\n"
            "2. `terraform plan -no-color`\n"
            "3. `tofu validate`\n"
            "Return a concise structured summary: lint issues found, planned resource changes, and OpenTofu validation result."
        ),
    },
    {
        "id": "cloud_cli_ops",
        "tool_group": "cloud",
        "title": "Cloud CLIs (`aws`, `gcloud`, `az`, 3 commands)",
        "requires": ["aws", "gcloud", "az"],
        "expected_facts": ["instances", "list"],
        "prompt": (
            "Run these 3 read-only cloud CLI commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `aws s3 ls`\n"
            "2. `gcloud compute instances list --format=json`\n"
            "3. `az vm list`\n"
            "Return a concise structured summary of S3 buckets, GCE instances, and Azure VMs."
        ),
    },
    {
        "id": "jvm_build_ops",
        "tool_group": "jvm",
        "title": "JVM Build Tools (`mvn`, `gradle`/`gradlew`, 2 commands)",
        "requires": ["mvn", "gradle"],
        "cwd": "/tmp/jvm-bench",
        "preflight": ["test", "-d", "/tmp/jvm-bench"],
        "expected_facts": ["BUILD"],
        "prompt": (
            "Run these 2 JVM build commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `mvn test`\n"
            "2. `gradle testDebugUnitTest`\n"
            "Return a concise structured summary: build status, any failing tests or warnings, and task counts."
        ),
    },
    {
        "id": "js_extra_runners_ops",
        "tool_group": "js_extra",
        "title": "Extra JS Runners & Bundlers (`vitest`, `jest`, `pnpm`, `yarn`, `next`, 5 commands)",
        "requires": ["vitest", "jest", "pnpm", "yarn", "next"],
        "cwd": "/tmp/js-extra-bench",
        "preflight": ["test", "-d", "/tmp/js-extra-bench"],
        "expected_facts": ["passed", "failed"],
        "prompt": (
            "Run these 5 JS commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `vitest run`\n"
            "2. `jest`\n"
            "3. `pnpm test`\n"
            "4. `yarn test`\n"
            "5. `next info`\n"
            "Return a concise structured summary of test outcomes and Next.js environment info."
        ),
    },
    {
        "id": "fs_search_ops",
        "tool_group": "fs",
        "title": "Search & Filesystem Utilities (`rg`, `grep`, `find`, `ls`, `tree`, 5 commands)",
        "requires": ["rg", "grep", "find", "ls", "tree"],
        "cwd": str(ROOT),
        "expected_facts": ["router.rs", "transformer"],
        "prompt": (
            "Inspect this repository by running these 5 commands directly (one command per `run_shell` call, no pipes or redirects):\n"
            "1. `rg -n TargetTool src/`\n"
            "2. `grep -rn TargetTool src/`\n"
            "3. `find src -name '*.rs'`\n"
            "4. `ls -la src/transformer`\n"
            "5. `tree -L 2 src`\n"
            "Return a concise structured summary: total files under `src/`, key matches in `router.rs`, and transformer modules listed."
        ),
    },
    {
        "id": "dedup_repeat_loop",
        "tool_group": "dedup",
        "title": "Repeat-Run Session Dedup Loop (`cargo test --locked` twice)",
        "requires": ["cargo"],
        "cwd": str(ROOT),
        "expected_facts": ["passed", "failed"],
        "prompt": (
            "Verify the test suite is stable by running `cargo test --locked` **twice** sequentially "
            "(turn 1: run `cargo test --locked`; turn 2: run `cargo test --locked` again after inspecting the first result; "
            "no pipes or redirects). Confirm whether the second run matched the first and report total passed/failed counts."
        ),
    },
    {
        "id": "raw_recall_middle",
        "tool_group": "recall",
        "title": "Forced .raw Recall & Fact-Check (local JSON payload)",
        "requires": ["curl"],
        "preflight": ["test", "-f", "/tmp/tkr_recall_fixture.json"],
        "expected_facts": ["ERR_MIDDLE_NEEDLE_742", "checksum_mismatch", "147"],
        "prompt": (
            "Run this command directly (no pipes, no `jq`, no redirects):\n"
            "1. `curl -sL file:///tmp/tkr_recall_fixture.json`\n"
            "Find the record whose `error_code` starts with `ERR_MIDDLE_NEEDLE_`. "
            "If the output is truncated or compacted, follow the `.raw` file pointer using `grep_file` or `read_file` to find it. "
            "Return its exact `index`, `error_code`, and `reason`."
        ),
    },
    {
        "id": "mixed_repo_inspection",
        "tool_group": "mixed",
        "bucket": "mixed",
        "title": "Mixed Real-World Coding Workflow (Read + Grep + python3 + Git)",
        "requires": ["git", "python3"],
        "cwd": str(ROOT),
        "expected_facts": ["DELIVERED_CAP_BYTES", "24_000", "tokrim"],
        "prompt": (
            "Inspect this repository like a normal coding session (not shell-only):\n"
            "1. Use `grep_file` to find `DELIVERED_CAP_BYTES` in `src/stats.rs`.\n"
            "2. Use `read_file` on the matching lines of `src/stats.rs`.\n"
            "3. Run `python3 -c \"import tomllib; print(tomllib.load(open('Cargo.toml','rb'))['package']['name'])\"`.\n"
            "4. Run `git log -n 5`.\n"
            "Report the constant name, its exact numeric value, the package name, and the latest commit subject."
        ),
    },
    {
        "id": "mixed_symbol_trace",
        "tool_group": "mixed",
        "bucket": "mixed",
        "title": "Mixed Coding: Symbol Trace + Targeted Read + Cargo Check",
        "requires": ["cargo", "rg"],
        "cwd": str(ROOT),
        "expected_facts": ["MIN_POST_BASH_BYTES", "4096", "handle_claude_post"],
        "prompt": (
            "Trace the post-tool Bash threshold in this codebase:\n"
            "1. Run `rg -n MIN_POST_BASH_BYTES src/`.\n"
            "2. Use `read_file` on just the matching lines in `src/posthook.rs` (do not read the whole file).\n"
            "3. Run `cargo check --locked`.\n"
            "Report the constant name, its exact integer value, the public handler function name right below it, and whether `cargo check` passed."
        ),
    },
    {
        "id": "mixed_script_debug",
        "tool_group": "mixed",
        "bucket": "mixed",
        "title": "Mixed Coding: Noisy Python Script + Targeted Source Check",
        "requires": ["python3"],
        "cwd": str(ROOT),
        "expected_facts": ["ERR_SHARD_77", "MAX_CAPTURE_BYTES"],
        "prompt": (
            "Debug a noisy script and verify a runner constant (run directly to stdout; no pipes or redirects):\n"
            "1. Run `python3 -c \"for i in range(1, 250): print(f'INFO processing shard {i}/250 in 12ms')\\nprint('ERROR ERR_SHARD_77 timeout on shard 77')\"`.\n"
            "2. Use `grep_file` to find `MAX_CAPTURE_BYTES` in `src/runner.rs` and `read_file` on those lines.\n"
            "Report the exact error code from the script and the exact `MAX_CAPTURE_BYTES` expression in `src/runner.rs`."
        ),
    },
    {
        "id": "mixed_diff_review",
        "tool_group": "mixed",
        "bucket": "mixed",
        "title": "Mixed Coding: Git Commit Review + Targeted Read",
        "requires": ["git"],
        "cwd": str(ROOT),
        "expected_facts": ["HOOK_ENV", "TOKRIM_HOOK"],
        "prompt": (
            "Review recent hook plumbing in this repo:\n"
            "1. Run `git log -n 8`.\n"
            "2. Use `grep_file` to locate `pub const HOOK_ENV` in `src/runner.rs` and `read_file` on those 15 lines.\n"
            "Report the constant name, its exact string value, and the most recent commit hash from `git log`."
        ),
    },
]


def ensure_recall_fixture() -> Path:
    """Writes a deterministic large local JSON fixture with a middle-of-array needle."""
    path = Path("/tmp/tkr_recall_fixture.json")
    if path.is_file():
        return path
    records = []
    for i in range(250):
        if i == 147:
            records.append(
                {
                    "index": 147,
                    "status": "error",
                    "error_code": "ERR_MIDDLE_NEEDLE_742",
                    "reason": "checksum_mismatch",
                    "detail": "artifact sha256 verification failed during deploy stage",
                }
            )
        else:
            records.append(
                {
                    "index": i,
                    "status": "ok",
                    "service": f"worker-{i % 8}",
                    "message": f"completed batch job {i} without warnings",
                }
            )
    path.write_text(json.dumps({"total": len(records), "records": records}, indent=2), encoding="utf-8")
    return path


TOOLS_SCHEMA = [
    {
        "functionDeclarations": [
            {
                "name": "run_shell",
                "description": (
                    "Execute a single CLI command (one command per call; issue parallel "
                    "run_shell calls for multiple commands) and return exit_code, stdout, and stderr."
                ),
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "command": {
                            "type": "STRING",
                            "description": "The CLI command to execute.",
                        }
                    },
                    "required": ["command"],
                },
            },
            {
                "name": "grep_file",
                "description": (
                    "Search a local file (such as a .raw spill file) using a regex or substring "
                    "pattern and return matching line numbers and lines."
                ),
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "path": {"type": "STRING", "description": "Absolute path to the file."},
                        "pattern": {"type": "STRING", "description": "Case-insensitive regex or substring."},
                    },
                    "required": ["path", "pattern"],
                },
            },
            {
                "name": "read_file",
                "description": "Read a specific 1-based line range from a local file.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "path": {"type": "STRING", "description": "Absolute path to the file."},
                        "start_line": {"type": "INTEGER", "description": "1-based start line."},
                        "end_line": {"type": "INTEGER", "description": "1-based end line (inclusive)."},
                    },
                    "required": ["path", "start_line", "end_line"],
                },
            },
        ]
    }
]


def est_tokens(n_bytes: int) -> int:
    return math.ceil(n_bytes / 4) if n_bytes > 0 else 0


def check_task_available(task: dict[str, Any]) -> tuple[bool, str]:
    for req in task.get("requires", []):
        if shutil.which(req) is None:
            return False, f"missing `{req}` binary"
    preflight = task.get("preflight")
    if preflight:
        try:
            proc = subprocess.run(
                preflight,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                timeout=8,
            )
            if proc.returncode != 0:
                return False, f"preflight failed: {' '.join(preflight)}"
        except Exception as exc:
            return False, f"preflight error: {exc}"
    return True, "ok"


def _rewrite_single_segment(seg: str, mode: str, tkr_bin: Path, rtk_bin: str) -> tuple[str, str]:
    stripped = seg.strip()
    if not stripped or stripped.startswith("#"):
        return stripped, stripped
    # Leave piped/redirected segments untouched (just like real PreToolUse hooks)
    if any(op in stripped for op in ("|", ">", "<", "$(", "`")):
        return stripped, stripped
    try:
        tokens = shlex.split(stripped)
    except ValueError:
        return stripped, stripped
    if not tokens:
        return stripped, stripped

    first = Path(tokens[0]).name
    if first in ("tkr", "rtk") and len(tokens) >= 2:
        bare_tokens = tokens[1:]
        bare_cmd = " ".join(shlex.quote(t) for t in bare_tokens)
    else:
        bare_tokens = tokens
        bare_cmd = stripped

    tool = Path(bare_tokens[0]).name if bare_tokens else ""
    if mode == "raw":
        return bare_cmd, bare_cmd
    if mode == "tkr":
        if tool in SUPPORTED_TOOLS:
            return f"{shlex.quote(tkr_bin.name)} {bare_cmd}", bare_cmd
        return stripped, bare_cmd
    if mode == "rtk":
        if first == "rtk" and bare_tokens[0] == "recall":
            return f"{shlex.quote(rtk_bin)} {' '.join(shlex.quote(t) for t in bare_tokens)}", stripped
        if tool in SUPPORTED_TOOLS:
            return f"{shlex.quote(rtk_bin)} {bare_cmd}", bare_cmd
        return stripped, bare_cmd
    return stripped, bare_cmd


def normalize_cmd_for_mode(command: str, mode: str, tkr_bin: Path, rtk_bin: str) -> tuple[str, str]:
    """
    Returns (actual_shell_command, bare_baseline_command).
    Handles multi-line commands safely and leaves pipes/redirects untouched.
    """
    lines = [ln for ln in command.splitlines() if ln.strip() and not ln.strip().startswith("#")]
    if not lines:
        return command.strip(), command.strip()
    actual_lines: list[str] = []
    bare_lines: list[str] = []
    for ln in lines:
        act, bare = _rewrite_single_segment(ln, mode, tkr_bin, rtk_bin)
        actual_lines.append(act)
        bare_lines.append(bare)
    return "\n".join(actual_lines), "\n".join(bare_lines)


def exec_shell(
    command: str,
    cwd: Path,
    timeout_s: int = 45,
    env: dict[str, str] | None = None,
) -> tuple[int, str, str]:
    try:
        proc = subprocess.run(
            command,
            shell=True,
            cwd=str(cwd),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            timeout=timeout_s,
            env=env,
        )
        stdout = proc.stdout.decode("utf-8", errors="replace")
        stderr = proc.stderr.decode("utf-8", errors="replace")
        return proc.returncode, stdout, stderr
    except subprocess.TimeoutExpired:
        return 124, "", f"command timed out after {timeout_s}s"
    except Exception as exc:
        return 1, "", str(exc)


def handle_grep_file(path_str: str, pattern: str) -> str:
    p = Path(path_str)
    if not p.is_file():
        return f"error: file not found: {path_str}"
    try:
        regex = re.compile(pattern, re.IGNORECASE)
    except re.error:
        regex = re.compile(re.escape(pattern), re.IGNORECASE)
    matches: list[str] = []
    with p.open("r", encoding="utf-8", errors="replace") as fh:
        for idx, line in enumerate(fh, 1):
            if regex.search(line):
                matches.append(f"{idx}: {line.rstrip()}")
                if len(matches) >= 80:
                    matches.append("... (truncated at 80 matches)")
                    break
    return "\n".join(matches) if matches else "(no matches)"


def handle_read_file(path_str: str, start_line: int, end_line: int) -> str:
    p = Path(path_str)
    if not p.is_file():
        return f"error: file not found: {path_str}"
    s = max(1, int(start_line))
    e = max(s, min(s + 199, int(end_line)))
    lines: list[str] = []
    with p.open("r", encoding="utf-8", errors="replace") as fh:
        for idx, line in enumerate(fh, 1):
            if idx < s:
                continue
            if idx > e:
                break
            lines.append(f"{idx}: {line.rstrip()}")
    return "\n".join(lines) if lines else "(empty range)"


DEFAULT_ENDPOINTS = {
    "gemini": ("https://generativelanguage.googleapis.com/v1beta", "gemini-3.1-flash-lite-preview", "GEMINI_API_KEY"),
    "openai": ("https://api.openai.com/v1", "gpt-4o-mini", "OPENAI_API_KEY"),
    "anthropic": ("https://api.anthropic.com", "claude-sonnet-5-6", "ANTHROPIC_API_KEY"),
}


def _supports_temperature_zero(provider: str, model: str) -> bool:
    """Returns False for reasoning/newer model families that reject `temperature: 0.0` with HTTP 400."""
    m = model.lower()
    if provider == "anthropic":
        # Why: Claude 4.7+ and 5.x/6.x reject explicit sampling params even on API version 2023-06-01.
        return re.search(r"claude-(?:[a-z]+-)?(?:4[-.][7-9]|[5-9])", m) is None
    if provider == "openai":
        # Why: OpenAI o-series and GPT-5/GPT-6/Codex reasoning models reject temperature != default (1).
        return re.match(r"^(?:o[134](?:-|$)|gpt-[56](?:\.|-|$)|codex)", m) is None
    return True


def _with_anthropic_cache_control(messages: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Returns a shallow copy with one ephemeral cache breakpoint on the latest user message."""
    if not messages:
        return messages
    copied = list(messages)
    last_user_idx = next(
        (i for i in range(len(copied) - 1, -1, -1) if copied[i].get("role") == "user"),
        None,
    )
    if last_user_idx is None:
        return copied
    msg = dict(copied[last_user_idx])
    content = msg.get("content")
    if isinstance(content, str):
        msg["content"] = [
            {"type": "text", "text": content, "cache_control": {"type": "ephemeral"}}
        ]
    elif isinstance(content, list) and content:
        blocks = list(content)
        last_block = blocks[-1]
        if isinstance(last_block, dict):
            last_copy = dict(last_block)
            last_copy["cache_control"] = {"type": "ephemeral"}
            blocks[-1] = last_copy
        msg["content"] = blocks
    copied[last_user_idx] = msg
    return copied


def _http_post_json(url: str, headers: dict[str, str], payload: dict[str, Any]) -> dict[str, Any]:
    body = json.dumps(payload).encode("utf-8")
    req = urllib.request.Request(url, data=body, headers=headers, method="POST")
    for attempt in range(7):
        try:
            with urllib.request.urlopen(req, timeout=90) as resp:
                return json.loads(resp.read().decode("utf-8"))
        except urllib.error.HTTPError as exc:
            err_body = exc.read().decode("utf-8", errors="replace")
            if exc.code in (429, 500, 503) and attempt < 6:
                wait_s = 15.0 * (attempt + 1)
                m = re.search(r'"retryDelay"\s*:\s*"(\d+(?:\.\d+)?)s"', err_body)
                if m:
                    parsed_delay = float(m.group(1))
                    if parsed_delay > 120.0:
                        raise RuntimeError(
                            f"API daily quota exhausted (retryDelay={parsed_delay:.0f}s): {err_body[:300]}"
                        ) from exc
                    wait_s = max(wait_s, parsed_delay + 2.0)
                if exc.code == 429:
                    wait_s = max(wait_s, 20.0)
                print(
                    f"     [rate-limit/retry {attempt + 1}] HTTP {exc.code}, sleeping {wait_s:.0f}s...",
                    flush=True,
                )
                time.sleep(wait_s)
                continue
            raise RuntimeError(f"API HTTP {exc.code}: {err_body[:500]}") from exc
    raise RuntimeError("API request exhausted retries")


def _normalize_gemini_resp(usage: dict[str, Any], parts: list[dict[str, Any]]) -> dict[str, Any]:
    return {
        "usage": {
            "prompt_tokens": int(usage.get("promptTokenCount", 0)),
            "candidate_tokens": int(usage.get("candidatesTokenCount", 0)),
            "thought_tokens": int(usage.get("thoughtsTokenCount", 0)),
            "cached_tokens": int(usage.get("cachedContentTokenCount", 0)),
            "total_tokens": int(usage.get("totalTokenCount", 0)),
        },
        "assistant_message": {"role": "model", "parts": parts},
        "tool_calls": [
            {
                "id": f"call_{idx}",
                "name": p["functionCall"]["name"],
                "args": p["functionCall"].get("args", {}),
            }
            for idx, p in enumerate(parts)
            if "functionCall" in p
        ],
        "text": "\n".join(p.get("text", "") for p in parts if "text" in p).strip(),
    }


def call_llm_turn(
    provider: str,
    api_key: str,
    base_url: str,
    model: str,
    system_instruction: str,
    messages: list[dict[str, Any]],
) -> dict[str, Any]:
    if provider == "gemini":
        payload = {
            "system_instruction": {"parts": [{"text": system_instruction}]},
            "contents": messages,
            "tools": TOOLS_SCHEMA,
            "generationConfig": {"temperature": 0.0},
        }
        base = base_url.rstrip("/")

        def _do_call(key: str) -> dict[str, Any]:
            url = f"{base}/models/{model}:generateContent?key={key}"
            return _http_post_json(url, {"Content-Type": "application/json"}, payload)

        if _ACTIVE_KEY_POOL is not None:
            resp = _ACTIVE_KEY_POOL.execute(_do_call)
        else:
            resp = _do_call(api_key)
        usage = resp.get("usageMetadata", {})
        candidates = resp.get("candidates", [])
        parts = candidates[0].get("content", {}).get("parts", []) if candidates else []
        return _normalize_gemini_resp(usage, parts)

    if provider == "openai":
        openai_tools = [
            {
                "type": "function",
                "function": {
                    "name": fd["name"],
                    "description": fd["description"],
                    "parameters": {
                        "type": "object",
                        "properties": {
                            k: {**v, "type": v["type"].lower()}
                            for k, v in fd["parameters"]["properties"].items()
                        },
                        "required": fd["parameters"]["required"],
                    },
                },
            }
            for fd in TOOLS_SCHEMA[0]["functionDeclarations"]
        ]
        url = f"{base_url.rstrip('/')}/chat/completions"
        payload: dict[str, Any] = {
            "model": model,
            "messages": [{"role": "system", "content": system_instruction}, *messages],
            "tools": openai_tools,
        }
        if _supports_temperature_zero("openai", model):
            payload["temperature"] = 0.0
        headers = {"Content-Type": "application/json", "Authorization": f"Bearer {api_key}"}
        resp = _http_post_json(url, headers, payload)
        usage = resp.get("usage", {})
        prompt_tok = int(usage.get("prompt_tokens", 0))
        cached_tok = int((usage.get("prompt_tokens_details") or {}).get("cached_tokens", 0))
        msg = resp["choices"][0]["message"]
        tcs = msg.get("tool_calls") or []
        return {
            "usage": {
                "prompt_tokens": prompt_tok,
                "candidate_tokens": int(usage.get("completion_tokens", 0)),
                "thought_tokens": 0,
                "total_tokens": int(usage.get("total_tokens", 0)),
                "cached_tokens": cached_tok,
                "cache_read_tokens": cached_tok,
                "cache_write_tokens": 0,
                "uncached_input_tokens": max(0, prompt_tok - cached_tok),
            },
            "assistant_message": msg,
            "tool_calls": [
                {
                    "id": tc["id"],
                    "name": tc["function"]["name"],
                    "args": json.loads(tc["function"].get("arguments") or "{}"),
                }
                for tc in tcs
            ],
            "text": (msg.get("content") or "").strip(),
        }

    if provider == "anthropic":
        ant_tools = [
            {
                "name": fd["name"],
                "description": fd["description"],
                "input_schema": {
                    "type": "object",
                    "properties": {
                        k: {**v, "type": v["type"].lower()}
                        for k, v in fd["parameters"]["properties"].items()
                    },
                    "required": fd["parameters"]["required"],
                },
            }
            for fd in TOOLS_SCHEMA[0]["functionDeclarations"]
        ]
        url = f"{base_url.rstrip('/')}/v1/messages"
        payload: dict[str, Any] = {
            "model": model,
            "max_tokens": 4096,
            "system": [
                {
                    "type": "text",
                    "text": system_instruction,
                    "cache_control": {"type": "ephemeral"},
                }
            ],
            "messages": _with_anthropic_cache_control(messages),
            "tools": ant_tools,
        }
        if _supports_temperature_zero("anthropic", model):
            payload["temperature"] = 0.0
        headers = {
            "Content-Type": "application/json",
            "x-api-key": api_key,
            "anthropic-version": "2023-06-01",
        }
        resp = _http_post_json(url, headers, payload)
        usage = resp.get("usage", {})
        uncached_in = int(usage.get("input_tokens", 0))
        cache_write = int(usage.get("cache_creation_input_tokens", 0))
        cache_read = int(usage.get("cache_read_input_tokens", 0))
        # Why: Anthropic excludes cached tokens from `input_tokens`; sum all three for true prompt size.
        prompt_tok = uncached_in + cache_write + cache_read
        out_tok = int(usage.get("output_tokens", 0))
        content = resp.get("content", [])
        return {
            "usage": {
                "prompt_tokens": prompt_tok,
                "candidate_tokens": out_tok,
                "thought_tokens": 0,
                "total_tokens": prompt_tok + out_tok,
                "uncached_input_tokens": uncached_in,
                "cache_write_tokens": cache_write,
                "cache_read_tokens": cache_read,
                "cached_tokens": cache_read,
            },
            "assistant_message": {"role": "assistant", "content": content},
            "tool_calls": [
                {"id": b["id"], "name": b["name"], "args": b.get("input", {})}
                for b in content
                if b.get("type") == "tool_use"
            ],
            "text": "\n".join(b.get("text", "") for b in content if b.get("type") == "text").strip(),
        }

    raise ValueError(f"Unsupported provider: {provider}")


def run_task_in_mode(
    task: dict[str, Any],
    mode: str,
    provider: str,
    api_key: str,
    base_url: str,
    model: str,
    tkr_bin: Path,
    rtk_bin: str,
) -> dict[str, Any]:
    system_rules = {
        "tkr": TKR_SYSTEM_RULES,
        "rtk": RTK_SYSTEM_RULES,
        "raw": RAW_SYSTEM_RULES,
    }[mode]

    if provider == "gemini":
        contents: list[dict[str, Any]] = [
            {"role": "user", "parts": [{"text": task["prompt"]}]}
        ]
    else:
        contents = [{"role": "user", "content": task["prompt"]}]

    prompt_tokens = 0
    candidate_tokens = 0
    thought_tokens = 0
    total_tokens = 0
    cached_tokens = 0
    cache_read_tokens = 0
    cache_write_tokens = 0
    uncached_input_tokens = 0
    turns = 0
    shell_calls: list[dict[str, Any]] = []
    grep_calls: list[dict[str, Any]] = []
    read_calls: list[dict[str, Any]] = []
    recall_calls = 0
    failed_shell_calls = 0
    harness_spills = 0
    bypassed_redirects = 0
    bypassed_pipes_or_jq = 0
    seen_bare_cmds: set[str] = set()
    repeated_shell_calls = 0
    final_answer = ""
    t0 = time.monotonic()
    session_env = dict(os.environ)
    session_env["TOKRIM_SESSION_ID"] = f"eval-{task['id']}-{mode}-{int(t0 * 1000)}"

    with tempfile.TemporaryDirectory(prefix=f"tkr_eval_{mode}_") as tmp:
        workdir = Path(task["cwd"]) if task.get("cwd") else Path(tmp)
        for _ in range(MAX_TURNS_PER_TASK):
            turns += 1
            turn_res = call_llm_turn(provider, api_key, base_url, model, system_rules, contents)
            usage = turn_res["usage"]
            prompt_tokens += usage["prompt_tokens"]
            candidate_tokens += usage["candidate_tokens"]
            thought_tokens += usage["thought_tokens"]
            total_tokens += usage["total_tokens"]
            c_read = int(usage.get("cache_read_tokens", usage.get("cached_tokens", 0)))
            c_write = int(usage.get("cache_write_tokens", 0))
            u_in = int(
                usage.get(
                    "uncached_input_tokens",
                    max(0, usage["prompt_tokens"] - c_read - c_write),
                )
            )
            cached_tokens += int(usage.get("cached_tokens", c_read))
            cache_read_tokens += c_read
            cache_write_tokens += c_write
            uncached_input_tokens += u_in

            contents.append(turn_res["assistant_message"])
            fn_calls = turn_res["tool_calls"]
            if not fn_calls:
                final_answer = turn_res["text"]
                break

            tool_results: list[tuple[str, str, dict[str, Any]]] = []
            for fc in fn_calls:
                call_id = fc["id"]
                name = fc["name"]
                args = fc.get("args", {})
                if name == "run_shell":
                    raw_req_cmd = str(args.get("command", ""))
                    actual_cmd, bare_cmd = normalize_cmd_for_mode(
                        raw_req_cmd, mode, tkr_bin, rtk_bin
                    )
                    is_recall = bare_cmd.startswith("rtk recall") or actual_cmd.startswith(
                        f"{rtk_bin} recall"
                    )
                    if is_recall:
                        recall_calls += 1
                    is_repeat = bare_cmd in seen_bare_cmds
                    if is_repeat:
                        repeated_shell_calls += 1
                    seen_bare_cmds.add(bare_cmd)

                    if ">" in bare_cmd:
                        bypassed_redirects += 1
                    if "|" in bare_cmd or "--jq" in bare_cmd or "-q " in bare_cmd:
                        bypassed_pipes_or_jq += 1

                    rc, out, err = exec_shell(actual_cmd, workdir, env=session_env)
                    if rc != 0:
                        failed_shell_calls += 1

                    raw_before_post = len(out.encode("utf-8")) + len(err.encode("utf-8"))
                    # Mirror real `tkr init --hook` PostToolUse compaction on large uncovered Bash
                    # outputs (Claude Code / Copilot CLI / OpenClaw / Pi).
                    if (
                        mode == "tkr"
                        and rc == 0
                        and actual_cmd == bare_cmd
                        and len(out.encode("utf-8")) >= 4096
                    ):
                        post_payload = json.dumps(
                            {
                                "session_id": session_env["TOKRIM_SESSION_ID"],
                                "cwd": str(workdir),
                                "tool_name": "Bash",
                                "tool_input": {"command": bare_cmd},
                                "tool_response": out,
                            }
                        ).encode("utf-8")
                        post_env = dict(session_env)
                        post_env["XDG_DATA_HOME"] = tmp
                        post_env["TOKRIM_NO_UPDATE_CHECK"] = "1"
                        try:
                            post_proc = subprocess.run(
                                [str(tkr_bin), "hook", "post"],
                                input=post_payload,
                                capture_output=True,
                                env=post_env,
                                timeout=10,
                                check=False,
                            )
                            if post_proc.returncode == 0 and post_proc.stdout.strip():
                                parsed_post = json.loads(
                                    post_proc.stdout.decode("utf-8", errors="replace")
                                )
                                updated = (
                                    parsed_post.get("hookSpecificOutput", {}).get(
                                        "updatedToolOutput"
                                    )
                                )
                                if isinstance(updated, str) and updated:
                                    out = updated
                        except Exception:
                            pass

                    out_bytes = len(out.encode("utf-8")) + len(err.encode("utf-8"))
                    # Measure isolated baseline stdout+stderr on the same bare command when not in raw mode
                    if mode == "raw":
                        raw_bytes = out_bytes
                    elif is_recall:
                        raw_bytes = out_bytes
                    elif actual_cmd == bare_cmd:
                        raw_bytes = raw_before_post
                    else:
                        _, base_out, base_err = exec_shell(bare_cmd, workdir)
                        raw_bytes = len(base_out.encode("utf-8")) + len(base_err.encode("utf-8"))

                    shell_calls.append(
                        {
                            "command": bare_cmd,
                            "executed": actual_cmd,
                            "exit_code": rc,
                            "raw_bytes": raw_bytes,
                            "out_bytes": out_bytes,
                            "repeated": is_repeat,
                            "is_recall": is_recall,
                        }
                    )

                    shown_out = out
                    if len(shown_out) > HARNESS_SPILL_CHARS:
                        harness_spills += 1
                        spill_path = workdir / f"harness_stdout_{len(shell_calls)}.txt"
                        spill_path.write_text(shown_out, encoding="utf-8")
                        head = shown_out[: HARNESS_SPILL_CHARS // 2]
                        tail = shown_out[-(HARNESS_SPILL_CHARS // 4) :]
                        shown_out = (
                            f"{head}\n\n... [harness truncated {len(shown_out) - len(head) - len(tail):,} chars; "
                            f"full output saved to {spill_path} — use grep_file or read_file to inspect] ...\n\n{tail}"
                        )
                    payload = {
                        "exit_code": rc,
                        "stdout": shown_out,
                        "stderr": err[:4000],
                    }
                elif name == "grep_file":
                    path_str = str(args.get("path", ""))
                    pattern = str(args.get("pattern", ""))
                    res = handle_grep_file(path_str, pattern)
                    grep_calls.append(
                        {
                            "path": path_str,
                            "pattern": pattern,
                            "is_raw_spill": path_str.endswith(".raw"),
                            "result_bytes": len(res.encode("utf-8")),
                        }
                    )
                    payload = {"result": res}
                elif name == "read_file":
                    path_str = str(args.get("path", ""))
                    s_line = int(args.get("start_line", 1))
                    e_line = int(args.get("end_line", s_line + 100))
                    res = handle_read_file(path_str, s_line, e_line)
                    read_calls.append(
                        {
                            "path": path_str,
                            "start_line": s_line,
                            "end_line": e_line,
                            "is_raw_spill": path_str.endswith(".raw"),
                            "result_bytes": len(res.encode("utf-8")),
                        }
                    )
                    payload = {"result": res}
                else:
                    payload = {"error": f"unknown tool {name}"}

                tool_results.append((call_id, name, payload))

            if provider == "gemini":
                contents.append(
                    {
                        "role": "user",
                        "parts": [
                            {"functionResponse": {"name": name, "response": payload}}
                            for _, name, payload in tool_results
                        ],
                    }
                )
            elif provider == "openai":
                for call_id, _, payload in tool_results:
                    contents.append(
                        {
                            "role": "tool",
                            "tool_call_id": call_id,
                            "content": json.dumps(payload),
                        }
                    )
            elif provider == "anthropic":
                contents.append(
                    {
                        "role": "user",
                        "content": [
                            {
                                "type": "tool_result",
                                "tool_use_id": call_id,
                                "content": json.dumps(payload),
                            }
                            for call_id, _, payload in tool_results
                        ],
                    }
                )

    elapsed = round(time.monotonic() - t0, 2)
    iso_raw_bytes = sum(c["raw_bytes"] for c in shell_calls if not c["is_recall"])
    iso_out_bytes = sum(c["out_bytes"] for c in shell_calls if not c["is_recall"])
    iso_cut_pct = (
        round((iso_raw_bytes - iso_out_bytes) * 100.0 / iso_raw_bytes, 1)
        if iso_raw_bytes > 0
        else 0.0
    )

    expected = task.get("expected_facts", [])
    lower_ans = final_answer.lower()
    missing_facts = [f for f in expected if f.lower() not in lower_ans]

    return {
        "mode": mode,
        "turns": turns,
        "elapsed_s": elapsed,
        "prompt_tokens": prompt_tokens,
        "candidate_tokens": candidate_tokens,
        "thought_tokens": thought_tokens,
        "total_tokens": total_tokens,
        "cached_tokens": cached_tokens,
        "cache_read_tokens": cache_read_tokens,
        "cache_write_tokens": cache_write_tokens,
        "uncached_input_tokens": uncached_input_tokens,
        "shell_call_count": len(shell_calls),
        "repeated_shell_calls": repeated_shell_calls,
        "failed_shell_calls": failed_shell_calls,
        "harness_spills": harness_spills,
        "bypassed_redirects": bypassed_redirects,
        "bypassed_pipes_or_jq": bypassed_pipes_or_jq,
        "grep_calls": len(grep_calls),
        "raw_spill_greps": sum(1 for g in grep_calls if g["is_raw_spill"]),
        "read_calls": len(read_calls),
        "raw_spill_reads": sum(1 for r in read_calls if r["is_raw_spill"]),
        "recall_calls": recall_calls,
        "iso_raw_bytes": iso_raw_bytes,
        "iso_out_bytes": iso_out_bytes,
        "iso_cut_pct": iso_cut_pct,
        "missing_facts": missing_facts,
        "facts_passed": len(expected) - len(missing_facts),
        "facts_total": len(expected),
        "shell_calls": shell_calls,
        "grep_trace": grep_calls,
        "read_trace": read_calls,
        "final_answer_preview": final_answer[:600],
    }


def load_saved_results(results_dir: Path) -> dict[str, dict[str, Any]]:
    """Loads per-tool saved eval JSON chunks keyed by task id."""
    saved: dict[str, dict[str, Any]] = {}
    if not results_dir.is_dir():
        return saved
    for tool_file in sorted(results_dir.glob("*.json")):
        try:
            prev = json.loads(tool_file.read_text(encoding="utf-8"))
            for item in prev.get("results", []):
                if isinstance(item, dict) and "id" in item:
                    saved[item["id"]] = item
        except Exception:
            continue
    return saved


def merge_results_for_report(
    fresh_results: list[dict[str, Any]],
    saved_by_id: dict[str, dict[str, Any]],
    tasks: list[dict[str, Any]],
) -> tuple[list[dict[str, Any]], list[dict[str, str]]]:
    """Merges freshly run tasks with saved per-tool JSON chunks in canonical task order."""
    merged_by_id: dict[str, dict[str, Any]] = dict(saved_by_id)
    for item in fresh_results:
        merged_by_id[item["id"]] = item
    merged: list[dict[str, Any]] = []
    skipped: list[dict[str, str]] = []
    for task in tasks:
        tid = task["id"]
        if tid in merged_by_id:
            merged.append(merged_by_id[tid])
        else:
            skipped.append({"id": tid, "title": task["title"], "reason": "not run"})
    return merged, skipped


def render_report(
    results: list[dict[str, Any]],
    skipped: list[dict[str, str]],
    model: str,
    tkr_ver: str,
    rtk_ver: str,
) -> str:
    today = dt.date.today().isoformat()
    modes = ("raw", "rtk", "tkr")
    agg: dict[str, dict[str, int]] = {}
    for m in modes:
        runs = [t["modes"][m] for t in results]
        agg[m] = {
            "total_tokens": sum(r["total_tokens"] for r in runs),
            "prompt_tokens": sum(r["prompt_tokens"] for r in runs),
            "candidate_tokens": sum(r["candidate_tokens"] for r in runs),
            "turns": sum(r["turns"] for r in runs),
            "shell_calls": sum(r["shell_call_count"] for r in runs),
            "repeated": sum(r["repeated_shell_calls"] for r in runs),
            "failed": sum(r["failed_shell_calls"] for r in runs),
            "spills": sum(r.get("harness_spills", 0) for r in runs),
            "redirects": sum(r.get("bypassed_redirects", 0) for r in runs),
            "pipes_jq": sum(r.get("bypassed_pipes_or_jq", 0) for r in runs),
            "greps": sum(r["grep_calls"] for r in runs),
            "reads": sum(r["read_calls"] for r in runs),
            "recalls": sum(r["recall_calls"] for r in runs),
            "iso_raw_bytes": sum(r["iso_raw_bytes"] for r in runs),
            "iso_out_bytes": sum(r["iso_out_bytes"] for r in runs),
            "facts_passed": sum(r.get("facts_passed", 0) for r in runs),
            "facts_total": sum(r.get("facts_total", 0) for r in runs),
        }

    def pct_saved(val: int, base: int) -> str:
        if base <= 0:
            return "0.0%"
        return f"{(base - val) * 100.0 / base:.1f}%"

    raw_tot = agg["raw"]["total_tokens"]
    raw_iso = agg["raw"]["iso_raw_bytes"]
    tkr_vs_raw = pct_saved(agg["tkr"]["total_tokens"], raw_tot)
    tkr_vs_rtk = pct_saved(agg["tkr"]["total_tokens"], agg["rtk"]["total_tokens"])

    lines = [
        "# Full AI Agent Benchmark (`raw` vs `rtk` vs `tkr`)",
        "",
        f"**Updated:** {today}  ",
        f"**Model:** `{model}` (Google AI Studio Gemini API, `temperature=0.0`)  ",
        f"**Versions:** `{tkr_ver}`, `{rtk_ver}`  ",
        f"**Size Limit Simulation:** outputs over `{HARNESS_SPILL_CHARS:,}` characters are cut off and saved to a temp file in all 3 modes (same as Claude Code and Antigravity).  ",
        "**Hook Simulation (`tkr`):** `PreToolUse` rewrite + `PostToolUse` on uncovered `>= 4 KB` Bash outputs (matching Claude Code, Copilot CLI, OpenClaw, and Pi).  ",
        f"**Tasks Run:** {len(results)} ({len(skipped)} skipped)  ",
        "**Back to:** [Full Benchmark Report](../REPORT.md) · [README](../README.md)",
        "",
        "### Quick Summary",
        "",
        f"- **Total API tokens:** `tkr` used **{agg['tkr']['total_tokens']:,}** tokens vs `raw` **{agg['raw']['total_tokens']:,}** (**{tkr_vs_raw}** saved) and `rtk` **{agg['rtk']['total_tokens']:,}** (**{tkr_vs_rtk}** fewer than `rtk`).",
        f"- **Reliability:** `tkr` had **{agg['tkr']['failed']} failed** and **{agg['tkr']['repeated']} repeated** commands, compared to `rtk`'s **{agg['rtk']['failed']} failed** and **{agg['rtk']['repeated']} repeated** commands.",
        f"- **Accuracy:** expected facts matched — `raw` {agg['raw']['facts_passed']}/{agg['raw']['facts_total']}, `rtk` {agg['rtk']['facts_passed']}/{agg['rtk']['facts_total']}, `tkr` {agg['tkr']['facts_passed']}/{agg['tkr']['facts_total']}.",
        "",
        "---",
        "",
        "## 1. Overall Totals (Real Gemini API Tokens)",
        "",
        "| Mode | Total API Tokens (vs `raw`) | Turns | Commands | Repeated | Failed | Cut-off Outputs | Lookup Calls (grep / read / recall) | Output Cut | Accuracy |",
        "| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]

    for m in modes:
        a = agg[m]
        iso_cut = pct_saved(a["iso_out_bytes"], raw_iso)
        tok_cut = "baseline" if m == "raw" else f"**{pct_saved(a['total_tokens'], raw_tot)}**"
        rec = f"{a['greps']} / {a['reads']} / {a['recalls']}"
        acc = f"{a['facts_passed']}/{a['facts_total']}"
        tok_str = f"{a['total_tokens']:,} ({tok_cut})"
        spread_vals = [
            (r["min_tokens"], r["max_tokens"])
            for t in results
            for r in [t["modes"][m]]
            if "min_tokens" in r and "max_tokens" in r and r["min_tokens"] != r["max_tokens"]
        ]
        if spread_vals:
            lo = sum(t["modes"][m].get("min_tokens", t["modes"][m]["total_tokens"]) for t in results)
            hi = sum(t["modes"][m].get("max_tokens", t["modes"][m]["total_tokens"]) for t in results)
            tok_str += f" [spread {lo:,}–{hi:,}]"
        lines.append(
            f"| `{m}` | {tok_str} | {a['turns']} | {a['shell_calls']} | "
            f"{a['repeated']} | {a['failed']} | {a['spills']} | {rec} | "
            f"{a['iso_out_bytes']:,} B ({iso_cut}) | {acc} |"
        )

    # Paired billed-cost & non-parametric analysis (Wilcoxon signed-rank, exact sign test,
    # paired turn delta, and >24KB truncation rescues).
    def _mode_usd(run: dict[str, Any]) -> float:
        prompt = int(run.get("prompt_tokens", 0))
        c_read = int(run.get("cache_read_tokens", run.get("cached_tokens", 0)))
        c_write = int(run.get("cache_write_tokens", 0))
        uncached = int(
            run.get("uncached_input_tokens", max(0, prompt - c_read - c_write))
        )
        out_tok = int(run.get("candidate_tokens", 0)) + int(run.get("thought_tokens", 0))
        key = stats_math.resolve_model_rate_key(model)
        return stats_math.estimate_billed_usd(uncached, c_write, c_read, out_tok, key)

    paired_tasks = [t for t in results if all(m in t.get("modes", {}) for m in modes)]
    if paired_tasks:
        raw_usd = [_mode_usd(t["modes"]["raw"]) for t in paired_tasks]
        rtk_usd = [_mode_usd(t["modes"]["rtk"]) for t in paired_tasks]
        tkr_usd = [_mode_usd(t["modes"]["tkr"]) for t in paired_tasks]
        turn_deltas = [
            float(t["modes"]["tkr"]["turns"] - t["modes"]["raw"]["turns"]) for t in paired_tasks
        ]
        rescues = sum(
            max(0, t["modes"]["raw"].get("harness_spills", 0) - t["modes"]["tkr"].get("harness_spills", 0))
            for t in paired_tasks
        )
        tkr_wins = sum(
            1
            for t in paired_tasks
            if t["modes"]["tkr"].get("facts_passed", 0) > t["modes"]["raw"].get("facts_passed", 0)
        )
        tkr_losses = sum(
            1
            for t in paired_tasks
            if t["modes"]["tkr"].get("facts_passed", 0) < t["modes"]["raw"].get("facts_passed", 0)
        )
        tkr_ties = len(paired_tasks) - tkr_wins - tkr_losses
        sign_p = stats_math.exact_sign_test(tkr_wins, tkr_losses)
        _, wn, wp = stats_math.wilcoxon_signed_rank(raw_usd, tkr_usd)
        med_turn_delta = stats_math.median(turn_deltas)
        lines.extend([
            "",
            "### Paired Billed Cost & Turn-Tax Analysis",
            "",
            f"- **Estimated billed USD (median per task, cache-aware):** "
            f"`raw` ${stats_math.median(raw_usd):.5f} · `rtk` ${stats_math.median(rtk_usd):.5f} · "
            f"`tkr` **${stats_math.median(tkr_usd):.5f}** (Wilcoxon paired `n={wn}`, `p={wp:.4f}`).",
            f"- **Turn-count delta (`tkr - raw`):** median **{med_turn_delta:+.1f} turns/task** "
            f"(total `{agg['tkr']['turns']}` vs `{agg['raw']['turns']}`), with **{rescues}** `>{HARNESS_SPILL_CHARS:,}`-char truncations prevented.",
            f"- **Paired quality (exact sign test vs `raw`):** `{tkr_wins}` better / `{tkr_losses}` worse / `{tkr_ties}` tied (`p={sign_p:.4f}`).",
        ])

        # Two-bucket breakdown (Shell-Heavy vs Mixed Real-World Coding) so selection bias is transparent.
        bucket_map = {t["id"]: t.get("bucket", "shell_heavy") for t in TASKS}
        buckets: dict[str, list[dict]] = {"shell_heavy": [], "mixed": []}
        for t in paired_tasks:
            b = bucket_map.get(t["id"], "shell_heavy")
            buckets.setdefault(b, []).append(t)
        if buckets["shell_heavy"] and buckets["mixed"]:
            lines.extend([
                "",
                "### Workload Bucket Breakdown (Shell-Heavy vs Mixed Coding)",
                "",
                "| Bucket | Tasks | `raw` Tokens | `tkr` Tokens (Saved) | Median USD (`raw` -> `tkr`) | Turns (`raw` -> `tkr`) |",
                "| :--- | ---: | ---: | ---: | :---: | :---: |",
            ])
            for key, label in [("shell_heavy", "Shell-Heavy DevOps / CI / Tests"), ("mixed", "Mixed Real-World Coding")]:
                items = buckets[key]
                r_tok = sum(t["modes"]["raw"]["total_tokens"] for t in items)
                t_tok = sum(t["modes"]["tkr"]["total_tokens"] for t in items)
                cut = (1 - t_tok / r_tok) * 100.0 if r_tok else 0.0
                r_med = stats_math.median([_mode_usd(t["modes"]["raw"]) for t in items])
                t_med = stats_math.median([_mode_usd(t["modes"]["tkr"]) for t in items])
                r_turns = sum(t["modes"]["raw"]["turns"] for t in items)
                t_turns = sum(t["modes"]["tkr"]["turns"] for t in items)
                lines.append(
                    f"| {label} | {len(items)} | {r_tok:,} | {t_tok:,} ({cut:+.1f}%) | "
                    f"${r_med:.5f} -> ${t_med:.5f} | {r_turns} -> {t_turns} |"
                )

    # When multi-run samples exist (RUNS >= 3), include mean ± SD, 95% CI, and paired t-test.
    raw_samples = [float(t["modes"]["raw"]["total_tokens"]) for t in results if "raw" in t.get("modes", {})]
    tkr_samples = [float(t["modes"]["tkr"]["total_tokens"]) for t in results if "tkr" in t.get("modes", {})]
    rtk_samples = [float(t["modes"]["rtk"]["total_tokens"]) for t in results if "rtk" in t.get("modes", {})]
    has_multirun = any(
        t["modes"].get(m, {}).get("run_count", 1) >= 3
        for t in results
        for m in modes
    )
    if has_multirun and len(raw_samples) >= 3 and len(tkr_samples) == len(raw_samples):
        lines.extend(["", "### Statistical Analysis (Mean ± SD, 95% CI, Paired t-test)", ""])
        for m, samples in (("raw", raw_samples), ("rtk", rtk_samples), ("tkr", tkr_samples)):
            if len(samples) != len(raw_samples):
                continue
            sm = stats_math.summarize(samples)
            if m == "raw":
                sig = "baseline"
            else:
                t_val, df, p_val = stats_math.paired_t_stat(raw_samples, samples)
                star = "*" if p_val < 0.05 else ""
                sig = f"t={t_val:.2f}, df={df}, p={p_val:.4f}{star}"
            lines.append(
                f"- **`{m}`:** mean {sm.mean:,.0f} ± {sm.sd:,.0f} tok · "
                f"95% CI [{sm.ci_low:,.0f}, {sm.ci_high:,.0f}] · {sig}"
            )

    lines.extend(["", "---", "", "## 2. What Happened in Each Mode", ""])
    for m in modes:
        a = agg[m]
        notes = []
        if a["failed"] > 0:
            notes.append(f"{a['failed']} commands exited non-zero")
        if a["spills"] > 0:
            notes.append(f"{a['spills']} outputs went over the {HARNESS_SPILL_CHARS:,}-char limit and were cut off")
        if a["redirects"] > 0:
            notes.append(f"{a['redirects']} file redirects (`>`) skipped compaction")
        if a["pipes_jq"] > 0:
            notes.append(f"{a['pipes_jq']} commands used pipes or `--jq` directly")
        if a["greps"] or a["reads"]:
            notes.append(f"the agent ran {a['greps']} `grep_file` and {a['reads']} `read_file` lookups")
        if not notes:
            notes.append("clean run with no errors, cut-off outputs, or extra lookups")
        lines.append(f"- **`{m}`:** " + "; ".join(notes) + ".")

    lines.extend(["", "---", "", "## 3. Task-by-Task Results", ""])

    for t in results:
        lines.extend(
            [
                f"### {t['title']} (`{t['id']}`)",
                "",
                "| Mode | Total API Tokens | Turns | Commands (Repeated / Failed) | Cut-off Outputs | Lookup Calls | Output Cut | Accuracy |",
                "| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
            ]
        )
        base_tok = t["modes"]["raw"]["total_tokens"]
        for m in modes:
            r = t["modes"][m]
            cut_lbl = "baseline" if m == "raw" else pct_saved(r["total_tokens"], base_tok)
            acc = f"{r.get('facts_passed', 0)}/{r.get('facts_total', 0)}"
            lines.append(
                f"| `{m}` | {r['total_tokens']:,} ({cut_lbl}) | {r['turns']} | "
                f"{r['shell_call_count']} ({r['repeated_shell_calls']} / {r['failed_shell_calls']}) | "
                f"{r.get('harness_spills', 0)} | "
                f"{r['grep_calls']} / {r['read_calls']} / {r['recall_calls']} | "
                f"{r['iso_out_bytes']:,} B / {r['iso_raw_bytes']:,} B (**{r['iso_cut_pct']}%**) | {acc} |"
            )

        lines.extend(["", "<details><summary>Command-by-command trace</summary>", ""])
        for m in modes:
            r = t["modes"][m]
            lines.append(f"**`{m}` shell calls:**")
            for c in r["shell_calls"]:
                flags = []
                if c["exit_code"] != 0:
                    flags.append(f"exit {c['exit_code']}")
                if c["repeated"]:
                    flags.append("REPEATED")
                if c["is_recall"]:
                    flags.append("RECALL")
                flag_str = f" _({', '.join(flags)})_" if flags else ""
                lines.append(
                    f"- `{c['command']}`: {c['raw_bytes']:,} B -> {c['out_bytes']:,} B{flag_str}"
                )
            if r["grep_trace"] or r["read_trace"]:
                lines.append(
                    f"- Recovery calls: {len(r['grep_trace'])} `grep_file`, {len(r['read_trace'])} `read_file`"
                )
            if r.get("missing_facts"):
                lines.append(f"- Missing expected facts: {', '.join(r['missing_facts'])}")
            lines.append("")
        lines.extend(["</details>", ""])

    if skipped:
        lines.extend(["---", "", "## 4. Skipped Tasks", ""])
        for s in skipped:
            lines.append(f"- `{s['id']}` ({s['title']}): {s['reason']}")

    lines.extend(
        [
            "",
            "---",
            "",
            "## 5. Reproduce This Evaluation",
            "",
            "Anyone can run this exact 25-command benchmark using their own API key (Gemini, OpenAI / OpenRouter / Ollama, or Anthropic):",
            "",
            "```bash",
            "cargo build --release --locked",
            "",
            "# Google AI Studio (Gemini)",
            "export GEMINI_API_KEY=\"...\"",
            "python3 scripts/bench/agent_eval.py --provider gemini --model gemini-3.1-flash-lite-preview",
            "",
            "# OpenAI / OpenRouter / Local Ollama (OpenAI-compatible)",
            "export OPENAI_API_KEY=\"...\"",
            "python3 scripts/bench/agent_eval.py --provider openai --model gpt-4o-mini",
            "",
            "# Anthropic (Claude)",
            "export ANTHROPIC_API_KEY=\"...\"",
            "python3 scripts/bench/agent_eval.py --provider anthropic --model claude-sonnet-5-6",
            "```",
            "",
            "Optional flags: `--base-url <url>`, `--tool <gh|glab|kubectl|docker|curl_wget>`, `--only <task_id,...>`, `--resume`, `--tkr-bin <path>`, `--rtk-bin <path>`, `--report <path>`.",
        ]
    )

    return "\n".join(lines) + "\n"


def load_dotenv(path: Path) -> None:
    if not path.is_file():
        return
    for raw_line in path.read_text(encoding="utf-8").splitlines():
        line = raw_line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        k, v = line.split("=", 1)
        key = k.strip()
        val = v.strip().strip('"').strip("'")
        if key and key not in os.environ:
            os.environ[key] = val


def main() -> int:
    global _ACTIVE_KEY_POOL
    key_pool.load_dotenv(ROOT / ".env")
    parser = argparse.ArgumentParser(
        description="Reproducible paired agent evaluation for raw vs rtk vs tkr"
    )
    parser.add_argument("--provider", choices=tuple(DEFAULT_ENDPOINTS), default="gemini")
    parser.add_argument("--base-url", default="", help="Override API base URL (e.g. OpenRouter/Ollama)")
    parser.add_argument("--model", default="", help="Model ID (defaults to provider standard)")
    parser.add_argument("--tkr-bin", type=Path, default=DEFAULT_TKR_BIN)
    parser.add_argument("--rtk-bin", default="rtk")
    parser.add_argument("--report", type=Path, default=DEFAULT_REPORT)
    parser.add_argument("--json-out", type=Path, default=DEFAULT_JSON_OUT)
    parser.add_argument("--results-dir", type=Path, default=PER_TOOL_RESULTS_DIR)
    parser.add_argument("--tool", default="", help="Comma-separated tool groups (gh,glab,kubectl,docker,git,pytest,curl_wget,recall)")
    parser.add_argument("--only", default="", help="Comma-separated task IDs to run")
    parser.add_argument("--runs", type=int, default=1, help="Number of runs per task/mode for variance reporting (default: 1)")
    parser.add_argument(
        "--parallel-modes",
        action="store_true",
        help="Run raw, rtk, and tkr concurrently per task (best with 3+ API keys)",
    )
    parser.add_argument(
        "--resume",
        action="store_true",
        help="Reuse completed tasks/modes from --results-dir or --json-out if present",
    )
    args = parser.parse_args()
    args.tkr_bin = args.tkr_bin.resolve()
    if args.runs < 1:
        print("error: --runs must be >= 1", file=sys.stderr)
        return 2
    ensure_recall_fixture()

    default_url, default_model, env_var = DEFAULT_ENDPOINTS[args.provider]
    base_url = args.base_url or default_url
    model = args.model or default_model
    discovered_keys = key_pool.discover_keys(env_var, f"{env_var}S")
    if discovered_keys:
        api_key = discovered_keys[0]
        if args.provider == "gemini":
            _ACTIVE_KEY_POOL = key_pool.KeyPool(discovered_keys)
            print(f"[keys] loaded {len(discovered_keys)} key(s) for provider={args.provider}")
    else:
        api_key = os.environ.get(env_var, "").strip()
    if not api_key and not (args.provider == "openai" and args.base_url):
        print(f"error: {env_var} environment variable is required for provider={args.provider}", file=sys.stderr)
        return 2
    if not args.tkr_bin.is_file():
        print(f"error: tkr binary not found at {args.tkr_bin}", file=sys.stderr)
        return 2
    tkr_dir = str(args.tkr_bin.parent)
    os.environ["PATH"] = tkr_dir + os.pathsep + os.environ.get("PATH", "")
    if shutil.which(args.rtk_bin) is None:
        print(f"error: rtk binary '{args.rtk_bin}' not found in PATH", file=sys.stderr)
        return 2

    tkr_ver = subprocess.check_output([str(args.tkr_bin), "--version"], text=True).strip()
    rtk_ver = subprocess.check_output([args.rtk_bin, "--version"], text=True).strip()

    only_ids = {x.strip() for x in args.only.split(",") if x.strip()}
    only_tools = {x.strip() for x in args.tool.split(",") if x.strip()}
    existing_by_id: dict[str, dict[str, Any]] = {}
    if args.resume:
        if args.results_dir.is_dir():
            for tool_file in sorted(args.results_dir.glob("*.json")):
                try:
                    prev = json.loads(tool_file.read_text(encoding="utf-8"))
                    for item in prev.get("results", []):
                        existing_by_id[item["id"]] = item
                except Exception:
                    continue
        if args.json_out.is_file():
            prev = json.loads(args.json_out.read_text(encoding="utf-8"))
            for item in prev.get("results", []):
                existing_by_id.setdefault(item["id"], item)

    results: list[dict[str, Any]] = []
    skipped: list[dict[str, str]] = []

    def save_progress() -> None:
        args.json_out.parent.mkdir(parents=True, exist_ok=True)
        args.json_out.write_text(
            json.dumps({"results": results, "skipped": skipped}, indent=2),
            encoding="utf-8",
        )
        # Also persist per-tool JSON outside target/ so `cargo clean` never wipes eval runs.
        args.results_dir.mkdir(parents=True, exist_ok=True)
        by_group: dict[str, list[dict[str, Any]]] = {}
        for item in results:
            by_group.setdefault(item.get("tool_group", "misc"), []).append(item)
        for group, items in by_group.items():
            out_path = args.results_dir / f"{group}.json"
            out_path.write_text(
                json.dumps(
                    {
                        "tool_group": group,
                        "provider": args.provider,
                        "model": model,
                        "tkr_version": tkr_ver,
                        "rtk_version": rtk_ver,
                        "results": items,
                    },
                    indent=2,
                ),
                encoding="utf-8",
            )

    for task in TASKS:
        if (only_ids and task["id"] not in only_ids) or (
            only_tools and task["tool_group"] not in only_tools
        ):
            if args.resume and task["id"] in existing_by_id:
                results.append(existing_by_id[task["id"]])
            continue
        ok, reason = check_task_available(task)
        if not ok:
            print(f"[skip] {task['id']}: {reason}")
            skipped.append({"id": task["id"], "title": task["title"], "reason": reason})
            continue

        print(f"[task] {task['id']} ({task['title']})")
        mode_results: dict[str, Any] = dict(
            existing_by_id.get(task["id"], {}).get("modes", {})
        )
        entry = {
            "id": task["id"],
            "title": task["title"],
            "tool_group": task["tool_group"],
            "modes": mode_results,
        }
        results.append(entry)
        pending_modes = [m for m in ("raw", "rtk", "tkr") if m not in mode_results]
        for mode in ("raw", "rtk", "tkr"):
            if mode in mode_results:
                print(f"  -> mode={mode} (resumed from cache)")

        def _exec_mode(m: str) -> tuple[str, dict[str, Any]]:
            samples = [
                run_task_in_mode(
                    task, m, args.provider, api_key, base_url, model, args.tkr_bin, args.rtk_bin
                )
                for _ in range(args.runs)
            ]
            samples_sorted = sorted(samples, key=lambda s: s["total_tokens"])
            chosen = dict(samples_sorted[len(samples_sorted) // 2])
            if args.runs > 1:
                chosen["run_count"] = args.runs
                chosen["min_tokens"] = samples_sorted[0]["total_tokens"]
                chosen["max_tokens"] = samples_sorted[-1]["total_tokens"]
                chosen["token_samples"] = [s["total_tokens"] for s in samples]
            return m, chosen

        def _log_mode(m: str, mr: dict[str, Any]) -> None:
            spread = (
                f" spread=[{mr['min_tokens']:,}..{mr['max_tokens']:,}]"
                if args.runs > 1
                else ""
            )
            print(
                f"     [{m}] turns={mr['turns']} tokens={mr['total_tokens']:,}{spread} "
                f"shell={mr['shell_call_count']} rep={mr['repeated_shell_calls']} "
                f"grep={mr['grep_calls']} fail={mr['failed_shell_calls']} "
                f"iso_cut={mr['iso_cut_pct']}%"
            )

        if args.parallel_modes and len(pending_modes) > 1:
            print(
                f"  -> running modes={','.join(pending_modes)} in parallel (runs={args.runs}) ...",
                flush=True,
            )
            with ThreadPoolExecutor(max_workers=len(pending_modes)) as ex:
                futs = {ex.submit(_exec_mode, m): m for m in pending_modes}
                for fut in as_completed(futs):
                    m, chosen = fut.result()
                    mode_results[m] = chosen
                    save_progress()
                    _log_mode(m, chosen)
        else:
            for mode in pending_modes:
                print(f"  -> running mode={mode} (runs={args.runs}) ...", flush=True)
                m, chosen = _exec_mode(mode)
                mode_results[m] = chosen
                save_progress()
                _log_mode(m, chosen)

    save_progress()
    report_results = results
    report_skipped = skipped
    if only_ids or only_tools:
        # Preserve untouched per-tool chunks when re-running a subset with --tool / --only.
        saved_by_id = load_saved_results(args.results_dir)
        report_results, report_skipped = merge_results_for_report(results, saved_by_id, TASKS)
    report_md = render_report(
        report_results, report_skipped, f"{args.provider}:{model}", tkr_ver, rtk_ver
    )
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(report_md, encoding="utf-8")
    if _ACTIVE_KEY_POOL is not None:
        print(f"[keys] {_ACTIVE_KEY_POOL.summary()}")
    print(f"\nReport written to {args.report}")
    import sync_reports  # noqa: PLC0415

    sync_reports.sync_all(check_only=False)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
