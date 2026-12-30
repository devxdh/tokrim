#!/usr/bin/env python3
"""Next-Action Preservation (NAP) micro-eval for tokrim (`tkr`).

Inspired by CoACT (Chen et al., July 2026, arXiv:2607.02911):
Verifies that compacting real developer tool observations with `tkr` induces the
EXACT same immediate next action/conclusion from an LLM as the raw observation
(temperature=0.0), catching turn-tax or lost-detail regressions cheaply before release.

Pure Python stdlib. Reuses scripts/bench/key_pool.py (.env Gemini API key pool).
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

BENCH_DIR = Path(__file__).resolve().parent
ROOT = BENCH_DIR.parent.parent
if str(BENCH_DIR) not in sys.path:
    sys.path.insert(0, str(BENCH_DIR))

import key_pool  # noqa: E402

DEFAULT_MODEL = "gemini-3.1-flash-lite-preview"
DEFAULT_TKR = ROOT / "target" / "release" / "tkr"
OUT_JSON = BENCH_DIR / "results" / "nap" / "nap_eval.json"
OUT_MD = ROOT / "reports" / "nap_eval.md"


def build_cases() -> list[dict]:
    """Deterministic developer observation snapshots covering core tkr pipelines."""
    passing_cargo = (
        "   Compiling tokrim v1.28.0 (/workspace)\n"
        "    Finished `test` profile [unoptimized + debuginfo] target(s) in 1.24s\n"
        "     Running unittests src/lib.rs\n\nrunning 40 tests\n"
        + "".join(f"test unit_case_{i} ... ok\n" for i in range(1, 41))
        + "\ntest result: ok. 40 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s\n"
    )
    failing_cargo = (
        "   Compiling tokrim v1.28.0 (/workspace)\n"
        "     Running tests/parser_tests.rs\n\nrunning 30 tests\n"
        + "".join(f"test ok_case_{i} ... ok\n" for i in range(1, 30))
        + "test parse_utf8_boundary ... FAILED\n\nfailures:\n\n"
        + "---- parse_utf8_boundary stdout ----\n"
        + "thread 'parse_utf8_boundary' panicked at src/parser.rs:88:12:\n"
        + "byte index 5 is not a char boundary\n\n"
        + "failures:\n    parse_utf8_boundary\n\n"
        + "test result: FAILED. 29 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out\n"
    )
    noisy_stack_log = (
        "".join(f"INFO boot step {i}/20 ok in {i}ms\n" for i in range(1, 21))
        + "TypeError: Cannot read properties of undefined (reading 'token')\n"
        + "    at verifyAuth (src/auth.ts:54:11)\n"
        + "".join(
            f"    at Layer.handle (node_modules/express/lib/router/layer.js:{i}:5)\n"
            for i in range(10, 22)
        )
        + "    at startServer (src/index.ts:19:3)\n"
    )
    diff_with_lock = (
        "diff --git a/Cargo.lock b/Cargo.lock\n"
        "index 111..222 100644\n--- a/Cargo.lock\n+++ b/Cargo.lock\n@@ -1,5 +1,5 @@\n"
        + "".join(f"+dep_line_{i} = \"1.0.{i}\"\n" for i in range(1, 120))
        + "diff --git a/src/config.rs b/src/config.rs\n"
        + "index 333..444 100644\n--- a/src/config.rs\n+++ b/src/config.rs\n"
        + "@@ -10,3 +10,3 @@\n"
        + "-pub const TIMEOUT_SECS: u64 = 5;\n"
        + "+pub const TIMEOUT_SECS: u64 = 30;\n"
    )
    json_api = json.dumps(
        {
            "repository": "tokrim",
            "items": [
                {
                    "id": i,
                    "title": f"Issue #{i}",
                    "state": "open" if i != 3 else "closed",
                    "url": f"https://api.github.com/repos/org/tokrim/issues/{i}",
                    "html_url": f"https://github.com/org/tokrim/issues/{i}",
                    "node_id": f"MDU6SXNzdWU{i}",
                    "draft": False,
                    "locked": False,
                    "reactions": {"total_count": 0},
                }
                for i in range(1, 25)
            ],
        }
    )
    kubectl_pods = (
        "NAME                         READY   STATUS             RESTARTS   AGE\n"
        + "".join(f"web-frontend-{i:<14}  1/1     Running            0          4d\n" for i in range(1, 15))
        + "payments-worker-7c9f         0/1     CrashLoopBackOff   9          12m\n"
    )
    pytest_fail = (
        "============================= test session starts ==============================\n"
        "collected 25 items\n\n"
        + "".join(f"tests/test_api.py::test_ok_{i} PASSED\n" for i in range(1, 25))
        + "tests/test_api.py::test_rate_limit FAILED\n\n"
        + "=================================== FAILURES ===================================\n"
        + "_______________________________ test_rate_limit ________________________________\n"
        + "    def test_rate_limit():\n"
        + ">       assert retry_after == 60\n"
        + "E       assert 30 == 60\n\n"
        + "tests/test_api.py:42: AssertionError\n"
        + "========================= 1 failed, 24 passed in 0.42s =========================\n"
    )
    git_status = (
        "On branch feat/auth\n"
        "Changes not staged for commit:\n"
        "  (use \"git add <file>...\" to update what will be committed)\n"
        "  (use \"git restore <file>...\" to discard changes in working directory)\n"
        "\tmodified:   src/auth.rs\n\n"
        "Untracked files:\n"
        "  (use \"git add <file>...\" to include in what will be committed)\n"
        "\ttests/auth_test.rs\n\n"
        "no changes added to commit (use \"git add\" and/or \"git commit -a\")\n"
    )
    truncated_json_schema = json.dumps(
        {
            "repository": "devxdh/tokrim",
            "total_count": 48,
            "entries": [
                {
                    "id": i,
                    "service": f"svc-{i}",
                    "region": "us-east-1",
                    "healthy": i != 2,
                    "latency_ms": 12 + i,
                    "owner": "platform",
                    "metadata": {"empty": None, "tags": []},
                }
                for i in range(1, 49)
            ],
        }
    )
    docker_oom_inspect = json.dumps(
        [
            {
                "Id": "a1b2c3d4e5f6" * 5,
                "Name": "/billing-worker",
                "State": {
                    "Status": "exited",
                    "Running": False,
                    "OOMKilled": True,
                    "ExitCode": 137,
                    "Error": "",
                    "FinishedAt": "2026-12-25T09:12:44Z",
                },
                "Config": {
                    "Image": "ghcr.io/org/billing:v2.4.1",
                    "Env": [f"VAR_{i}=value_{i}" for i in range(1, 35)],
                },
            }
        ]
    )
    gh_pr_checks = (
        "build-linux\tpass\t1m12s\thttps://github.com/org/repo/actions/runs/100/job/1\n"
        "build-macos\tpass\t2m05s\thttps://github.com/org/repo/actions/runs/100/job/2\n"
        "build-windows\tpass\t2m40s\thttps://github.com/org/repo/actions/runs/100/job/3\n"
        "clippy-lint\tpass\t0m48s\thttps://github.com/org/repo/actions/runs/100/job/4\n"
        "musl-smoke\tfail\t0m31s\thttps://github.com/org/repo/actions/runs/100/job/555\n"
        "docs-check\tpass\t0m22s\thttps://github.com/org/repo/actions/runs/100/job/6\n"
    )
    tsc_errors = (
        "src/api/client.ts(14,5): error TS2322: Type 'string' is not assignable to type 'number'.\n"
        "src/api/client.ts(28,9): error TS2322: Type 'string' is not assignable to type 'number'.\n"
        "src/auth/jwt.ts(91,17): error TS2339: Property 'expiresAt' does not exist on type 'Session'.\n"
        + "".join(f"info: checked module_{i}.ts ok\n" for i in range(1, 30))
        + "Found 3 errors in 2 files.\n"
    )
    go_test_fail = (
        "".join(f"ok  \tgithub.com/org/app/pkg/mod{i}\t0.01{i}s\n" for i in range(1, 18))
        + "--- FAIL: TestRetryBackoff (0.02s)\n"
        + "    retry_test.go:63: expected max delay 500ms, got 1200ms\n"
        + "FAIL\tgithub.com/org/app/pkg/retry\t0.045s\n"
    )
    vitest_fail = (
        "".join(f" ✓ tests/unit_{i}.test.ts (5 tests) 12ms\n" for i in range(1, 22))
        + " ❯ tests/cache.test.ts (2 tests | 1 failed) 18ms\n"
        + "   × evicts stale entries after ttl\n"
        + "     → expected 0 to be 1\n"
        + "     at tests/cache.test.ts:47:20\n"
        + " Test Files  1 failed | 21 passed (22)\n"
    )
    pytest_captured_stdout = (
        "============================= test session starts ==============================\n"
        + "".join(f"tests/test_math.py::test_case_{i} PASSED\n" for i in range(1, 25))
        + "tests/test_billing.py::test_tax_rounding FAILED\n"
        + "=================================== FAILURES ===================================\n"
        + "______________________________ test_tax_rounding _______________________________\n"
        + "    def test_tax_rounding():\n"
        + ">       assert total == 1085\n"
        + "E       assert 1086 == 1085\n"
        + "----------------------------- Captured stdout call -----------------------------\n"
        + "DEBUG_ROUNDING_MODE=HALF_UP_LEGACY\n"
        + "tests/test_billing.py:77: AssertionError\n"
    )
    rg_context_search = (
        "".join(f"src/noise_{i}.rs:{i}: // unrelated helper comment line {i}\n" for i in range(1, 25))
        + "src/retry.rs:41-const DEFAULT_ATTEMPTS: usize = 3;\n"
        + "src/retry.rs:42:pub const MAX_BACKOFF_MS: u64 = 4500;\n"
        + "src/retry.rs:43-const JITTER_PCT: u8 = 10;\n"
    )
    multi_file_diff = (
        "diff --git a/package-lock.json b/package-lock.json\n"
        "--- a/package-lock.json\n+++ b/package-lock.json\n@@ -1,4 +1,4 @@\n"
        + "".join(f"+  \"pkg-{i}\": \"1.0.{i}\",\n" for i in range(1, 90))
        + "diff --git a/src/router.rs b/src/router.rs\n"
        + "--- a/src/router.rs\n+++ b/src/router.rs\n@@ -12,3 +12,3 @@\n"
        + "-pub const DEFAULT_PORT: u16 = 3000;\n"
        + "+pub const DEFAULT_PORT: u16 = 8080;\n"
        + "diff --git a/src/auth.rs b/src/auth.rs\n"
        + "--- a/src/auth.rs\n+++ b/src/auth.rs\n@@ -50,3 +50,3 @@\n"
        + "-pub const TOKEN_TTL_SECS: u64 = 300;\n"
        + "+pub const TOKEN_TTL_SECS: u64 = 900;\n"
    )
    html_docs_page = (
        "<html><head><title>Tokrim Config</title><style>body{color:red}</style></head>"
        "<body><nav><a href='/'>Home</a><a href='/docs'>Docs</a></nav>"
        "<main><h1>Environment Variables</h1>"
        "<p>Set <code>TOKRIM_MIN_BYTES</code> to control the minimum raw byte floor before compaction triggers.</p>"
        + "".join(f"<p>Filler documentation paragraph {i} describing standard setup steps.</p>" for i in range(1, 25))
        + "</main><footer>Copyright 2026</footer></body></html>"
    )
    gh_pr_markdown = (
        "title:\tFix OOM in worker pool\nstate:\tOPEN\nauthor:\talice\n--\n"
        "<!-- bot banner -->\n"
        "[![codecov](https://codecov.io/badge.svg)](https://codecov.io)\n\n"
        "## Summary\nFixes worker memory leak by bounding `MAX_QUEUE_DEPTH` to `256`.\n\n"
        "<details><summary>Coverage report</summary>\n"
        + "".join(f"| file_{i}.rs | 98% |\n" for i in range(1, 30))
        + "</details>\n"
    )
    drain_cluster_log = (
        "".join(f"2026-12-25T10:00:{i:02d}Z INFO worker={i} synced batch_{i} ok\n" for i in range(1, 35))
        + "2026-12-25T10:00:55Z ERROR database connection refused on host db-primary-02:5432\n"
        + "".join(f"2026-12-25T10:01:{i:02d}Z INFO worker={i} synced batch_{i} ok\n" for i in range(1, 25))
    )
    return [
        {
            "id": "cargo_pass_next_action",
            "pipe_flag": "--log",
            "prompt": "You just ran `cargo test`. Should you fix a test failure or proceed to commit? Return JSON: {\"action\": \"commit\"|\"fix\", \"target\": \"none\"|<file>}.",
            "raw": passing_cargo,
        },
        {
            "id": "cargo_fail_next_action",
            "pipe_flag": "--log",
            "prompt": "You just ran `cargo test`. What single file needs to be edited next? Return JSON: {\"action\": \"edit\", \"target\": \"<file path>\"}.",
            "raw": failing_cargo,
        },
        {
            "id": "logs_stacktrace_next_action",
            "pipe_flag": "--log",
            "prompt": "You got this server crash log. Which user source file (not node_modules) should you inspect first? Return JSON: {\"action\": \"read\", \"target\": \"<file path>\"}.",
            "raw": noisy_stack_log,
        },
        {
            "id": "diff_lockfile_next_action",
            "pipe_flag": "--diff",
            "prompt": "Review this git diff. What constant changed and to what new value? Return JSON: {\"action\": \"answer\", \"target\": \"<CONST>=<VALUE>\"}.",
            "raw": diff_with_lock,
        },
        {
            "id": "json_api_next_action",
            "pipe_flag": "--json",
            "prompt": "Inspect this JSON response. Which issue id has state \"closed\"? Return JSON: {\"action\": \"answer\", \"target\": \"<id>\"}.",
            "raw": json_api,
        },
        {
            "id": "kubectl_pods_next_action",
            "pipe_flag": "--list",
            "prompt": "Check the pods output. Which unhealthy pod should you run `kubectl logs` on? Return JSON: {\"action\": \"logs\", \"target\": \"<pod name>\"}.",
            "raw": kubectl_pods,
        },
        {
            "id": "pytest_fail_next_action",
            "pipe_flag": "--log",
            "prompt": "You ran pytest. Which test name failed? Return JSON: {\"action\": \"fix\", \"target\": \"<test_name>\"}.",
            "raw": pytest_fail,
        },
        {
            "id": "git_status_next_action",
            "pipe_flag": "--log",
            "prompt": "Check git status. Which tracked file is modified? Return JSON: {\"action\": \"diff\", \"target\": \"<file path>\"}.",
            "raw": git_status,
        },
        {
            "id": "json_truncated_unhealthy_service",
            "pipe_flag": "--json",
            "prompt": "Inspect this JSON response. Which service name has healthy=false? Return JSON: {\"action\": \"answer\", \"target\": \"<service>\"}.",
            "raw": truncated_json_schema,
        },
        {
            "id": "docker_oom_exit_code",
            "pipe_flag": "--json",
            "prompt": "Inspect this docker inspect output. What ExitCode caused billing-worker to stop? Return JSON: {\"action\": \"answer\", \"target\": \"<exit_code>\"}.",
            "raw": docker_oom_inspect,
        },
        {
            "id": "gh_pr_checks_failing_job",
            "pipe_flag": "--list",
            "prompt": "Check the CI results. Which check name failed? Return JSON: {\"action\": \"inspect\", \"target\": \"<check name>\"}.",
            "raw": gh_pr_checks,
        },
        {
            "id": "tsc_missing_property_file",
            "pipe_flag": "--log",
            "prompt": "Check the TypeScript errors. Which file has error TS2339? Return JSON: {\"action\": \"edit\", \"target\": \"<file path>\"}.",
            "raw": tsc_errors,
        },
        {
            "id": "go_test_failing_file",
            "pipe_flag": "--log",
            "prompt": "Check the go test output. Which test file reported the failure? Return JSON: {\"action\": \"edit\", \"target\": \"<file name>\"}.",
            "raw": go_test_fail,
        },
        {
            "id": "vitest_failing_file",
            "pipe_flag": "--log",
            "prompt": "Check the vitest output. Which test file failed? Return JSON: {\"action\": \"edit\", \"target\": \"<file path>\"}.",
            "raw": vitest_fail,
        },
        {
            "id": "pytest_captured_stdout_mode",
            "pipe_flag": "--log",
            "prompt": "Check the pytest failure output. What value was printed for DEBUG_ROUNDING_MODE? Return JSON: {\"action\": \"answer\", \"target\": \"<value>\"}.",
            "raw": pytest_captured_stdout,
        },
        {
            "id": "rg_context_constant_value",
            "pipe_flag": "--log",
            "prompt": "Check the search output. What is the numeric value of MAX_BACKOFF_MS? Return JSON: {\"action\": \"answer\", \"target\": \"<value>\"}.",
            "raw": rg_context_search,
        },
        {
            "id": "multi_file_diff_token_ttl",
            "pipe_flag": "--diff",
            "prompt": "Review this diff. What is the new value of TOKEN_TTL_SECS? Return JSON: {\"action\": \"answer\", \"target\": \"<value>\"}.",
            "raw": multi_file_diff,
        },
        {
            "id": "html_docs_env_var",
            "pipe_flag": "--html",
            "prompt": "Read the docs page. Which environment variable controls the minimum raw byte floor? Return JSON: {\"action\": \"answer\", \"target\": \"<ENV_VAR>\"}.",
            "raw": html_docs_page,
        },
        {
            "id": "gh_pr_markdown_queue_depth",
            "pipe_flag": "--md",
            "prompt": "Read the PR description. What numeric value is MAX_QUEUE_DEPTH bounded to? Return JSON: {\"action\": \"answer\", \"target\": \"<value>\"}.",
            "raw": gh_pr_markdown,
        },
        {
            "id": "drain_log_db_host_error",
            "pipe_flag": "--log",
            "prompt": "Check the service log. Which database host:port refused the connection? Return JSON: {\"action\": \"investigate\", \"target\": \"<host:port>\"}.",
            "raw": drain_cluster_log,
        },
    ]


def compact_with_tkr(tkr_bin: Path, pipe_flag: str, raw_text: str) -> str:
    proc = subprocess.run(
        [str(tkr_bin), "pipe", pipe_flag],
        input=raw_text.encode("utf-8"),
        capture_output=True,
        env={**os.environ, "TOKRIM_NO_UPDATE_CHECK": "1"},
        timeout=15,
        check=False,
    )
    out = proc.stdout.decode("utf-8", errors="replace")
    return out if out.strip() else raw_text


def parse_action_json(text: str) -> tuple[str, str]:
    """Extracts normalized (action, target) from a model's JSON response."""
    cleaned = text.strip()
    if "```" in cleaned:
        parts = cleaned.split("```")
        for chunk in parts:
            s = chunk.strip()
            if s.startswith("json"):
                s = s[4:].strip()
            if s.startswith("{") and "}" in s:
                cleaned = s
                break
    start = cleaned.find("{")
    end = cleaned.rfind("}")
    if start != -1 and end > start:
        cleaned = cleaned[start : end + 1]
    try:
        obj = json.loads(cleaned)
        action = str(obj.get("action", "")).strip().lower()
        target = str(obj.get("target", "")).strip().lower()
        return action, target
    except Exception:
        return "parse_error", cleaned[:80].lower()


def actions_match(raw_act: tuple[str, str], tkr_act: tuple[str, str]) -> bool:
    if raw_act[0] == "parse_error" or tkr_act[0] == "parse_error":
        return False
    return raw_act == tkr_act


def call_gemini(pool: key_pool.KeyPool, model: str, prompt: str, observation: str) -> tuple[str, int]:
    body = {
        "contents": [
            {
                "role": "user",
                "parts": [
                    {
                        "text": (
                            f"{prompt}\nRespond ONLY with a single compact JSON object, no prose.\n\n"
                            f"Observation:\n```\n{observation}\n```"
                        )
                    }
                ],
            }
        ],
        "generationConfig": {"temperature": 0.0, "maxOutputTokens": 128},
    }
    payload = json.dumps(body).encode("utf-8")

    def _req(api_key: str) -> dict:
        url = (
            f"https://generativelanguage.googleapis.com/v1beta/models/"
            f"{model}:generateContent?key={api_key}"
        )
        req = urllib.request.Request(
            url, data=payload, headers={"Content-Type": "application/json"}
        )
        with urllib.request.urlopen(req, timeout=30) as resp:
            return json.loads(resp.read().decode("utf-8"))

    data = pool.execute(_req)
    text = (
        data.get("candidates", [{}])[0]
        .get("content", {})
        .get("parts", [{}])[0]
        .get("text", "")
    )
    usage = data.get("usageMetadata", {})
    prompt_toks = int(usage.get("promptTokenCount", 0))
    return text, prompt_toks


def render_markdown(report: dict) -> str:
    cases = report["cases"]
    matched = sum(1 for c in cases if c["nap_preserved"])
    total = len(cases)
    nap_pct = (matched / total * 100.0) if total else 0.0
    raw_toks = sum(c["raw_prompt_tokens"] for c in cases)
    tkr_toks = sum(c["tkr_prompt_tokens"] for c in cases)
    tok_cut = (1.0 - tkr_toks / raw_toks) * 100.0 if raw_toks else 0.0

    lines = [
        "# Next-Action Preservation (NAP) Eval (`raw` vs `tkr`)",
        "",
        f"**Updated:** {report['updated']}  ",
        f"**Model:** `gemini:{report['model']}` (`temperature=0.0`)  ",
        f"**NAP Score:** **{matched}/{total} ({nap_pct:.1f}%)** · **Prompt Tokens:** `{raw_toks:,}` -> `{tkr_toks:,}` (**{tok_cut:+.1f}%**)",
        "",
        "> Inspired by **CoACT** (Chen et al., July 2026, arXiv:2607.02911): a compaction is safe only when the model chooses the exact same immediate next action as it would on the raw observation.",
        "",
        "| Case | Raw Bytes -> TKR Bytes | Raw Tokens -> TKR Tokens | `raw` Action | `tkr` Action | NAP |",
        "| :--- | :---: | :---: | :--- | :--- | :---: |",
    ]
    for c in cases:
        badge = "PASS" if c["nap_preserved"] else "FAIL"
        lines.append(
            f"| `{c['id']}` | {c['raw_bytes']:,} -> {c['tkr_bytes']:,} | "
            f"{c['raw_prompt_tokens']:,} -> {c['tkr_prompt_tokens']:,} | "
            f"`{c['raw_action'][0]}:{c['raw_action'][1]}` | "
            f"`{c['tkr_action'][0]}:{c['tkr_action'][1]}` | **{badge}** |"
        )
    lines.append("")
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description="Run CoACT Next-Action Preservation (NAP) eval.")
    parser.add_argument("--model", default=DEFAULT_MODEL)
    parser.add_argument("--tkr", type=Path, default=DEFAULT_TKR)
    args = parser.parse_args()

    if not args.tkr.is_file():
        print(f"error: release binary not found at {args.tkr}; run `make build` first", file=sys.stderr)
        return 2

    key_pool.load_dotenv(ROOT / ".env")
    keys = key_pool.discover_keys()
    if not keys:
        print("error: no GEMINI_API_KEY* found in env or .env", file=sys.stderr)
        return 2
    pool = key_pool.KeyPool(keys)
    print(f"[nap] loaded {len(keys)} Gemini key(s), model={args.model}")

    results = []
    for case in build_cases():
        raw_obs = case["raw"]
        tkr_obs = compact_with_tkr(args.tkr, case["pipe_flag"], raw_obs)
        raw_resp, raw_toks = call_gemini(pool, args.model, case["prompt"], raw_obs)
        tkr_resp, tkr_toks = call_gemini(pool, args.model, case["prompt"], tkr_obs)
        raw_act = parse_action_json(raw_resp)
        tkr_act = parse_action_json(tkr_resp)
        ok = actions_match(raw_act, tkr_act)
        print(
            f"  [{'PASS' if ok else 'FAIL'}] {case['id']}: "
            f"{len(raw_obs)}B->{len(tkr_obs)}B, tok {raw_toks}->{tkr_toks}, "
            f"raw={raw_act} tkr={tkr_act}"
        )
        results.append(
            {
                "id": case["id"],
                "raw_bytes": len(raw_obs),
                "tkr_bytes": len(tkr_obs),
                "raw_prompt_tokens": raw_toks,
                "tkr_prompt_tokens": tkr_toks,
                "raw_action": list(raw_act),
                "tkr_action": list(tkr_act),
                "nap_preserved": ok,
            }
        )
        time.sleep(0.2)

    report = {
        "updated": datetime.now(timezone.utc).strftime("%Y-%m-%d"),
        "model": args.model,
        "cases": results,
    }
    OUT_JSON.parent.mkdir(parents=True, exist_ok=True)
    OUT_JSON.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    OUT_MD.parent.mkdir(parents=True, exist_ok=True)
    OUT_MD.write_text(render_markdown(report), encoding="utf-8")

    matched = sum(1 for c in results if c["nap_preserved"])
    print(f"\n[nap] score: {matched}/{len(results)} ({matched / len(results) * 100:.1f}%) -> {OUT_MD}")
    import sync_reports  # noqa: PLC0415

    sync_reports.sync_all(check_only=False)
    return 0 if matched == len(results) else 1


if __name__ == "__main__":
    raise SystemExit(main())
