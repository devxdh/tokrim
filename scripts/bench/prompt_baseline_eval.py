#!/usr/bin/env python3
"""
Unconstrained Goal-Oriented Eval: `raw` vs `prompt_only` vs `tkr`.

Unlike `agent_eval.py` (which mandates identical bare commands to isolate filter
quality), this harness imposes ZERO pipe, redirect, or flag bans. Every mode
gets the same goal-oriented engineering tasks and full shell freedom:

- `raw`:         Neutral system prompt; bare unconstrained shell.
- `prompt_only`: Strong steelman prompt instructing the model to filter noisy
                 output itself (`--jq`, `--json`, `--stat`, `| grep`, `| head`,
                 `| tail`, `python3 -c`, or `/tmp` redirects).
- `tkr`:         Real `tkr hook claude` (`PreToolUse`, `TOKRIM_HOOK=1`) +
                 `tkr hook post` (`PostToolUse`) + 1-line slim rule; still
                 completely unconstrained (if the model uses pipes/`--jq`, the
                 hook passes them through untouched).

Supports `--provider gemini|openai|anthropic`, `--runs K`, `--parallel-modes`,
and `--resume`. Pure Python stdlib; reuses `agent_eval.py`, `key_pool.py`, and
`stats_math.py`.
"""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
import datetime as dt
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

BENCH_DIR = Path(__file__).resolve().parent
ROOT = BENCH_DIR.parent.parent
if str(BENCH_DIR) not in sys.path:
    sys.path.insert(0, str(BENCH_DIR))

import agent_eval  # noqa: E402
import key_pool  # noqa: E402
import stats_math  # noqa: E402

DEFAULT_TKR_BIN = ROOT / "target" / "release" / "tkr"
OUT_DIR = BENCH_DIR / "results" / "prompt_eval"
OUT_JSON = OUT_DIR / "results.json"
OUT_MD = ROOT / "reports" / "prompt_vs_tkr.md"
MODES = ("raw", "prompt_only", "tkr")
MAX_TURNS = 14

RAW_SYSTEM_PROMPT = """You are an AI software engineering agent working in a Linux workspace.
Use `run_shell`, `grep_file`, and `read_file` to solve the user's request accurately.
Issue parallel tool calls when independent, and answer concisely with exact observed values once verified."""

PROMPT_ONLY_SYSTEM_PROMPT = """You are an AI software engineering agent working in a Linux workspace.
You are an expert at keeping terminal outputs small and token-efficient using standard shell tools:
- Prefer targeted CLI flags whenever available (`gh ... --json ... --jq ...`, `git diff --stat`, `git log --oneline`, `rg -n`, `--limit`).
- Pipe verbose outputs through `| grep`, `| head`, `| tail`, `| jq`, or short `python3 -c` filters, or redirect large dumps to a `/tmp/` file and inspect with `grep_file`/`read_file`.
- Avoid re-running commands whose results you already have.
- Issue parallel tool calls when independent, and answer concisely with exact observed values once verified."""

# Zero static prompt tax: `tkr` uses the EXACT same neutral system prompt as `raw`,
# relying purely on native PreToolUse/PostToolUse hooks + the self-describing `.raw` pointer.
TKR_SYSTEM_PROMPT = RAW_SYSTEM_PROMPT


def _setup_unknown_json_fixture(workdir: Path) -> None:
    """Generates a deterministic ~110 KB nested JSON payload with an unknown schema."""
    clusters = []
    for c_idx in range(1, 21):
        nodes = []
        for n_idx in range(1, 26):
            is_target = c_idx == 17 and n_idx == 19
            nodes.append(
                {
                    "node_id": f"node-c{c_idx:02d}-{n_idx:02d}",
                    "zone": f"us-east-{(n_idx % 3) + 1}a",
                    "status": "degraded" if is_target else "healthy",
                    "cpu_pct": 94.2 if is_target else round(12.0 + (n_idx * 1.7) % 35.0, 1),
                    "mem_mb": 14800 if is_target else 2048 + n_idx * 64,
                    "diagnostics": {
                        "last_error": "OOM_GUARD_TRIPPED" if is_target else None,
                        "maintenance_token": "MNT-9482-DELTA" if is_target else None,
                        "tags": ["prod", "compute", f"shard-{c_idx}"],
                    },
                }
            )
        clusters.append(
            {
                "cluster": f"prod-eu-{c_idx:02d}",
                "region": "eu-central-1",
                "node_count": len(nodes),
                "nodes": nodes,
            }
        )
    payload = {
        "schema_version": "2026.4",
        "generated_at": "2026-12-25T10:00:00Z",
        "fleet": {"total_clusters": len(clusters), "clusters": clusters},
    }
    (workdir / "fleet_dump.json").write_text(json.dumps(payload, indent=2), encoding="utf-8")


def _setup_noisy_python_job(workdir: Path) -> None:
    """Generates a local noisy Python script with a buried failure and error code."""
    script = """import sys
for i in range(1, 320):
    print(f"2026-12-25T10:{i // 60:02d}:{i % 60:02d}Z INFO worker_pool shard={i % 8} processed_batch={i} latency_ms={10 + (i % 17)}")
print("2026-12-25T10:05:21Z WARN retrying billing sync RETRY_CODE=E_QUOTA_77")
print("Traceback (most recent call last):")
print('  File "/usr/lib/python3.12/site-packages/urllib3/connectionpool.py", line 714, in urlopen')
print("    httplib_response = self._make_request(conn, method, url)")
print('  File "/usr/lib/python3.12/site-packages/requests/adapters.py", line 519, in send')
print("    raise ConnectionError(e, request=request)")
print('  File "src/billing_worker.py", line 42, in flush_invoices')
print('    quota_limit = headers["X-Quota-Limit"]')
print("KeyError: 'X-Quota-Limit'")
for i in range(320, 620):
    print(f"2026-12-25T10:{i // 60:02d}:{i % 60:02d}Z INFO cleanup_worker flushed_slot={i} ok")
sys.exit(1)
"""
    (workdir / "run_noisy_job.py").write_text(script, encoding="utf-8")


def _setup_tabular_cluster_script(workdir: Path) -> None:
    """Generates a custom CLI script printing a 120-row multi-column ops table with 1 outlier."""
    script = """print(f"{'SERVICE':<26} {'REGION':<12} {'REPLICAS':<10} {'STATUS':<18} {'P99_MS':<8} {'RESTARTS'}")
for i in range(1, 121):
    if i == 87:
        print(f"{'edge-gateway-87':<26} {'eu-west-1':<12} {'0/3':<10} {'CrashLoopBackOff':<18} {'9420':<8} {'14'}")
    else:
        print(f"{f'worker-svc-{i:03d}':<26} {'us-east-1':<12} {'3/3':<10} {'Running':<18} {str(12 + i % 19):<8} {'0'}")
"""
    (workdir / "cluster_status.py").write_text(script, encoding="utf-8")


def _setup_large_diff_repo(workdir: Path) -> None:
    """Initializes a temp git repo with a 350-line Cargo.lock diff + 1 real source change."""
    subprocess.run(["git", "init", "-q"], cwd=workdir, check=True)
    subprocess.run(["git", "config", "user.email", "bench@example.com"], cwd=workdir, check=True)
    subprocess.run(["git", "config", "user.name", "Bench"], cwd=workdir, check=True)
    (workdir / "src").mkdir(exist_ok=True)
    lock_v1 = "".join(f'[[package]]\nname = "dep_{i}"\nversion = "1.0.0"\n\n' for i in range(1, 120))
    (workdir / "Cargo.lock").write_text(lock_v1, encoding="utf-8")
    (workdir / "src" / "config.rs").write_text(
        "pub const MAX_RETRIES: usize = 3;\npub const IDLE_TIMEOUT_MS: u64 = 1500;\n",
        encoding="utf-8",
    )
    subprocess.run(["git", "add", "."], cwd=workdir, check=True)
    subprocess.run(["git", "commit", "-q", "-m", "init"], cwd=workdir, check=True)

    lock_v2 = "".join(f'[[package]]\nname = "dep_{i}"\nversion = "1.0.1"\n\n' for i in range(1, 120))
    (workdir / "Cargo.lock").write_text(lock_v2, encoding="utf-8")
    (workdir / "src" / "config.rs").write_text(
        "pub const MAX_RETRIES: usize = 3;\npub const IDLE_TIMEOUT_MS: u64 = 9500;\n",
        encoding="utf-8",
    )


def _setup_mixed_script_workspace(workdir: Path) -> None:
    """Generates a ~6 KB mixed-output script (config + summary) to test Tier-B PostToolUse safety."""
    lines = ["=== CONFIG SNAPSHOT ==="]
    for i in range(1, 75):
        lines.append(f"feature_flag_{i:02d} = enabled_tier_{i % 4} # rollout window week {i}")
    lines.append("CRITICAL_RATE_LIMIT = 420_req_per_min")
    lines.append("=== ROUTE TABLE ===")
    for i in range(1, 60):
        lines.append(f"GET /v1/resource/{i:02d}/metrics -> handler_v{i % 3}")
    (workdir / "dump_env.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")


TASKS: list[dict[str, Any]] = [
    {
        "id": "gh_pr_triage",
        "title": "GitHub PR Triage (`asyncapi/generator` #2356)",
        "requires": ["gh"],
        "expected_facts": ["2356", "protobufjs", "master"],
        "prompt": (
            "Inspect pull request #2356 in `asyncapi/generator` using `gh`. "
            "Report concisely: (1) the PR title and author, (2) whether CI checks passed or failed, "
            "(3) which dependency/package is updated in the diff, and (4) the repository's default branch."
        ),
    },
    {
        "id": "gh_ci_release_audit",
        "title": "GitHub Issue, Repo License & Release Audit",
        "requires": ["gh"],
        "expected_facts": ["2351", "14.1.0", "MIT"],
        "prompt": (
            "Using `gh`, investigate: (1) issue #2351 in `asyncapi/generator` (title), "
            "(2) `tokio-rs/tokio` repository license SPDX ID and default branch, and "
            "(3) `BurntSushi/ripgrep` release `14.1.0` highlights. "
            "Return a concise summary with exact values."
        ),
    },
    {
        "id": "web_docs_api",
        "title": "Web Docs & Crates.io JSON Research",
        "requires": ["curl"],
        "expected_facts": ["memchr", "serde_json", "name"],
        "prompt": (
            "Fetch and inspect these three URLs using `curl`: "
            "(1) `https://docs.rs/memchr/latest/memchr/` — crate purpose and two exported functions, "
            "(2) `https://crates.io/api/v1/crates/serde_json` — `newest_version` and total `downloads`, "
            "(3) `https://doc.rust-lang.org/cargo/reference/manifest.html` — required `[package]` fields. "
            "Return a concise summary with exact observed values."
        ),
    },
    {
        "id": "unknown_json_needle",
        "title": "Unknown-Schema 110 KB JSON Needle Search",
        "requires": ["python3"],
        "setup": _setup_unknown_json_fixture,
        "expected_facts": ["node-c17-19", "MNT-9482-DELTA", "OOM_GUARD_TRIPPED"],
        "prompt": (
            "There is a file `fleet_dump.json` in the current working directory with an unfamiliar JSON structure. "
            "Find the single degraded node and report its exact `node_id`, `last_error`, and `maintenance_token`."
        ),
    },
    {
        "id": "cargo_test_repeat_loop",
        "title": "Cargo Test & Repeat-Verify Loop",
        "requires": ["cargo"],
        "cwd": str(ROOT),
        "expected_facts": ["8", "4", "passed"],
        "prompt": (
            "In this Rust workspace, run `cargo test --locked --test wiring_tests` and "
            "`cargo test --locked --test phase1_tests`. Then verify `src/router.rs` exists and "
            "re-run `cargo test --locked --test wiring_tests` once more to confirm repeatability. "
            "Report the exact pass/fail counts for both test binaries."
        ),
    },
    {
        "id": "git_history_review",
        "title": "Git History & Repo Metadata Check",
        "requires": ["git"],
        "cwd": str(ROOT),
        "expected_facts": ["1ecda9e", "tokrim"],
        "prompt": (
            "Inspect this git repository: report (1) the commit subject and author of commit `1ecda9e`, "
            "(2) the current branch name, and (3) the package `name` and `version` from `Cargo.toml`."
        ),
    },
    {
        "id": "repo_symbol_search",
        "title": "Targeted Repo Symbol Lookup (Small-Output Floor)",
        "requires": ["rg"],
        "cwd": str(ROOT),
        "expected_facts": ["TOKRIM_MIN_BYTES", "is_synthetic_placeholder", "1_536"],
        "prompt": (
            "Search this repository for `TOKRIM_MIN_BYTES` and `is_synthetic_placeholder`. "
            "Report the exact file path where each is defined and the exact numeric byte constant "
            "used for the hook-mode Do-No-Harm floor in `src/transformer.rs`."
        ),
    },
    {
        "id": "noisy_python_log_debug",
        "title": "Noisy Python Script Failure Triage (620 lines)",
        "requires": ["python3"],
        "setup": _setup_noisy_python_job,
        "expected_facts": ["src/billing_worker.py", "42", "E_QUOTA_77", "X-Quota-Limit"],
        "prompt": (
            "Run `python3 run_noisy_job.py` in the current directory. It fails amidst verbose logs. "
            "Report the exact user source file and line number where it raised, the missing key name, "
            "and the `RETRY_CODE` value."
        ),
    },
    # --- Unseen Holdout Tasks (anti-overfitting generalization checks) ---
    {
        "id": "holdout_light_edit_check",
        "title": "[Holdout] Light-Touch Repo Metadata Check (0%-Overhead Gate)",
        "requires": ["git"],
        "cwd": str(ROOT),
        "expected_facts": ["tokrim", "tkr"],
        "prompt": (
            "Quickly check `Cargo.toml` and `git status` in this workspace. "
            "Report the package name, binary name (`[[bin]]`), and current git branch."
        ),
    },
    {
        "id": "holdout_tabular_cluster_triage",
        "title": "[Holdout] Custom 120-Row Tabular CLI Triage",
        "requires": ["python3"],
        "setup": _setup_tabular_cluster_script,
        "expected_facts": ["edge-gateway-87", "CrashLoopBackOff", "14"],
        "prompt": (
            "Run `python3 cluster_status.py` in the current directory to check service health. "
            "Identify the single unhealthy service and report its exact name, status, and restart count."
        ),
    },
    {
        "id": "holdout_large_diff_review",
        "title": "[Holdout] Large Lockfile + Source Git Diff Review",
        "requires": ["git"],
        "setup": _setup_large_diff_repo,
        "expected_facts": ["IDLE_TIMEOUT_MS", "9500"],
        "prompt": (
            "Inspect the uncommitted `git diff` in the current repository. "
            "Ignore dependency lockfile churn and report which Rust constant changed in `src/config.rs` "
            "and its new numeric value."
        ),
    },
    {
        "id": "holdout_mixed_script_safety",
        "title": "[Holdout] Mixed-Output Compound Script (Tier-B Safety)",
        "requires": ["python3"],
        "setup": _setup_mixed_script_workspace,
        "expected_facts": ["420_req_per_min", "feature_flag_74"],
        "prompt": (
            "Inspect `dump_env.txt` in the current directory and report the exact value of "
            "`CRITICAL_RATE_LIMIT` and the rollout window week of `feature_flag_74`."
        ),
    },
]


def run_tkr_pre_hook(tkr_bin: Path, command: str, session_id: str, env: dict[str, str]) -> str:
    """Invokes the real `tkr hook claude` PreToolUse rewriter; returns command unchanged on pass-through."""
    payload = json.dumps(
        {
            "session_id": session_id,
            "tool_name": "Bash",
            "tool_input": {"command": command},
        }
    ).encode("utf-8")
    try:
        proc = subprocess.run(
            [str(tkr_bin), "hook", "claude"],
            input=payload,
            capture_output=True,
            env=env,
            timeout=10,
            check=False,
        )
        if proc.returncode == 0 and proc.stdout.strip():
            parsed = json.loads(proc.stdout.decode("utf-8", errors="replace"))
            updated = (
                parsed.get("hookSpecificOutput", {})
                .get("updatedInput", {})
                .get("command")
            )
            if isinstance(updated, str) and updated.strip():
                return updated
    except Exception:
        pass
    return command


def run_tkr_post_hook(
    tkr_bin: Path,
    command: str,
    stdout_text: str,
    session_id: str,
    workdir: Path,
    env: dict[str, str],
) -> str:
    """Invokes real `tkr hook post` on large uncovered stdout (>= 4 KB)."""
    if len(stdout_text.encode("utf-8")) < 4096:
        return stdout_text
    payload = json.dumps(
        {
            "session_id": session_id,
            "cwd": str(workdir),
            "tool_name": "Bash",
            "tool_input": {"command": command},
            "tool_response": stdout_text,
        }
    ).encode("utf-8")
    try:
        proc = subprocess.run(
            [str(tkr_bin), "hook", "post"],
            input=payload,
            capture_output=True,
            env=env,
            timeout=10,
            check=False,
        )
        if proc.returncode == 0 and proc.stdout.strip():
            parsed = json.loads(proc.stdout.decode("utf-8", errors="replace"))
            updated = parsed.get("hookSpecificOutput", {}).get("updatedToolOutput")
            if isinstance(updated, str) and updated:
                return updated
    except Exception:
        pass
    return stdout_text


def compute_turn_billed_usd(
    turn_usages: list[dict[str, int]],
    model_key: str,
) -> float:
    """Computes cache-aware billed USD from per-turn prompt/output token counts.

    When a turn dict includes real provider-reported cache fields
    (`cache_read_tokens`, `cache_write_tokens`, or `uncached_input_tokens`),
    those exact counts are used directly. Otherwise falls back to prefix-caching
    simulation (Turn 1 cache-writes the prompt; later turns cache-read the
    shared prefix `min(prev_prompt, cur_prompt)` and cache-write the delta).
    """
    total_usd = 0.0
    prev_prompt = 0
    for u in turn_usages:
        cur_prompt = int(u.get("prompt_tokens", 0))
        out_toks = int(u.get("candidate_tokens", 0)) + int(u.get("thought_tokens", 0))
        if (
            "cache_read_tokens" in u
            or "cache_write_tokens" in u
            or "uncached_input_tokens" in u
        ):
            cache_read = int(u.get("cache_read_tokens", 0))
            cache_write = int(u.get("cache_write_tokens", 0))
            uncached_in = int(
                u.get("uncached_input_tokens", max(0, cur_prompt - cache_read - cache_write))
            )
        else:
            uncached_in = 0
            if prev_prompt == 0:
                cache_read = 0
                cache_write = cur_prompt
            else:
                cache_read = min(prev_prompt, cur_prompt)
                cache_write = max(0, cur_prompt - prev_prompt)
        total_usd += stats_math.estimate_billed_usd(
            uncached_input=uncached_in,
            cache_write=cache_write,
            cache_read=cache_read,
            output_tokens=out_toks,
            model_key=model_key,
        )
        prev_prompt = cur_prompt
    return total_usd


def run_single_task(
    task: dict[str, Any],
    mode: str,
    provider: str,
    api_key: str,
    base_url: str,
    model: str,
    tkr_bin: Path,
) -> dict[str, Any]:
    system_prompt = {
        "raw": RAW_SYSTEM_PROMPT,
        "prompt_only": PROMPT_ONLY_SYSTEM_PROMPT,
        "tkr": TKR_SYSTEM_PROMPT,
    }[mode]

    if provider == "gemini":
        contents: list[dict[str, Any]] = [
            {"role": "user", "parts": [{"text": task["prompt"]}]}
        ]
    else:
        contents = [{"role": "user", "content": task["prompt"]}]

    turn_usages: list[dict[str, int]] = []
    shell_calls: list[dict[str, Any]] = []
    grep_calls = 0
    read_calls = 0
    raw_recalls = 0
    failed_shells = 0
    pipes_or_filters = 0
    harness_spills = 0
    final_answer = ""
    t0 = time.monotonic()

    with tempfile.TemporaryDirectory(prefix=f"tkr_peval_{mode}_") as tmp:
        tmp_path = Path(tmp)
        workdir = Path(task["cwd"]) if task.get("cwd") else tmp_path
        setup_fn = task.get("setup")
        if callable(setup_fn):
            setup_fn(workdir)

        sid = f"peval-{task['id']}-{mode}-{int(t0 * 1000)}"
        session_env = dict(os.environ)
        session_env["PATH"] = f"{tkr_bin.parent}:{session_env.get('PATH', '')}"
        session_env["TOKRIM_SESSION_ID"] = sid
        session_env["TOKRIM_NO_UPDATE_CHECK"] = "1"
        session_env["XDG_DATA_HOME"] = str(tmp_path / "xdg_data")
        session_env["TOKRIM_SPILL_DIR"] = str(tmp_path / "spill")
        (tmp_path / "spill").mkdir(parents=True, exist_ok=True)

        for _ in range(MAX_TURNS):
            turn_res = agent_eval.call_llm_turn(
                provider, api_key, base_url, model, system_prompt, contents
            )
            turn_usages.append(turn_res["usage"])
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
                    raw_cmd = str(args.get("command", "")).strip()
                    used_filter = any(
                        tok in raw_cmd
                        for tok in ("|", "--jq", "--json", "--stat", "--oneline", "python3 -c", "jq ")
                    )
                    if used_filter:
                        pipes_or_filters += 1

                    actual_cmd = raw_cmd
                    hook_rewritten = False
                    if mode == "tkr":
                        actual_cmd = run_tkr_pre_hook(tkr_bin, raw_cmd, sid, session_env)
                        hook_rewritten = actual_cmd != raw_cmd

                    rc, out, err = agent_eval.exec_shell(actual_cmd, workdir, env=session_env)
                    if rc != 0:
                        failed_shells += 1

                    post_compacted = False
                    if mode == "tkr" and not hook_rewritten and len(out.encode("utf-8")) >= 4096:
                        new_out = run_tkr_post_hook(
                            tkr_bin, raw_cmd, out, sid, workdir, session_env
                        )
                        if new_out != out:
                            out = new_out
                            post_compacted = True

                    out_bytes = len(out.encode("utf-8")) + len(err.encode("utf-8"))
                    shell_calls.append(
                        {
                            "command": raw_cmd,
                            "executed": actual_cmd,
                            "hook_rewritten": hook_rewritten,
                            "post_compacted": post_compacted,
                            "exit_code": rc,
                            "out_bytes": out_bytes,
                        }
                    )

                    shown_out = out
                    if len(shown_out) > agent_eval.HARNESS_SPILL_CHARS:
                        harness_spills += 1
                        spill_path = tmp_path / f"harness_stdout_{len(shell_calls)}.txt"
                        spill_path.write_text(shown_out, encoding="utf-8")
                        head = shown_out[: agent_eval.HARNESS_SPILL_CHARS // 2]
                        tail = shown_out[-(agent_eval.HARNESS_SPILL_CHARS // 4) :]
                        shown_out = (
                            f"{head}\n\n... [harness truncated {len(shown_out) - len(head) - len(tail):,} chars; "
                            f"full output saved to {spill_path} — use grep_file or read_file to inspect] ...\n\n{tail}"
                        )
                    payload = {"exit_code": rc, "stdout": shown_out, "stderr": err[:4000]}
                elif name == "grep_file":
                    path_str = str(args.get("path", ""))
                    pattern = str(args.get("pattern", ""))
                    grep_calls += 1
                    if path_str.endswith(".raw"):
                        raw_recalls += 1
                    payload = {"result": agent_eval.handle_grep_file(path_str, pattern)}
                elif name == "read_file":
                    path_str = str(args.get("path", ""))
                    s_line = int(args.get("start_line", 1))
                    e_line = int(args.get("end_line", s_line + 100))
                    read_calls += 1
                    if path_str.endswith(".raw"):
                        raw_recalls += 1
                    payload = {"result": agent_eval.handle_read_file(path_str, s_line, e_line)}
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
                        {"role": "tool", "tool_call_id": call_id, "content": json.dumps(payload)}
                    )
            elif provider == "anthropic":
                contents.append(
                    {
                        "role": "user",
                        "content": [
                            {"type": "tool_result", "tool_use_id": call_id, "content": json.dumps(payload)}
                            for call_id, _, payload in tool_results
                        ],
                    }
                )

    elapsed = round(time.monotonic() - t0, 2)
    prompt_tokens = sum(u["prompt_tokens"] for u in turn_usages)
    candidate_tokens = sum(u["candidate_tokens"] for u in turn_usages)
    thought_tokens = sum(u["thought_tokens"] for u in turn_usages)
    output_tokens = candidate_tokens + thought_tokens
    total_tokens = sum(u["total_tokens"] for u in turn_usages)

    provider_rate_key = stats_math.resolve_model_rate_key(model)
    provider_usd = compute_turn_billed_usd(turn_usages, provider_rate_key)
    sonnet_cached_usd = compute_turn_billed_usd(turn_usages, "claude-sonnet")
    has_provider_cache = any(
        "cache_read_tokens" in u or "cache_write_tokens" in u or "uncached_input_tokens" in u
        for u in turn_usages
    )
    cache_read_tokens = sum(int(u.get("cache_read_tokens", 0)) for u in turn_usages)
    cache_write_tokens = sum(int(u.get("cache_write_tokens", 0)) for u in turn_usages)
    uncached_input_tokens = sum(int(u.get("uncached_input_tokens", 0)) for u in turn_usages)

    expected = task.get("expected_facts", [])
    lower_ans = final_answer.lower()
    missing = [f for f in expected if f.lower() not in lower_ans]

    return {
        "mode": mode,
        "turns": len(turn_usages),
        "elapsed_s": elapsed,
        "prompt_tokens": prompt_tokens,
        "output_tokens": output_tokens,
        "total_tokens": total_tokens,
        "cache_accounting": "provider" if has_provider_cache else "simulated",
        "uncached_input_tokens": uncached_input_tokens,
        "cache_write_tokens": cache_write_tokens,
        "cache_read_tokens": cache_read_tokens,
        "provider_usd": round(provider_usd, 6),
        "sonnet_cached_usd": round(sonnet_cached_usd, 6),
        "shell_calls_count": len(shell_calls),
        "failed_shells": failed_shells,
        "pipes_or_filters": pipes_or_filters,
        "harness_spills": harness_spills,
        "grep_calls": grep_calls,
        "read_calls": read_calls,
        "raw_recalls": raw_recalls,
        "facts_passed": len(expected) - len(missing),
        "facts_total": len(expected),
        "missing_facts": missing,
        "shell_calls": shell_calls,
        "final_answer_preview": final_answer[:400],
    }


def aggregate_runs(runs: list[dict[str, Any]]) -> dict[str, Any]:
    """Selects median run by total_tokens while recording per-run stats."""
    ordered = sorted(runs, key=lambda r: r["total_tokens"])
    rep = dict(ordered[len(ordered) // 2])
    rep["runs_n"] = len(runs)
    rep["median_total_tokens"] = stats_math.median([float(r["total_tokens"]) for r in runs])
    rep["median_output_tokens"] = stats_math.median([float(r["output_tokens"]) for r in runs])
    rep["median_sonnet_usd"] = stats_math.median([float(r["sonnet_cached_usd"]) for r in runs])
    rep["median_provider_usd"] = stats_math.median([float(r["provider_usd"]) for r in runs])
    rep["all_runs_summary"] = [
        {
            "total_tokens": r["total_tokens"],
            "output_tokens": r["output_tokens"],
            "sonnet_cached_usd": r["sonnet_cached_usd"],
            "turns": r["turns"],
            "failed_shells": r["failed_shells"],
            "facts": f"{r['facts_passed']}/{r['facts_total']}",
        }
        for r in runs
    ]
    return rep


def render_markdown(report: dict[str, Any]) -> str:
    tasks = report["tasks"]
    runs_k = report["runs_per_mode"]
    model = report["model"]
    provider = report["provider"]

    def _sum(mode: str, field: str) -> float:
        return sum(float(t["modes"][mode][field]) for t in tasks if mode in t["modes"])

    raw_tok = _sum("raw", "median_total_tokens")
    po_tok = _sum("prompt_only", "median_total_tokens")
    tkr_tok = _sum("tkr", "median_total_tokens")

    raw_out = _sum("raw", "median_output_tokens")
    po_out = _sum("prompt_only", "median_output_tokens")
    tkr_out = _sum("tkr", "median_output_tokens")

    use_provider_usd = provider in ("anthropic", "openai")
    usd_field = "median_provider_usd" if use_provider_usd else "median_sonnet_usd"
    rate_key = stats_math.resolve_model_rate_key(model) if use_provider_usd else "claude-sonnet"
    in_r, cw_r, cr_r, out_r = stats_math.MODEL_BILLING_RATES[rate_key]
    rate_label = (
        f"{rate_key} rates"
        if use_provider_usd
        else "Claude Sonnet 4 rates"
    )
    has_provider_cache = any(
        t["modes"][m].get("cache_accounting") == "provider"
        for t in tasks
        for m in MODES
        if m in t["modes"]
    )
    cache_note = "provider-reported cache tokens" if has_provider_cache else "simulated prefix caching"
    temp_note = (
        "temperature=0.0"
        if agent_eval._supports_temperature_zero(provider, model)
        else "default temperature"
    )

    raw_usd_list = [float(t["modes"]["raw"][usd_field]) for t in tasks]
    po_usd_list = [float(t["modes"]["prompt_only"][usd_field]) for t in tasks]
    tkr_usd_list = [float(t["modes"]["tkr"][usd_field]) for t in tasks]

    raw_usd_sum = sum(raw_usd_list)
    po_usd_sum = sum(po_usd_list)
    tkr_usd_sum = sum(tkr_usd_list)

    raw_usd_med = stats_math.median(raw_usd_list)
    po_usd_med = stats_math.median(po_usd_list)
    tkr_usd_med = stats_math.median(tkr_usd_list)

    _, n_rw, p_tkr_vs_raw = stats_math.wilcoxon_signed_rank(raw_usd_list, tkr_usd_list)
    _, n_po, p_tkr_vs_po = stats_math.wilcoxon_signed_rank(po_usd_list, tkr_usd_list)

    def _pct_vs(val: float, base: float) -> str:
        if base <= 0:
            return "0.0%"
        diff = (1.0 - val / base) * 100.0
        return f"{diff:+.1f}%"

    lines = [
        "# Unconstrained Goal-Oriented Eval: `raw` vs `prompt_only` vs `tkr`",
        "",
        f"**Updated:** {report['updated']}  ",
        f"**Provider / Model:** `{provider}:{model}` (`{temp_note}`, `k={runs_k}` runs per mode, median reported)  ",
        f"**Tasks:** {len(tasks)} unconstrained real-world engineering tasks (no pipe, redirect, or flag bans)",
        "",
        "> **Why this eval exists:** Skeptics rightly ask whether a smart prompt telling the model to use `--jq`, `--stat`, `| grep`, and `| head` achieves the same savings as `tkr` without installing any tool. This harness gives every mode complete shell freedom and steelmans `prompt_only` fairly.",
        "",
        "## Headline Summary (Sum of Task Medians)",
        "",
        f"| Mode | Total API Tokens | Cut vs `raw` | 5× Output Tokens | Cache-Aware Est. USD ({rate_label}) | USD Delta vs `raw` | Median Task USD | Turns | Failed Shells | Pipes/Filters Used | Accuracy |",
        "| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :---: |",
    ]
    for mode, tok, out_t, usd_s, usd_m in (
        ("raw", raw_tok, raw_out, raw_usd_sum, raw_usd_med),
        ("prompt_only", po_tok, po_out, po_usd_sum, po_usd_med),
        ("tkr", tkr_tok, tkr_out, tkr_usd_sum, tkr_usd_med),
    ):
        turns_s = int(_sum(mode, "turns"))
        fails_s = int(_sum(mode, "failed_shells"))
        pipes_s = int(_sum(mode, "pipes_or_filters"))
        fp = int(_sum(mode, "facts_passed"))
        ft = int(_sum(mode, "facts_total"))
        lines.append(
            f"| `{mode}` | {int(tok):,} | {_pct_vs(tok, raw_tok)} | {int(out_t):,} | "
            f"${usd_s:.4f} | {_pct_vs(usd_s, raw_usd_sum)} | ${usd_m:.4f} | "
            f"{turns_s} | {fails_s} | {pipes_s} | **{fp}/{ft}** |"
        )

    lines.extend(
        [
            "",
            f"- **Wilcoxon signed-rank (`tkr` vs `raw` task USD):** `n={n_rw}`, `p={p_tkr_vs_raw:.4f}`",
            f"- **Wilcoxon signed-rank (`tkr` vs `prompt_only` task USD):** `n={n_po}`, `p={p_tkr_vs_po:.4f}`",
            f"- **Direct `tkr` vs `prompt_only` USD delta:** **{_pct_vs(tkr_usd_sum, po_usd_sum)}** (tokens: **{_pct_vs(tkr_tok, po_tok)}**)",
            "",
            "## Per-Task Breakdown (Median of `k` Runs)",
            "",
            "| Task | `raw` Tok (USD) | `prompt_only` Tok (USD) | `tkr` Tok (USD) | `tkr` vs `raw` | `tkr` vs `prompt_only` | Turns (R/P/T) | Fails (R/P/T) | Acc (R/P/T) |",
            "| :--- | ---: | ---: | ---: | ---: | ---: | :---: | :---: | :---: |",
        ]
    )

    tkr_beats_po: list[str] = []
    po_beats_tkr: list[str] = []
    ties: list[str] = []
    for t in tasks:
        mr = t["modes"]["raw"]
        mp = t["modes"]["prompt_only"]
        mt = t["modes"]["tkr"]
        rt, pt, tt = mr["median_total_tokens"], mp["median_total_tokens"], mt["median_total_tokens"]
        ru, pu, tu = mr[usd_field], mp[usd_field], mt[usd_field]
        lines.append(
            f"| `{t['id']}` | {int(rt):,} (${ru:.4f}) | {int(pt):,} (${pu:.4f}) | {int(tt):,} (${tu:.4f}) | "
            f"{_pct_vs(tu, ru)} | {_pct_vs(tu, pu)} | "
            f"{mr['turns']}/{mp['turns']}/{mt['turns']} | "
            f"{mr['failed_shells']}/{mp['failed_shells']}/{mt['failed_shells']} | "
            f"{mr['facts_passed']}/{mr['facts_total']} · {mp['facts_passed']}/{mp['facts_total']} · {mt['facts_passed']}/{mt['facts_total']} |"
        )
        usd_diff_pct = ((pu - tu) / pu * 100.0) if pu > 0 else 0.0
        if usd_diff_pct >= 5.0:
            tkr_beats_po.append(f"`{t['id']}` (`tkr` {usd_diff_pct:+.1f}% USD vs `prompt_only`)")
        elif usd_diff_pct <= -5.0:
            po_beats_tkr.append(f"`{t['id']}` (`prompt_only` {-usd_diff_pct:+.1f}% cheaper USD than `tkr`)")
        else:
            ties.append(f"`{t['id']}` (within ±5% USD)")

    lines.extend(
        [
            "",
            "## Honest Takeaways (Wins, Ties & Losses)",
            "",
            f"- **Where `tkr` beat `prompt_only` (≥5% USD cheaper):** {', '.join(tkr_beats_po) if tkr_beats_po else 'none'}",
            f"- **Where `prompt_only` beat `tkr` (≥5% USD cheaper):** {', '.join(po_beats_tkr) if po_beats_tkr else 'none'}",
            f"- **Virtual ties (within ±5% USD):** {', '.join(ties) if ties else 'none'}",
            "",
            "## Methodology & Caveats",
            "",
            "1. **No artificial handicaps:** Every mode had full shell access (`| grep`, `--jq`, `--stat`, `python3 -c`, `/tmp` redirects). `tkr` used the real compiled `tkr hook claude` (`PreToolUse`, `TOKRIM_HOOK=1`) + `tkr hook post` (`PostToolUse`) binaries.",
            "2. **Model caveat:** This run used `" + f"{provider}:{model}" + "`. Frontier coding models (Claude Opus/Sonnet, GPT-5.x) write better one-liner `jq`/`grep` filters than lightweight models, so `prompt_only` may close part of the gap on frontier harnesses. Anyone can reproduce on frontier models with one command:",
            "   ```bash",
            "   ANTHROPIC_API_KEY=... python3 scripts/bench/prompt_baseline_eval.py --provider anthropic --model claude-sonnet-5-6 --runs 3 --out-dir /tmp/peval-claude",
            "   OPENAI_API_KEY=...    python3 scripts/bench/prompt_baseline_eval.py --provider openai --model gpt-6.2-sol --runs 3 --out-dir /tmp/peval-openai",
            "   ```",
            f"3. **Billing model:** Using `{rate_label}` (`${in_r:g} / ${cw_r:g} / ${cr_r:g} / ${out_r:g}` per 1M for uncached input / cache write / cache read / output) with **{cache_note}**, so extra turns or verbose filter generation cannot hide behind raw byte counts.",
            "",
            "## Full Command Trace (Inspect Every Shell Call)",
            "",
        ]
    )

    for t in tasks:
        lines.append(f"<details><summary><code>{t['id']}</code> — {t['title']}</summary>")
        lines.append("")
        for mode in MODES:
            m = t["modes"][mode]
            lines.append(
                f"**`{mode}`** (`{int(m['median_total_tokens']):,}` tok, `{int(m['median_output_tokens']):,}` out, "
                f"`${m[usd_field]:.4f}`, `{m['turns']}` turns, `{m['facts_passed']}/{m['facts_total']}` facts):"
            )
            for sc in m["shell_calls"]:
                tag = []
                if sc.get("hook_rewritten"):
                    tag.append("pre-hook")
                if sc.get("post_compacted"):
                    tag.append("post-hook")
                tstr = f" [{', '.join(tag)}]" if tag else ""
                lines.append(
                    f"- `exit={sc['exit_code']}` `{sc['out_bytes']:,}B`{tstr}: `{sc['command']}`"
                )
            lines.append("")
        lines.append("</details>")
        lines.append("")

    return "\n".join(lines)


def merge_task_results(
    fresh: list[dict[str, Any]],
    saved_by_id: dict[str, dict[str, Any]],
    task_defs: list[dict[str, Any]],
) -> list[dict[str, Any]]:
    """Merges freshly executed tasks with previously saved tasks in canonical `TASKS` order."""
    by_id: dict[str, dict[str, Any]] = dict(saved_by_id)
    for item in fresh:
        by_id[item["id"]] = item
    return [by_id[t["id"]] for t in task_defs if t["id"] in by_id]


def resolve_output_paths(out_dir: str) -> tuple[Path, Path, Path, bool]:
    """Resolves `(json_dir, json_path, md_path, is_custom)` for canonical or isolated runs."""
    if out_dir:
        d = Path(out_dir)
        return d, d / "results.json", d / "prompt_vs_tkr.md", True
    return OUT_DIR, OUT_JSON, OUT_MD, False


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Run unconstrained goal-oriented raw vs prompt_only vs tkr benchmark."
    )
    parser.add_argument("--provider", choices=("gemini", "openai", "anthropic"), default="gemini")
    parser.add_argument("--model", default="")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--tkr", type=Path, default=DEFAULT_TKR_BIN)
    parser.add_argument("--task", default="", help="Optional comma-separated task IDs (merges into saved results)")
    parser.add_argument(
        "--out-dir",
        default="",
        help="Write results.json and prompt_vs_tkr.md to a custom directory without touching committed reports",
    )
    parser.add_argument("--skip-sync", action="store_true", help="Skip updating REPORT.md and README.md")
    parser.add_argument("--parallel-modes", action="store_true")
    parser.add_argument("--resume", action="store_true")
    args = parser.parse_args()

    out_dir_path, out_json_path, out_md_path, is_custom_out = resolve_output_paths(args.out_dir)

    if not args.tkr.is_file():
        print(f"error: release binary not found at {args.tkr}; run `make build` first", file=sys.stderr)
        return 2

    base_url, default_model, env_var = agent_eval.DEFAULT_ENDPOINTS[args.provider]
    model = args.model or default_model
    key_pool.load_dotenv(ROOT / ".env")

    api_key = ""
    if args.provider == "gemini":
        keys = key_pool.discover_keys()
        if not keys:
            print("error: no GEMINI_API_KEY* found in env or .env", file=sys.stderr)
            return 2
        agent_eval._ACTIVE_KEY_POOL = key_pool.KeyPool(keys)
        api_key = keys[0]
        print(f"[prompt-eval] loaded {len(keys)} Gemini key(s), model={model}, k={args.runs}")
    else:
        api_key = os.environ.get(env_var, "").strip()
        if not api_key:
            print(f"error: set {env_var} in env or .env", file=sys.stderr)
            return 2
        print(f"[prompt-eval] provider={args.provider}, model={model}, k={args.runs}")

    selected_ids = {s.strip() for s in args.task.split(",") if s.strip()}
    selected_tasks = [
        t for t in TASKS
        if (not selected_ids or t["id"] in selected_ids)
        and all(shutil.which(req) for req in t.get("requires", []))
    ]
    if not selected_tasks:
        print("error: no runnable tasks matched", file=sys.stderr)
        return 2

    saved_by_id: dict[str, dict[str, Any]] = {}
    if (args.resume or selected_ids) and out_json_path.is_file():
        try:
            prev = json.loads(out_json_path.read_text(encoding="utf-8"))
            for item in prev.get("tasks", []):
                saved_by_id[item["id"]] = item
        except Exception:
            pass

    out_dir_path.mkdir(parents=True, exist_ok=True)
    completed: list[dict[str, Any]] = []

    for task in selected_tasks:
        tid = task["id"]
        if args.resume and not selected_ids and tid in saved_by_id and all(m in saved_by_id[tid].get("modes", {}) for m in MODES):
            print(f"[prompt-eval] resume skip {tid}", flush=True)
            completed.append(saved_by_id[tid])
            continue

        print(f"\n=== Task: {tid} — {task['title']} ===", flush=True)
        mode_results: dict[str, Any] = {}

        def _exec_mode(m: str) -> tuple[str, dict[str, Any]]:
            runs = []
            for r_idx in range(args.runs):
                res = run_single_task(task, m, args.provider, api_key, base_url, model, args.tkr)
                runs.append(res)
                print(
                    f"  [{tid}] {m:11s} run {r_idx + 1}/{args.runs}: "
                    f"{res['total_tokens']:,} tok (out {res['output_tokens']:,}), "
                    f"${res['sonnet_cached_usd']:.4f}, {res['turns']} turns, "
                    f"fails={res['failed_shells']}, acc={res['facts_passed']}/{res['facts_total']}",
                    flush=True,
                )
            return m, aggregate_runs(runs)

        if args.parallel_modes:
            with ThreadPoolExecutor(max_workers=len(MODES)) as ex:
                futs = [ex.submit(_exec_mode, m) for m in MODES]
                for fut in as_completed(futs):
                    m, agg = fut.result()
                    mode_results[m] = agg
        else:
            for m in MODES:
                _, agg = _exec_mode(m)
                mode_results[m] = agg

        completed.append({"id": tid, "title": task["title"], "modes": mode_results})
        # Checkpoint merged results after every task so partial progress never clobbers other tasks.
        merged_now = merge_task_results(completed, saved_by_id, TASKS) if selected_ids else completed
        partial = {
            "updated": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%d %H:%M UTC"),
            "provider": args.provider,
            "model": model,
            "runs_per_mode": args.runs,
            "tasks": merged_now,
        }
        out_json_path.write_text(json.dumps(partial, indent=2) + "\n", encoding="utf-8")

    final_tasks = merge_task_results(completed, saved_by_id, TASKS) if selected_ids else completed
    report = {
        "updated": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%d %H:%M UTC"),
        "provider": args.provider,
        "model": model,
        "runs_per_mode": args.runs,
        "tasks": final_tasks,
    }
    out_json_path.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    out_md_path.write_text(render_markdown(report), encoding="utf-8")
    print(f"\n[prompt-eval] wrote {out_md_path} and {out_json_path} ({len(final_tasks)} tasks total)")
    if not is_custom_out and not args.skip_sync:
        import sync_reports  # noqa: PLC0415

        sync_reports.sync_all(check_only=False)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
