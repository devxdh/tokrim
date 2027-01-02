#!/usr/bin/env python3
"""Canonical 3-arm live harness benchmark runner (`raw` vs `rtk` vs `tkr`).

Implements the publication-grade protocol in `.agents/skills/agent-benchmark/SKILL.md`:
- Runs pre-registered tasks against an independent pinned git repository inside
  clean detached worktrees (sharing a pre-warmed `CARGO_TARGET_DIR`).
- Rotates arm order per round using a balanced Latin square to cancel order and
  time-of-day drift.
- Enforces strict global plugin/rule isolation (backing up and unconditionally
  restoring `~/.gemini/GEMINI.md` and `~/.gemini/config/plugins/{tokrim,rtk}`).
- Isolates `TOKRIM_STATS_FILE`, `TOKRIM_SPILL_DIR`, and `RTK_DB_PATH` per trial
  for exact adoption proof.
- Parses Antigravity (`agy`) JSON output and `transcript.jsonl` for turns,
  uncached input, Turn-2+ post-tool fresh input, cache read, output + thinking
  tokens, host truncations, hook fires, recalls, and command exit-code errors.
- Grades every trial objectively (fact regexes + verification commands + diff scope).
- Computes exact Wilcoxon signed-rank p-values, Hodges-Lehmann shift, bootstrap
  95% CIs, baseline spread, and renders canonical Markdown report + log + JSONL.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import datetime as dt
import json
import os
import platform
import re
import shutil
import signal
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path
from typing import Any

BENCH_DIR = Path(__file__).resolve().parent
REPO_ROOT = BENCH_DIR.parent.parent
if str(BENCH_DIR) not in sys.path:
    sys.path.insert(0, str(BENCH_DIR))

import stats_math  # noqa: E402

ALL_ARMS = ("raw", "rtk", "tkr")

# Reference billing rate cards per 1M tokens: (uncached_input, cache_read, output_incl_thinking).
# Antigravity folds cache writes into input_tokens, so cache writes are priced at uncached_input.
GEM_REF_RATES = (1.25, 0.3125, 10.00)
SONNET56_REF_RATES = (2.00, 0.10, 10.00)

AGY_TRUNCATION_MARKERS = (
    "The tool's output was truncated due to being too long",
    "output was truncated due to being too long",
)
AGY_HOOK_REWRITE_MARKER = "A pre-tool hook changed the arguments of this tool call before it ran"
RECALL_PATTERNS = (
    re.compile(r"\btkr\s+recall\b", re.IGNORECASE),
    re.compile(r"\brtk\s+bypass\b", re.IGNORECASE),
    re.compile(r"/tokrim/[^\s'\"]+\.raw\b"),
    re.compile(r"\.raw\b"),
    re.compile(r"\brtk\s+recall\b", re.IGNORECASE),
)


def latin_square_arm_order(arms: list[str], round_idx: int) -> list[str]:
    """Returns a balanced Latin-square rotation of `arms` for 1-indexed `round_idx`."""
    if not arms:
        return []
    shift = (round_idx - 1) % len(arms)
    return arms[shift:] + arms[:shift]


def estimate_dual_usd(
    input_tokens: int,
    cache_read_tokens: int,
    output_and_thinking_tokens: int,
) -> tuple[float, float]:
    """Computes `(gem_ref_usd, sonnet56_ref_usd)` with cache-read discounting."""
    gem = (
        input_tokens * GEM_REF_RATES[0]
        + cache_read_tokens * GEM_REF_RATES[1]
        + output_and_thinking_tokens * GEM_REF_RATES[2]
    ) / 1_000_000.0
    s56 = (
        input_tokens * SONNET56_REF_RATES[0]
        + cache_read_tokens * SONNET56_REF_RATES[1]
        + output_and_thinking_tokens * SONNET56_REF_RATES[2]
    ) / 1_000_000.0
    return gem, s56


def _extract_command_from_tool_call(tc: dict[str, Any]) -> str:
    args = tc.get("args") or tc.get("arguments") or {}
    if isinstance(args, str):
        return args
    if isinstance(args, dict):
        for k in ("CommandLine", "command", "cmd", "Path", "path"):
            v = args.get(k)
            if isinstance(v, str):
                return v
    return ""


def parse_agy_transcript(transcript_path: Path) -> dict[str, Any]:
    """Parses an Antigravity `transcript.jsonl` into exact usage & behavioral counters."""
    metrics: dict[str, Any] = {
        "turns": 0,
        "turn1_input_tokens": 0,
        "input_tokens": 0,
        "post_tool_fresh_input": 0,
        "cache_read_tokens": 0,
        "cache_write_tokens": 0,
        "output_tokens": 0,
        "thinking_tokens": 0,
        "shell_calls": 0,
        "builtin_file_calls": 0,
        "truncations": 0,
        "hook_fires": 0,
        "post_hook_compactions": 0,
        "recalls": 0,
        "cmd_errors": 0,
        "hook_cmd_errors": 0,
        "final_text": "",
    }
    if not transcript_path.exists():
        return metrics

    with transcript_path.open("r", encoding="utf-8", errors="replace") as fh:
        for raw_line in fh:
            line = raw_line.strip()
            if not line:
                continue
            try:
                obj = json.loads(line)
            except json.JSONDecodeError:
                continue

            step_type = obj.get("type")
            if step_type == "PLANNER_RESPONSE":
                metrics["turns"] += 1
                in_tok = int(obj.get("input_tokens") or 0)
                cr_tok = int(obj.get("cache_read_tokens") or 0)
                cw_tok = int(obj.get("cache_write_tokens") or 0)
                out_tok = int(obj.get("output_tokens") or 0)
                think_tok = int(obj.get("thinking_tokens") or 0)

                metrics["input_tokens"] += in_tok
                if metrics["turns"] == 1:
                    metrics["turn1_input_tokens"] = in_tok
                else:
                    metrics["post_tool_fresh_input"] += in_tok
                metrics["cache_read_tokens"] += cr_tok
                metrics["cache_write_tokens"] += cw_tok
                metrics["output_tokens"] += out_tok
                metrics["thinking_tokens"] += think_tok

                content = obj.get("content")
                if isinstance(content, str) and content.strip():
                    metrics["final_text"] = content

                for tc in obj.get("tool_calls") or []:
                    if not isinstance(tc, dict):
                        continue
                    name = str(tc.get("name") or "")
                    cmd_text = _extract_command_from_tool_call(tc)
                    if name == "run_command":
                        metrics["shell_calls"] += 1
                    elif name in ("read_file", "edit_file", "write_file", "grep_search", "find_by_name"):
                        metrics["builtin_file_calls"] += 1
                    if cmd_text and any(p.search(cmd_text) for p in RECALL_PATTERNS):
                        # Avoid double-counting mentions in unrelated edit diffs; only count reads/shell recalls.
                        if name in ("run_command", "read_file"):
                            metrics["recalls"] += 1

            elif step_type == "GENERIC":
                content = str(obj.get("content") or "")
                exit_code = obj.get("exit_code")
                rewritten = (
                    AGY_HOOK_REWRITE_MARKER in content
                    or (
                        "Task Description:" in content
                        and (
                            "TOKRIM_HOOK=1" in content
                            or "tkr --max-bytes" in content
                            or "Task Description: rtk " in content
                        )
                    )
                )
                if rewritten:
                    metrics["hook_fires"] += 1
                if "[tkr: compacted" in content or "[tkr: post-compacted" in content:
                    metrics["post_hook_compactions"] += 1
                if any(m in content for m in AGY_TRUNCATION_MARKERS):
                    metrics["truncations"] += 1
                if exit_code is not None and int(exit_code) != 0:
                    metrics["cmd_errors"] += 1
                    if rewritten:
                        metrics["hook_cmd_errors"] += 1

    return metrics


def parse_agy_cli_json(stdout_text: str) -> dict[str, Any]:
    """Extracts structured fields from `agy --output-format json` stdout."""
    text = stdout_text.strip()
    if not text:
        return {}
    # Find last valid JSON object in case stderr/logs leaked into stdout.
    for candidate in (text, text.splitlines()[-1]):
        try:
            obj = json.loads(candidate)
            if isinstance(obj, dict):
                return obj
        except json.JSONDecodeError:
            continue
    start = text.rfind("{")
    if start != -1:
        try:
            obj = json.loads(text[start:])
            if isinstance(obj, dict):
                return obj
        except json.JSONDecodeError:
            pass
    return {}


def locate_agy_transcript(conversation_id: str, brain_root: Path | None = None) -> Path | None:
    """Finds the `transcript.jsonl` file for an Antigravity conversation ID."""
    if not conversation_id:
        return None
    root = brain_root or (Path.home() / ".gemini" / "antigravity-cli" / "brain")
    cand = root / conversation_id / ".system_generated" / "logs" / "transcript.jsonl"
    if cand.exists():
        return cand
    alt = root / conversation_id / ".system_generated" / "logs" / "transcript_full.jsonl"
    if alt.exists():
        return alt
    return None


def count_tkr_stats_rows(stats_file: Path) -> int:
    """Counts non-empty data rows in an isolated `TOKRIM_STATS_FILE` TSV."""
    if not stats_file.exists():
        return 0
    return sum(1 for line in stats_file.read_text(encoding="utf-8", errors="replace").splitlines() if line.strip())


def count_rtk_db_rows(db_path: Path) -> int:
    """Counts tracked command rows in an isolated `RTK_DB_PATH` SQLite database."""
    if not db_path.exists():
        return 0
    try:
        conn = sqlite3.connect(f"file:{db_path}?mode=ro", uri=True)
        try:
            cur = conn.execute("SELECT COUNT(*) FROM commands")
            row = cur.fetchone()
            return int(row[0]) if row else 0
        finally:
            conn.close()
    except sqlite3.Error:
        return 0


def apply_seeded_patch(worktree: Path, patch: dict[str, str]) -> None:
    """Applies a deterministic pre-task seeded bug inside an isolated worktree."""
    target = worktree / patch["file"]
    content = target.read_text(encoding="utf-8")
    needle = patch["find"]
    if needle not in content:
        raise RuntimeError(f"Seeded patch target not found in {patch['file']}")
    updated = content.replace(needle, patch["replace"], 1)
    target.write_text(updated, encoding="utf-8")


def list_worktree_modified_files(worktree: Path) -> list[str]:
    """Returns sorted relative paths modified or untracked in `worktree`."""
    res = subprocess.run(
        ["git", "-C", str(worktree), "status", "--porcelain"],
        capture_output=True,
        text=True,
        check=True,
    )
    files: list[str] = []
    for line in res.stdout.splitlines():
        if len(line) >= 4:
            path = line[3:].strip()
            if " -> " in path:
                path = path.split(" -> ", 1)[1].strip()
            files.append(path)
    return sorted(set(files))


def grade_trial(
    task: dict[str, Any],
    answer_text: str,
    worktree: Path,
    cargo_target_dir: Path | None = None,
) -> dict[str, Any]:
    """Objectively grades a single trial against regex facts, verify_cmd, and diff scope."""
    grader = task.get("grader") or {}
    req_regexes: list[str] = list(grader.get("required_regexes") or [])
    matched: list[str] = []
    missing: list[str] = []
    for pat in req_regexes:
        if re.search(pat, answer_text, re.IGNORECASE | re.MULTILINE):
            matched.append(pat)
        else:
            missing.append(pat)

    modified_files = list_worktree_modified_files(worktree)
    scope_ok = True
    scope_reason = ""

    if grader.get("require_clean_worktree") and modified_files:
        scope_ok = False
        scope_reason = f"unexpected edits: {modified_files}"

    allowed = grader.get("allowed_modified_files")
    if allowed is not None:
        disallowed = [f for f in modified_files if f not in allowed]
        if disallowed:
            scope_ok = False
            scope_reason = f"disallowed modified files: {disallowed}"

    required = grader.get("required_modified_files") or []
    missing_req_files = [f for f in required if f not in modified_files]
    if missing_req_files:
        scope_ok = False
        scope_reason = f"missing required edits: {missing_req_files}"

    verify_ok = True
    verify_note = ""
    verify_cmd = grader.get("verify_cmd")
    if verify_cmd:
        env = dict(os.environ)
        env["TOKRIM_BYPASS"] = "1"
        env["RTK_DISABLED"] = "1"
        if cargo_target_dir is not None:
            env["CARGO_TARGET_DIR"] = str(cargo_target_dir)
        proc = subprocess.run(
            verify_cmd,
            cwd=str(worktree),
            env=env,
            capture_output=True,
            text=True,
            timeout=180,
        )
        combined = proc.stdout + "\n" + proc.stderr
        stdout_pat = grader.get("verify_stdout_regex")
        if proc.returncode != 0:
            verify_ok = False
            verify_note = f"verify_cmd exited {proc.returncode}"
        elif stdout_pat and not re.search(stdout_pat, combined, re.IGNORECASE):
            verify_ok = False
            verify_note = f"verify_cmd output missing /{stdout_pat}/"

    passed = (len(missing) == 0) and scope_ok and verify_ok
    return {
        "passed": passed,
        "facts_passed": len(matched),
        "facts_total": len(req_regexes),
        "missing_facts": missing,
        "scope_ok": scope_ok,
        "scope_reason": scope_reason,
        "verify_ok": verify_ok,
        "verify_note": verify_note,
        "modified_files": modified_files,
    }


def _strip_rtk_exclude_commands(toml_text: str) -> str:
    """Replaces any `exclude_commands = [...]` entry in `rtk/config.toml` with `[]`."""
    return re.sub(
        r"(?ms)^(\s*exclude_commands\s*=\s*)\[[^\]]*\]",
        r"\1[]",
        toml_text,
    )


def _copy_dir_reflink(src: Path, dst: Path) -> None:
    """Fast copy of a directory using reflink when supported (instant on Btrfs/XFS)."""
    if dst.exists():
        shutil.rmtree(dst)
    res = subprocess.run(
        ["cp", "-a", "--reflink=auto", str(src), str(dst)],
        capture_output=True,
        text=True,
    )
    if res.returncode != 0:
        shutil.copytree(src, dst)


def create_isolated_clone(repo_path: Path, pinned_commit: str, clone_dir: Path) -> None:
    """Creates a fast isolated local clone at `pinned_commit` with private `.git/info/exclude`."""
    subprocess.run(
        ["git", "clone", "--shared", "--no-checkout", str(repo_path), str(clone_dir)],
        check=True,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
    )
    subprocess.run(
        ["git", "-C", str(clone_dir), "checkout", "--detach", "--quiet", pinned_commit],
        check=True,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
    )
    # Exclude `.agents/` privately inside this clone so `git status` is identical across all 3 arms.
    exclude_file = clone_dir / ".git" / "info" / "exclude"
    exclude_file.parent.mkdir(parents=True, exist_ok=True)
    existing = exclude_file.read_text(encoding="utf-8") if exclude_file.exists() else ""
    if ".agents/" not in existing:
        exclude_file.write_text(existing.rstrip() + "\n.agents/\n", encoding="utf-8")


def stage_workspace_plugin(
    *,
    arm: str,
    clone_dir: Path,
    tkr_bin: str,
    rtk_bin: str,
    tkr_template_dir: Path,
) -> str:
    """Installs ONLY `arm`'s stock Antigravity plugin into `<clone_dir>/.agents/plugins/`."""
    plugins_root = clone_dir / ".agents" / "plugins"
    if plugins_root.exists():
        shutil.rmtree(plugins_root)

    if arm == "raw":
        return ""

    if arm == "rtk":
        subprocess.run(
            [rtk_bin, "init", "--agent", "antigravity", "--auto-patch"],
            cwd=str(clone_dir),
            check=True,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            timeout=30,
        )
        rule_file = plugins_root / "rtk" / "rules" / "AGENTS.md"
        return rule_file.read_text(encoding="utf-8") if rule_file.exists() else ""

    if arm == "tkr":
        dst = plugins_root / "tokrim"
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copytree(tkr_template_dir, dst)
        rule_file = dst / "rules" / "AGENTS.md"
        return rule_file.read_text(encoding="utf-8") if rule_file.exists() else ""

    raise ValueError(f"Unknown arm: {arm}")


class AgyPluginIsolator:
    """Backs up and isolates global Antigravity skills, rules, plugins, and `rtk/config.toml`."""

    def __init__(self, tkr_bin: str, rtk_bin: str) -> None:
        self.tkr_bin = tkr_bin
        self.rtk_bin = rtk_bin
        self.home = Path.home()
        self.gemini_md = self.home / ".gemini" / "GEMINI.md"
        self.user_skills_dir = self.home / ".gemini" / "skills"
        self.config_skills_dir = self.home / ".gemini" / "config" / "skills"
        self.config_json = self.home / ".gemini" / "config" / "config.json"
        self.plugins_dir = self.home / ".gemini" / "config" / "plugins"
        self.rtk_cfg = self.home / ".config" / "rtk" / "config.toml"
        self.backup_dir: Path | None = None
        self.tkr_template_dir: Path | None = None
        self.plugin_rule_texts: dict[str, str] = {"raw": ""}
        self.rtk_exclusions_cleared: bool = False
        self._restored = False
        self._prev_sigterm: Any = None

    def __enter__(self) -> "AgyPluginIsolator":
        self.backup_dir = Path(tempfile.mkdtemp(prefix="tkr-agy-backup-"))
        if self.gemini_md.exists():
            shutil.copy2(self.gemini_md, self.backup_dir / "GEMINI.md")
        if self.config_json.exists():
            shutil.copy2(self.config_json, self.backup_dir / "config.json")
        if self.rtk_cfg.exists():
            shutil.copy2(self.rtk_cfg, self.backup_dir / "rtk_config.toml")
        for label, src in (
            ("user_skills", self.user_skills_dir),
            ("config_skills", self.config_skills_dir),
            ("tokrim", self.plugins_dir / "tokrim"),
            ("rtk", self.plugins_dir / "rtk"),
        ):
            if src.exists():
                shutil.copytree(src, self.backup_dir / label)

        # Build a clean default stock `tokrim` Antigravity plugin template (slim rules, NO --code-mode)
        # using a fake HOME so we can stage it into workspace clones for parallel runs.
        fake_home = self.backup_dir / "tkr_fake_home"
        (fake_home / ".gemini" / "config" / "plugins").mkdir(parents=True, exist_ok=True)
        env = dict(os.environ)
        env["HOME"] = str(fake_home)
        subprocess.run(
            [self.tkr_bin, "init", "--agy", "--hook", "--yes"],
            env=env,
            check=True,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            timeout=30,
        )
        self.tkr_template_dir = fake_home / ".gemini" / "config" / "plugins" / "tokrim"
        tkr_hooks_file = self.tkr_template_dir / "hooks.json"
        resolved_tkr = str(Path(self.tkr_bin).resolve())
        hooks_txt = tkr_hooks_file.read_text(encoding="utf-8")
        if resolved_tkr not in hooks_txt:
            raise RuntimeError(
                f"Staged hooks.json does not reference requested tkr binary {resolved_tkr}:\n{hooks_txt}"
            )

        # Clear personal global skills, global rules, and global tokrim/rtk plugins during the run.
        self._clear_global_interference()

        # Clear [hooks].exclude_commands in rtk/config.toml so rtk arm runs unhobbled.
        if self.rtk_cfg.exists():
            orig = self.rtk_cfg.read_text(encoding="utf-8", errors="replace")
            cleaned = _strip_rtk_exclude_commands(orig)
            if cleaned != orig:
                self.rtk_cfg.write_text(cleaned, encoding="utf-8")
                self.rtk_exclusions_cleared = True

        # Ensure SIGTERM also restores state cleanly.
        def _handle_sigterm(signum: int, frame: Any) -> None:
            self.restore()
            raise SystemExit(128 + signum)

        self._prev_sigterm = signal.signal(signal.SIGTERM, _handle_sigterm)
        return self

    def restore(self) -> None:
        if self._restored or self.backup_dir is None:
            return
        self._restored = True
        try:
            bak_md = self.backup_dir / "GEMINI.md"
            if bak_md.exists():
                self.gemini_md.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(bak_md, self.gemini_md)
            elif self.gemini_md.exists():
                self.gemini_md.unlink()

            bak_cfg = self.backup_dir / "config.json"
            if bak_cfg.exists():
                self.config_json.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(bak_cfg, self.config_json)

            bak_rtk_cfg = self.backup_dir / "rtk_config.toml"
            if bak_rtk_cfg.exists():
                self.rtk_cfg.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(bak_rtk_cfg, self.rtk_cfg)

            for label, dst in (
                ("user_skills", self.user_skills_dir),
                ("config_skills", self.config_skills_dir),
                ("tokrim", self.plugins_dir / "tokrim"),
                ("rtk", self.plugins_dir / "rtk"),
            ):
                if dst.exists():
                    shutil.rmtree(dst)
                bak = self.backup_dir / label
                if bak.exists():
                    shutil.copytree(bak, dst)
        finally:
            shutil.rmtree(self.backup_dir, ignore_errors=True)

    def __exit__(self, exc_type: Any, exc: Any, tb: Any) -> None:
        if self._prev_sigterm is not None:
            signal.signal(signal.SIGTERM, self._prev_sigterm)
        self.restore()

    def _clear_global_interference(self) -> None:
        """Removes personal skills, GEMINI.md, and global tokrim/rtk plugins during benchmark."""
        self.gemini_md.parent.mkdir(parents=True, exist_ok=True)
        self.gemini_md.write_text("", encoding="utf-8")
        for d in (
            self.user_skills_dir,
            self.config_skills_dir,
            self.plugins_dir / "tokrim",
            self.plugins_dir / "rtk",
        ):
            if d.exists():
                shutil.rmtree(d)
        self.user_skills_dir.mkdir(parents=True, exist_ok=True)
        self.config_skills_dir.mkdir(parents=True, exist_ok=True)

    def activate_arm(self, arm: str) -> str:
        """Switches global Antigravity config to exact stock state for sequential `arm` runs."""
        for name in ("tokrim", "rtk"):
            dst = self.plugins_dir / name
            if dst.exists():
                shutil.rmtree(dst)

        if arm == "raw":
            self.plugin_rule_texts["raw"] = ""
            return ""

        if arm == "rtk":
            subprocess.run(
                [self.rtk_bin, "init", "-g", "--agent", "antigravity", "--auto-patch"],
                check=True,
                stdin=subprocess.DEVNULL,
                capture_output=True,
                text=True,
                timeout=30,
            )
            rule_file = self.plugins_dir / "rtk" / "rules" / "AGENTS.md"
            text = rule_file.read_text(encoding="utf-8") if rule_file.exists() else ""
            self.plugin_rule_texts["rtk"] = text
            return text

        if arm == "tkr":
            assert self.tkr_template_dir is not None
            dst = self.plugins_dir / "tokrim"
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copytree(self.tkr_template_dir, dst)
            rule_file = dst / "rules" / "AGENTS.md"
            text = rule_file.read_text(encoding="utf-8") if rule_file.exists() else ""
            self.plugin_rule_texts["tkr"] = text
            return text

        raise ValueError(f"Unknown arm: {arm}")


def get_tool_version(cmd: list[str]) -> str:
    try:
        res = subprocess.run(cmd, capture_output=True, text=True, timeout=10)
        out = (res.stdout or res.stderr).strip().splitlines()
        return out[0].strip() if out else "unknown"
    except (OSError, subprocess.SubprocessError):
        return "missing"


def run_single_trial(
    *,
    task: dict[str, Any],
    arm: str,
    round_idx: int,
    model: str,
    effort: str,
    agy_bin: str,
    tkr_bin: str,
    rtk_bin: str,
    worktree: Path,
    cargo_target_dir: Path,
    trial_dir: Path,
    timeout_s: int,
) -> dict[str, Any]:
    """Executes one live `agy` trial in an isolated worktree and returns its JSON record."""
    trial_dir.mkdir(parents=True, exist_ok=True)
    stats_file = trial_dir / "tkr_stats.tsv"
    spill_dir = trial_dir / "tkr_spill"
    rtk_db = trial_dir / "rtk_history.db"
    spill_dir.mkdir(exist_ok=True)

    if task.get("seeded_patch"):
        apply_seeded_patch(worktree, task["seeded_patch"])

    env = dict(os.environ)
    env["CARGO_TARGET_DIR"] = str(cargo_target_dir)
    env["TOKRIM_STATS_FILE"] = str(stats_file)
    env["TOKRIM_SPILL_DIR"] = str(spill_dir)
    env["RTK_DB_PATH"] = str(rtk_db)
    env["RTK_HOOK_AUDIT"] = "1"
    if arm == "raw":
        env["TOKRIM_BYPASS"] = "1"
        env["RTK_DISABLED"] = "1"
    elif arm == "rtk":
        env["TOKRIM_BYPASS"] = "1"
        env.pop("RTK_DISABLED", None)
        rtk_dir = str(Path(rtk_bin).resolve().parent)
        env["PATH"] = f"{rtk_dir}:{env.get('PATH', '')}"
    elif arm == "tkr":
        env["RTK_DISABLED"] = "1"
        env.pop("TOKRIM_BYPASS", None)
        tkr_dir = str(Path(tkr_bin).resolve().parent)
        env["PATH"] = f"{tkr_dir}:{env.get('PATH', '')}"

    cmd = [
        agy_bin,
        "--model",
        model,
        "--no-server",
        "--dangerously-skip-permissions",
        "--disable-slash-commands",
        "--output-format",
        "json",
    ]
    if effort:
        cmd.extend(["--effort", effort])
    cmd.extend(["-p", task["prompt"]])

    t0 = time.monotonic()
    error_msg = ""
    stdout_text = ""
    stderr_text = ""
    exit_code = -1
    try:
        proc = subprocess.run(
            cmd,
            cwd=str(worktree),
            env=env,
            capture_output=True,
            text=True,
            timeout=timeout_s,
        )
        stdout_text = proc.stdout
        stderr_text = proc.stderr
        exit_code = proc.returncode
        if exit_code != 0:
            error_msg = f"agy exited {exit_code}: {(stderr_text or stdout_text).strip()[:240]}"
    except subprocess.TimeoutExpired:
        error_msg = f"timeout after {timeout_s}s"
    elapsed_s = round(time.monotonic() - t0, 3)

    cli_json = parse_agy_cli_json(stdout_text)
    conv_id = str(
        cli_json.get("conversation_id")
        or cli_json.get("session_id")
        or cli_json.get("conversationId")
        or ""
    )
    transcript_path = locate_agy_transcript(conv_id)
    tr = parse_agy_transcript(transcript_path) if transcript_path else parse_agy_transcript(Path("/nonexistent"))

    # Merge top-level CLI JSON usage if transcript lacked thinking_tokens or response text.
    usage = cli_json.get("usage") if isinstance(cli_json.get("usage"), dict) else {}
    thinking_tokens = tr["thinking_tokens"] or int(usage.get("thinking_tokens") or 0)
    output_tokens = tr["output_tokens"] or int(usage.get("output_tokens") or 0)
    input_tokens = tr["input_tokens"] or int(usage.get("input_tokens") or 0)
    cache_read_tokens = tr["cache_read_tokens"] or int(usage.get("cache_read_tokens") or 0)
    cache_write_tokens = tr["cache_write_tokens"] or int(usage.get("cache_write_tokens") or 0)

    # On Antigravity, output_tokens already includes thinking_tokens (thinking_tokens is the
    # reported thinking subset, so never add them twice when pricing output).
    billable_out = max(output_tokens, thinking_tokens)
    gem_usd, s56_usd = estimate_dual_usd(input_tokens, cache_read_tokens, billable_out)

    answer_text = str(cli_json.get("result") or cli_json.get("response") or tr["final_text"] or "")
    grade = (
        grade_trial(task, answer_text, worktree, cargo_target_dir=cargo_target_dir)
        if not error_msg
        else {
            "passed": False,
            "facts_passed": 0,
            "facts_total": len((task.get("grader") or {}).get("required_regexes") or []),
            "missing_facts": ["trial_error"],
            "scope_ok": False,
            "scope_reason": error_msg,
            "verify_ok": False,
            "verify_note": error_msg,
            "modified_files": [],
        }
    )

    tkr_stats_rows = count_tkr_stats_rows(stats_file)
    rtk_db_rows = count_rtk_db_rows(rtk_db)

    return {
        "timestamp_utc": dt.datetime.now(dt.timezone.utc).isoformat(timespec="seconds"),
        "task_id": task["id"],
        "bucket": task["bucket"],
        "overlap": bool(task.get("overlap", True)),
        "round": round_idx,
        "arm": arm,
        "ok": error_msg == "",
        "error": error_msg,
        "conversation_id": conv_id,
        "wall_time_s": elapsed_s,
        "turns": tr["turns"],
        "turn1_input_tokens": tr["turn1_input_tokens"],
        "input_tokens": input_tokens,
        "post_tool_fresh_input": tr["post_tool_fresh_input"],
        "cache_read_tokens": cache_read_tokens,
        "cache_write_tokens": cache_write_tokens,
        "output_tokens": output_tokens,
        "thinking_tokens": thinking_tokens,
        "gem_usd": round(gem_usd, 6),
        "sonnet56_usd": round(s56_usd, 6),
        "shell_calls": tr["shell_calls"],
        "builtin_file_calls": tr["builtin_file_calls"],
        "truncations": tr["truncations"],
        "hook_fires": tr["hook_fires"],
        "post_hook_compactions": tr["post_hook_compactions"],
        "tkr_stats_rows": tkr_stats_rows,
        "rtk_db_rows": rtk_db_rows,
        "recalls": tr["recalls"],
        "cmd_errors": tr["cmd_errors"],
        "hook_cmd_errors": tr["hook_cmd_errors"],
        "passed": grade["passed"],
        "facts_passed": grade["facts_passed"],
        "facts_total": grade["facts_total"],
        "missing_facts": grade["missing_facts"],
        "scope_ok": grade["scope_ok"],
        "scope_reason": grade["scope_reason"],
        "verify_ok": grade["verify_ok"],
        "verify_note": grade["verify_note"],
    }


def load_existing_trials(jsonl_path: Path) -> list[dict[str, Any]]:
    if not jsonl_path.exists():
        return []
    rows: list[dict[str, Any]] = []
    for line in jsonl_path.read_text(encoding="utf-8").splitlines():
        if line.strip():
            rows.append(json.loads(line))
    return rows


def aggregate_results(
    tasks: list[dict[str, Any]],
    trials: list[dict[str, Any]],
    arms: list[str],
    runs_per_task: int,
) -> dict[str, Any]:
    """Computes clean task medians, bucket rollups, baseline noise, and exact Wilcoxon stats."""
    by_task_arm: dict[tuple[str, str], list[dict[str, Any]]] = {}
    excluded: list[dict[str, Any]] = []
    for tr in trials:
        if not tr.get("ok"):
            excluded.append(tr)
            continue
        by_task_arm.setdefault((tr["task_id"], tr["arm"]), []).append(tr)

    clean_tasks: list[dict[str, Any]] = []
    for t in tasks:
        tid = t["id"]
        if all(len(by_task_arm.get((tid, a), [])) >= runs_per_task for a in arms):
            per_arm: dict[str, dict[str, Any]] = {}
            for a in arms:
                rs = sorted(by_task_arm[(tid, a)], key=lambda r: r["round"])[:runs_per_task]
                per_arm[a] = {
                    "turns_med": stats_math.median([float(r["turns"]) for r in rs]),
                    "turn1_in_med": stats_math.median([float(r["turn1_input_tokens"]) for r in rs]),
                    "input_med": stats_math.median([float(r["input_tokens"]) for r in rs]),
                    "post_tool_in_med": stats_math.median([float(r["post_tool_fresh_input"]) for r in rs]),
                    "cache_read_med": stats_math.median([float(r["cache_read_tokens"]) for r in rs]),
                    "output_med": stats_math.median([float(r["output_tokens"]) for r in rs]),
                    "thinking_med": stats_math.median([float(r["thinking_tokens"]) for r in rs]),
                    "gem_usd_med": stats_math.median([float(r["gem_usd"]) for r in rs]),
                    "s56_usd_med": stats_math.median([float(r["sonnet56_usd"]) for r in rs]),
                    "time_med": stats_math.median([float(r["wall_time_s"]) for r in rs]),
                    "truncs_sum": sum(int(r["truncations"]) for r in rs),
                    "hooks_med": stats_math.median([float(r["hook_fires"]) for r in rs]),
                    "recalls_sum": sum(int(r["recalls"]) for r in rs),
                    "cmd_errors_sum": sum(int(r["cmd_errors"]) for r in rs),
                    "hook_cmd_errors_sum": sum(int(r["hook_cmd_errors"]) for r in rs),
                    "pass_count": sum(1 for r in rs if r["passed"]),
                    "run_count": len(rs),
                    "passed_majority": sum(1 for r in rs if r["passed"]) > (len(rs) / 2.0),
                    "rounds": rs,
                }
            clean_tasks.append({"task": t, "arms": per_arm})

    def _scope_subset(predicate: Any) -> list[dict[str, Any]]:
        return [ct for ct in clean_tasks if predicate(ct["task"])]

    def _pairwise(scope_name: str, subset: list[dict[str, Any]], a_treat: str, a_base: str) -> dict[str, Any]:
        if a_treat not in arms or a_base not in arms or not subset:
            return {}
        base_gem = [ct["arms"][a_base]["gem_usd_med"] for ct in subset]
        treat_gem = [ct["arms"][a_treat]["gem_usd_med"] for ct in subset]
        base_s56 = [ct["arms"][a_base]["s56_usd_med"] for ct in subset]
        treat_s56 = [ct["arms"][a_treat]["s56_usd_med"] for ct in subset]
        base_pt = [ct["arms"][a_base]["post_tool_in_med"] for ct in subset]
        treat_pt = [ct["arms"][a_treat]["post_tool_in_med"] for ct in subset]

        diffs_gem = [t - b for t, b in zip(treat_gem, base_gem)]
        hl_gem = stats_math.hodges_lehmann_paired(treat_gem, base_gem)
        ci_lo, ci_hi = stats_math.bootstrap_median_ci(diffs_gem)
        w_gem, n_gem, p_gem = stats_math.wilcoxon_signed_rank(base_gem, treat_gem, exact=True)
        _, _, p_s56 = stats_math.wilcoxon_signed_rank(base_s56, treat_s56, exact=True)
        _, _, p_pt = stats_math.wilcoxon_signed_rank(base_pt, treat_pt, exact=True)

        cost_wins = sum(1 for d in diffs_gem if d < -1e-9)
        cost_losses = sum(1 for d in diffs_gem if d > 1e-9)
        cost_ties = len(diffs_gem) - cost_wins - cost_losses

        q_wins = sum(
            1
            for ct in subset
            if ct["arms"][a_treat]["pass_count"] > ct["arms"][a_base]["pass_count"]
        )
        q_losses = sum(
            1
            for ct in subset
            if ct["arms"][a_treat]["pass_count"] < ct["arms"][a_base]["pass_count"]
        )
        q_p = stats_math.exact_sign_test(q_wins, q_losses)

        sum_base_gem = sum(base_gem)
        sum_treat_gem = sum(treat_gem)
        pct_gem = ((sum_treat_gem - sum_base_gem) / sum_base_gem * 100.0) if sum_base_gem > 0 else 0.0
        return {
            "comparison": f"{a_treat} vs {a_base}",
            "scope": scope_name,
            "n": len(subset),
            "sum_base_gem": sum_base_gem,
            "sum_treat_gem": sum_treat_gem,
            "pct_gem": pct_gem,
            "hl_shift_gem": hl_gem,
            "boot_ci_low": ci_lo,
            "boot_ci_high": ci_hi,
            "wilcoxon_w": w_gem,
            "wilcoxon_n": n_gem,
            "p_gem": p_gem,
            "p_s56": p_s56,
            "p_post_tool": p_pt,
            "cost_wins": cost_wins,
            "cost_losses": cost_losses,
            "cost_ties": cost_ties,
            "quality_wins": q_wins,
            "quality_losses": q_losses,
            "quality_sign_p": q_p,
        }

    # Baseline run-to-run spread on `raw` (calibrated noise band)
    baseline_noise: dict[str, float] = {}
    if "raw" in arms:
        for label, pred in (
            ("overall", lambda _: True),
            ("shell_heavy", lambda t: t["bucket"] == "shell_heavy"),
            ("mixed_coding", lambda t: t["bucket"] == "mixed_coding"),
        ):
            sub = _scope_subset(pred)
            round_totals = [
                sum(ct["arms"]["raw"]["rounds"][r]["gem_usd"] for ct in sub)
                for r in range(runs_per_task)
            ] if sub else []
            baseline_noise[label] = stats_math.baseline_spread_pct(round_totals)

    scopes = [
        ("Overall", lambda _: True),
        ("Shell-Heavy", lambda t: t["bucket"] == "shell_heavy"),
        ("Shell-Heavy (Overlap-Only)", lambda t: t["bucket"] == "shell_heavy" and bool(t.get("overlap", True))),
        ("Mixed Coding", lambda t: t["bucket"] == "mixed_coding"),
    ]
    pairwise: list[dict[str, Any]] = []
    for treat, base in (("tkr", "raw"), ("rtk", "raw"), ("tkr", "rtk")):
        if treat in arms and base in arms:
            for scope_name, pred in scopes:
                row = _pairwise(scope_name, _scope_subset(pred), treat, base)
                if row:
                    pairwise.append(row)

    return {
        "clean_tasks": clean_tasks,
        "excluded_trials": excluded,
        "baseline_noise_pct": baseline_noise,
        "pairwise": pairwise,
    }


def _fmt_pct(val: float, base: float) -> str:
    if base <= 0:
        return "0.0%"
    d = (val - base) / base * 100.0
    sign = "+" if d > 0 else ""
    return f"{sign}{d:.1f}%"


def _clean_ver(tool: str, raw_ver: str) -> str:
    """Strips a leading `<tool> ` prefix so `tkr --version` ('tkr 1.39.1') does not render as 'tkr tkr 1.39.1'."""
    v = raw_ver.strip()
    prefix = f"{tool} "
    if v.lower().startswith(prefix.lower()):
        return v[len(prefix):].strip()
    return v


def render_markdown_report(meta: dict[str, Any], agg: dict[str, Any]) -> str:
    """Renders the canonical Markdown benchmark report matching SKILL.md."""
    arms: list[str] = meta["arms"]
    clean = agg["clean_tasks"]
    noise = agg["baseline_noise_pct"]
    versions = meta.get("versions") or {}
    rtk_ver = _clean_ver("rtk", versions.get("rtk", ""))
    tkr_ver = _clean_ver("tkr", versions.get("tkr", ""))
    agy_ver = _clean_ver("agy", versions.get("agy", "agy"))
    lines: list[str] = []

    arm_labels = {
        "raw": "`raw`",
        "rtk": f"`rtk {rtk_ver}`".strip(),
        "tkr": f"**`tkr {tkr_ver}`**".strip(),
    }
    clean_vers = {"rtk": rtk_ver, "tkr": tkr_ver}
    title_arms = " vs ".join(
        f"`{a}`" if a == "raw" else f"`{a} {clean_vers.get(a, '')}`".strip() for a in arms
    )
    lines.append(f"# Canonical Paired Benchmark: {title_arms} ({meta['host_label']} / {meta['model']})")
    lines.append("")
    lines.append(f"**Date:** {meta['date_utc']}  ")
    lines.append(f"**Target Repository:** `{meta['repo_name']}` @ `{meta['short_commit']}` (independent production codebase)  ")
    lines.append(
        f"**Environment:** {meta['os_arch']} | `agy {agy_ver}` | `{meta['model']}` "
        f"(effort: `{meta.get('effort') or 'default'}`) | `rtk {rtk_ver or 'n/a'}` | `tkr {tkr_ver or 'n/a'}`  "
    )
    lines.append(
        f"**Pre-Registered Suite:** [`{meta['tasks_rel']}`](../../{meta['tasks_rel']}) "
        f"(`n = {len(clean)}` clean tasks, `k = {meta['runs']}`, Latin-square arm order)  "
    )
    lines.append("**Methodology:** [`.agents/skills/agent-benchmark/SKILL.md`](../../.agents/skills/agent-benchmark/SKILL.md)  ")
    if meta.get("log_filename"):
        lines.append(f"**Execution Log:** [`{meta['log_filename']}`](./{meta['log_filename']})  ")
    if meta.get("jsonl_rel"):
        lines.append(f"**Raw Dataset:** [`{meta['jsonl_rel']}`](../../{meta['jsonl_rel']})")
    lines.append("")
    lines.append("---")
    lines.append("")
    lines.append("## Isolation & Baseline Noise")
    lines.append("")
    for a in arms:
        t1_meds = [ct["arms"][a]["turn1_in_med"] for ct in clean]
        t1_med = int(round(stats_math.median(t1_meds))) if t1_meds else 0
        lines.append(f"- **`{a}`:** median Turn-1 uncached input `{t1_med:,}` tok")
    if noise:
        lines.append(
            f"- **Baseline `raw` run-to-run spread (`k={meta['runs']}`):** "
            f"Shell-Heavy `{noise.get('shell_heavy', 0.0):.1f}%` | "
            f"Mixed Coding `{noise.get('mixed_coding', 0.0):.1f}%` | "
            f"Overall `{noise.get('overall', 0.0):.1f}%`"
        )
    lines.append("")
    lines.append("## Paired Live Session Results")
    lines.append("")
    lines.append("### Summary (Sum of Per-Task Medians)")
    lines.append("")
    lines.append(
        "| Mode | Clean Tasks | Turns | Uncached In | Post-Tool Fresh In | Cache Read | Output (Think) | Est. USD (Gem / S5.6) | Wall Time | Truncs | Hook Fires | Recalls | Cmd Errors | Pass |"
    )
    lines.append(
        "| :--- | ---: | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | ---: | :---: |"
    )

    raw_totals: dict[str, float] = {}
    for a in arms:
        turns = sum(ct["arms"][a]["turns_med"] for ct in clean)
        unc = sum(ct["arms"][a]["input_med"] for ct in clean)
        pt = sum(ct["arms"][a]["post_tool_in_med"] for ct in clean)
        cr = sum(ct["arms"][a]["cache_read_med"] for ct in clean)
        out = sum(ct["arms"][a]["output_med"] for ct in clean)
        thk = sum(ct["arms"][a]["thinking_med"] for ct in clean)
        gem = sum(ct["arms"][a]["gem_usd_med"] for ct in clean)
        s56 = sum(ct["arms"][a]["s56_usd_med"] for ct in clean)
        wt = sum(ct["arms"][a]["time_med"] for ct in clean)
        truncs = sum(ct["arms"][a]["truncs_sum"] for ct in clean)
        hooks = sum(ct["arms"][a]["hooks_med"] for ct in clean)
        recalls = sum(ct["arms"][a]["recalls_sum"] for ct in clean)
        cerrs = sum(ct["arms"][a]["cmd_errors_sum"] for ct in clean)
        p_ok = sum(ct["arms"][a]["pass_count"] for ct in clean)
        p_tot = sum(ct["arms"][a]["run_count"] for ct in clean)
        if a == "raw":
            raw_totals = {"pt": pt, "gem": gem, "s56": s56}
        pt_s = f"{int(round(pt)):,}" if a == "raw" else f"{int(round(pt)):,} ({_fmt_pct(pt, raw_totals.get('pt', 0))})"
        usd_s = (
            f"${gem:.4f} / ${s56:.4f}"
            if a == "raw"
            else f"${gem:.4f} ({_fmt_pct(gem, raw_totals.get('gem', 0))}) / ${s56:.4f} ({_fmt_pct(s56, raw_totals.get('s56', 0))})"
        )
        lines.append(
            f"| {arm_labels.get(a, a)} | {len(clean)} | {turns:.1f} | {int(round(unc)):,} | {pt_s} | "
            f"{int(round(cr)):,} | {int(round(out)):,} ({int(round(thk)):,}) | {usd_s} | "
            f"{wt:.1f}s | {truncs} | {hooks:.1f} | {recalls} | {cerrs} | {p_ok}/{p_tot} |"
        )

    lines.append("")
    lines.append("### Pairwise Non-Parametric Tests (Exact Wilcoxon Signed-Rank)")
    lines.append("")
    lines.append(
        "| Comparison | Scope | Gem USD Δ% | HL Shift (95% Boot CI) | Exact Wilcoxon `p` | S5.6 `p` | Post-Tool `p` | Cost W/L/T | Quality Sign `p` |"
    )
    lines.append(
        "| :--- | :--- | ---: | :---: | ---: | ---: | ---: | :---: | ---: |"
    )
    for row in agg["pairwise"]:
        sign = "+" if row["pct_gem"] > 0 else ""
        lines.append(
            f"| `{row['comparison']}` | {row['scope']} (`n={row['n']}`) | {sign}{row['pct_gem']:.1f}% | "
            f"${row['hl_shift_gem']:+.4f} ([${row['boot_ci_low']:+.4f}, ${row['boot_ci_high']:+.4f}]) | "
            f"{row['p_gem']:.4f} | {row['p_s56']:.4f} | {row['p_post_tool']:.4f} | "
            f"{row['cost_wins']}/{row['cost_losses']}/{row['cost_ties']} | {row['quality_sign_p']:.4f} |"
        )

    lines.append("")
    lines.append("### Breakdown by Workload Bucket (Sum of Task Medians)")
    lines.append("")
    lines.append(
        "| Bucket | Tasks | Mode | Post-Tool Fresh In (Δ%) | Est. USD Gem / S5.6 (Δ%) | Turns | Wall Time | Truncs | Recalls | Pass |"
    )
    lines.append(
        "| :--- | ---: | :--- | ---: | :---: | ---: | ---: | ---: | ---: | :---: |"
    )
    bucket_defs = [
        ("Shell-Heavy", lambda t: t["bucket"] == "shell_heavy"),
        ("Shell-Heavy (Overlap-Only)", lambda t: t["bucket"] == "shell_heavy" and bool(t.get("overlap", True))),
        ("Mixed Coding", lambda t: t["bucket"] == "mixed_coding"),
    ]
    for bname, pred in bucket_defs:
        sub = [ct for ct in clean if pred(ct["task"])]
        if not sub:
            continue
        b_raw: dict[str, float] = {}
        for a in arms:
            pt = sum(ct["arms"][a]["post_tool_in_med"] for ct in sub)
            gem = sum(ct["arms"][a]["gem_usd_med"] for ct in sub)
            s56 = sum(ct["arms"][a]["s56_usd_med"] for ct in sub)
            turns = sum(ct["arms"][a]["turns_med"] for ct in sub)
            wt = sum(ct["arms"][a]["time_med"] for ct in sub)
            truncs = sum(ct["arms"][a]["truncs_sum"] for ct in sub)
            recalls = sum(ct["arms"][a]["recalls_sum"] for ct in sub)
            p_ok = sum(ct["arms"][a]["pass_count"] for ct in sub)
            p_tot = sum(ct["arms"][a]["run_count"] for ct in sub)
            if a == "raw":
                b_raw = {"pt": pt, "gem": gem, "s56": s56}
            pt_s = f"{int(round(pt)):,}" if a == "raw" else f"{int(round(pt)):,} ({_fmt_pct(pt, b_raw.get('pt', 0))})"
            usd_s = (
                f"${gem:.4f} / ${s56:.4f}"
                if a == "raw"
                else f"${gem:.4f} ({_fmt_pct(gem, b_raw.get('gem', 0))}) / ${s56:.4f} ({_fmt_pct(s56, b_raw.get('s56', 0))})"
            )
            lines.append(
                f"| {bname} | {len(sub)} | `{a}` | {pt_s} | {usd_s} | {turns:.1f} | {wt:.1f}s | {truncs} | {recalls} | {p_ok}/{p_tot} |"
            )

    lines.append("")
    lines.append("### Per-Task Results (Median of Rounds)")
    lines.append("")
    lines.append(
        "| Task | Bucket | Overlap | Mode | Turns | Post-Tool In | Cache Read | Output (Think) | Est. USD (Gem / S5.6) | Time | Truncs | Hooks | Recalls | Cmd Errs | Pass |"
    )
    lines.append(
        "| :--- | :--- | :---: | :--- | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | ---: | :---: |"
    )
    for ct in clean:
        t = ct["task"]
        ov = "yes" if t.get("overlap", True) else "no"
        for a in arms:
            m = ct["arms"][a]
            lines.append(
                f"| `{t['id']}` | {t['bucket']} | {ov} | `{a}` | {m['turns_med']:.1f} | "
                f"{int(round(m['post_tool_in_med'])):,} | {int(round(m['cache_read_med'])):,} | "
                f"{int(round(m['output_med'])):,} ({int(round(m['thinking_med'])):,}) | "
                f"${m['gem_usd_med']:.4f} / ${m['s56_usd_med']:.4f} | {m['time_med']:.1f}s | "
                f"{m['truncs_sum']} | {m['hooks_med']:.1f} | {m['recalls_sum']} | "
                f"{m['cmd_errors_sum']} | {m['pass_count']}/{m['run_count']} |"
            )

    lines.append("")
    lines.append("## Excluded / Errored / Capped Trials")
    lines.append("")
    if not agg["excluded_trials"]:
        lines.append("- None.")
    else:
        for ex in agg["excluded_trials"]:
            lines.append(
                f"- `{ex['task_id']}` (round {ex['round']}, `{ex['arm']}`): {ex.get('error', 'unknown error')}"
            )

    lines.append("")
    lines.append("## Appendix A: Exact Plugin Rules Loaded Per Arm")
    lines.append("")
    rule_texts = meta.get("plugin_rule_texts") or {}
    for a in arms:
        txt = (rule_texts.get(a) or "").strip()
        lines.append(f"### `{a}`")
        if not txt:
            lines.append("- *(none)*")
        else:
            lines.append("```markdown")
            lines.append(txt)
            lines.append("```")
        lines.append("")

    return "\n".join(lines) + "\n"


def render_execution_log(meta: dict[str, Any], trials: list[dict[str, Any]]) -> str:
    """Renders chronological per-trial execution log."""
    lines = [
        f"# Chronological Benchmark Log: {meta['host_label']} / {meta['model']}",
        "",
        f"- **Date:** {meta['date_utc']}",
        f"- **Repo:** `{meta['repo_name']}` @ `{meta['pinned_commit']}`",
        f"- **Arms:** {', '.join(meta['arms'])} (`k={meta['runs']}`, Latin-square order)",
        f"- **Trials Logged:** {len(trials)}",
        "",
        "| Task | Round | Arm | OK | Turns | Input | Post-Tool In | Cache Read | Output (Think) | Gem USD | Hooks | TKR/RTK Rows | Truncs | Recalls | Cmd Errs | Pass | Time | Conv ID |",
        "| :--- | :---: | :---: | :---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | :---: | ---: | :--- |",
    ]
    for r in trials:
        rows_s = f"{r['tkr_stats_rows']}/{r['rtk_db_rows']}"
        cid = (r.get("conversation_id") or "")[:8]
        lines.append(
            f"| `{r['task_id']}` | {r['round']} | `{r['arm']}` | {'yes' if r['ok'] else 'no'} | "
            f"{r['turns']} | {r['input_tokens']:,} | {r['post_tool_fresh_input']:,} | "
            f"{r['cache_read_tokens']:,} | {r['output_tokens']:,} ({r['thinking_tokens']:,}) | "
            f"${r['gem_usd']:.4f} | {r['hook_fires']} | {rows_s} | {r['truncations']} | "
            f"{r['recalls']} | {r['cmd_errors']} | {'PASS' if r['passed'] else 'FAIL'} | "
            f"{r['wall_time_s']:.1f}s | `{cid}` |"
        )
    return "\n".join(lines) + "\n"


def run_preflight(
    suite: dict[str, Any],
    repo_path: Path,
    arms: list[str],
    agy_bin: str,
    tkr_bin: str,
    rtk_bin: str,
    warmup: bool,
) -> int:
    """Runs zero-cost Step-1 preflight: versions, pinned SHA, worktree, and plugin staging."""
    pinned = suite["target_repo"]["pinned_commit"]
    head = subprocess.run(
        ["git", "-C", str(repo_path), "rev-parse", "HEAD"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()
    if head != pinned:
        print(f"ERROR: repo HEAD {head} != pinned_commit {pinned}", file=sys.stderr)
        return 1

    print(f"[ok] Repo {suite['target_repo']['name']} pinned at {head[:8]}")
    print(f"[ok] agy: {get_tool_version([agy_bin, '--version'])}")
    print(f"[ok] tkr: {get_tool_version([tkr_bin, '--version'])}")
    print(f"[ok] rtk: {get_tool_version([rtk_bin, '--version'])}")
    print(f"[ok] Tasks: {len(suite['tasks'])} ({sum(1 for t in suite['tasks'] if t['bucket']=='shell_heavy')} shell_heavy, {sum(1 for t in suite['tasks'] if t['bucket']=='mixed_coding')} mixed_coding)")

    # Verify clean detached worktree + seeded patch round-trip + plugin staging/restoration.
    tmp_root = Path(tempfile.mkdtemp(prefix="tkr-canon-preflight-"))
    wt = tmp_root / "wt"
    target_dir = tmp_root / "cargo-target"
    try:
        subprocess.run(
            ["git", "-C", str(repo_path), "worktree", "add", "--detach", str(wt), pinned],
            check=True,
            capture_output=True,
            text=True,
        )
        print(f"[ok] Detached worktree created cleanly at {wt}")
        for task in suite["tasks"]:
            if task.get("seeded_patch"):
                apply_seeded_patch(wt, task["seeded_patch"])
                subprocess.run(["git", "-C", str(wt), "checkout", "--", "."], check=True)
                print(f"[ok] Seeded patch verified for {task['id']}")

        if warmup and suite["target_repo"].get("warmup_cmd"):
            env = dict(os.environ)
            env["CARGO_TARGET_DIR"] = str(target_dir)
            subprocess.run(suite["target_repo"]["warmup_cmd"], cwd=str(wt), env=env, check=True)
            print("[ok] Cargo warm-up succeeded")

        with AgyPluginIsolator(tkr_bin, rtk_bin) as iso:
            for arm in arms:
                rule_txt = iso.activate_arm(arm)
                extra = ""
                if arm == "rtk":
                    payload = json.dumps(
                        {"toolCall": {"name": "run_command", "args": {"CommandLine": "git status"}}}
                    )
                    rw = subprocess.run(
                        [rtk_bin, "hook", "antigravity"],
                        input=payload,
                        capture_output=True,
                        text=True,
                    )
                    if rw.returncode != 0 or "rtk git status" not in rw.stdout:
                        print(f"ERROR: rtk antigravity hook check failed: rc={rw.returncode} out={rw.stdout!r}", file=sys.stderr)
                        return 1
                    extra = " | verified `rtk hook antigravity`"
                    if iso.rtk_exclusions_cleared:
                        extra += " (temporarily cleared exclude_commands; restored on exit)"
                elif arm == "tkr":
                    payload = json.dumps(
                        {"toolCall": {"name": "run_command", "args": {"CommandLine": "git log -n 20"}}}
                    )
                    rw = subprocess.run(
                        [tkr_bin, "hook", "antigravity"],
                        input=payload,
                        capture_output=True,
                        text=True,
                    )
                    if rw.returncode != 0 or "tkr" not in rw.stdout:
                        print(f"ERROR: tkr antigravity hook check failed: rc={rw.returncode} out={rw.stdout!r}", file=sys.stderr)
                        return 1
                    extra = " | verified `tkr hook antigravity`"
                print(f"[ok] Staged arm '{arm}' (plugin rules: {len(rule_txt)} bytes){extra}")
        print("[ok] Restored original global Antigravity plugins, GEMINI.md, and rtk/config.toml")
    finally:
        subprocess.run(
            ["git", "-C", str(repo_path), "worktree", "remove", "--force", str(wt)],
            capture_output=True,
            text=True,
        )
        shutil.rmtree(tmp_root, ignore_errors=True)
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Canonical 3-arm live harness benchmark runner")
    parser.add_argument("--tasks", default=str(BENCH_DIR / "tasks_rtk.json"))
    parser.add_argument("--repo", default="")
    parser.add_argument("--arms", default="raw,rtk,tkr")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--model", default="gemini-4-neon-high")
    parser.add_argument("--effort", default="")
    parser.add_argument("--task", action="append", default=[], help="Filter to specific task ID(s)")
    parser.add_argument("--agy-bin", default=shutil.which("agy") or "agy")
    parser.add_argument("--tkr-bin", default=shutil.which("tkr") or str(REPO_ROOT / "target/release/tkr"))
    parser.add_argument("--rtk-bin", default=shutil.which("rtk") or "rtk")
    parser.add_argument("--timeout", type=int, default=240)
    parser.add_argument("--out-dir", default="")
    parser.add_argument("--report-prefix", default="")
    parser.add_argument("--resume", action="store_true")
    parser.add_argument("--parallel-arms", action="store_true", help="Run all selected arms simultaneously using isolated workspace clones and workspace plugins")
    parser.add_argument("--preflight-only", action="store_true")
    parser.add_argument("--preflight-warmup", action="store_true")
    parser.add_argument("--step1-only", action="store_true", help="Run only first task x k=1 across all arms")
    args = parser.parse_args(argv)

    tasks_path = Path(args.tasks).resolve()
    suite = json.loads(tasks_path.read_text(encoding="utf-8"))
    repo_path = Path(args.repo or suite["target_repo"]["default_path"]).resolve()
    arms = [a.strip() for a in args.arms.split(",") if a.strip()]
    for a in arms:
        if a not in ALL_ARMS:
            parser.error(f"Unsupported arm '{a}' (expected subset of {ALL_ARMS})")

    if args.preflight_only:
        return run_preflight(
            suite,
            repo_path,
            arms,
            args.agy_bin,
            args.tkr_bin,
            args.rtk_bin,
            warmup=args.preflight_warmup,
        )

    selected_tasks = list(suite["tasks"])
    if args.task:
        wanted = set(args.task)
        selected_tasks = [t for t in selected_tasks if t["id"] in wanted]
    runs_per_task = 1 if args.step1_only else args.runs
    if args.step1_only and selected_tasks:
        selected_tasks = selected_tasks[:1]

    run_slug = re.sub(r"[^a-zA-Z0-9_-]+", "_", f"agy_{args.model}_{suite['suite_id']}").upper()
    out_dir = Path(args.out_dir) if args.out_dir else (BENCH_DIR / "results" / "live" / run_slug)
    out_dir.mkdir(parents=True, exist_ok=True)
    jsonl_path = out_dir / "trials.jsonl"

    existing = load_existing_trials(jsonl_path) if args.resume else []
    done_keys = {(r["task_id"], r["round"], r["arm"]) for r in existing if r.get("ok")}
    trials = list(existing)

    pinned = suite["target_repo"]["pinned_commit"]
    bench_tmp = Path(tempfile.mkdtemp(prefix="tkr-canon-live-"))
    master_target_dir = bench_tmp / "cargo-target-master"
    arm_target_dirs = {a: bench_tmp / f"cargo-target-{a}" for a in arms}
    write_lock = threading.Lock()

    try:
        # Pre-warm Cargo target cache once before Trial 1, then reflink-copy per arm
        # so parallel arms never block on Cargo's build directory file lock.
        warmup_cmds = list(suite["target_repo"].get("warmup_cmds") or [])
        if not warmup_cmds and suite["target_repo"].get("warmup_cmd"):
            warmup_cmds = [suite["target_repo"]["warmup_cmd"]]
        if warmup_cmds:
            warm_dir = bench_tmp / "warm-clone"
            create_isolated_clone(repo_path, pinned, warm_dir)
            try:
                env = dict(os.environ)
                env["CARGO_TARGET_DIR"] = str(master_target_dir)
                for wcmd in warmup_cmds:
                    print(f"Pre-warming build cache: {' '.join(wcmd)}", flush=True)
                    subprocess.run(
                        wcmd,
                        cwd=str(warm_dir),
                        env=env,
                        stdin=subprocess.DEVNULL,
                        check=True,
                    )
            finally:
                shutil.rmtree(warm_dir, ignore_errors=True)
            for a in arms:
                _copy_dir_reflink(master_target_dir, arm_target_dirs[a])
        else:
            for a in arms:
                arm_target_dirs[a].mkdir(parents=True, exist_ok=True)

        with AgyPluginIsolator(args.tkr_bin, args.rtk_bin) as iso:
            assert iso.tkr_template_dir is not None

            def _exec_trial(task: dict[str, Any], round_idx: int, arm: str, workspace_scoped: bool) -> dict[str, Any]:
                clone_dir = bench_tmp / f"wt_{task['id']}_r{round_idx}_{arm}"
                trial_dir = bench_tmp / f"trial_{task['id']}_r{round_idx}_{arm}"
                create_isolated_clone(repo_path, pinned, clone_dir)
                try:
                    if workspace_scoped:
                        rule_txt = stage_workspace_plugin(
                            arm=arm,
                            clone_dir=clone_dir,
                            tkr_bin=args.tkr_bin,
                            rtk_bin=args.rtk_bin,
                            tkr_template_dir=iso.tkr_template_dir,
                        )
                        with write_lock:
                            iso.plugin_rule_texts[arm] = rule_txt
                    print(f"[run] {task['id']} r{round_idx}/{runs_per_task} arm={arm} ...", flush=True)
                    rec = run_single_trial(
                        task=task,
                        arm=arm,
                        round_idx=round_idx,
                        model=args.model,
                        effort=args.effort,
                        agy_bin=args.agy_bin,
                        tkr_bin=args.tkr_bin,
                        rtk_bin=args.rtk_bin,
                        worktree=clone_dir,
                        cargo_target_dir=arm_target_dirs[arm],
                        trial_dir=trial_dir,
                        timeout_s=args.timeout,
                    )
                    with write_lock:
                        trials.append(rec)
                        with jsonl_path.open("a", encoding="utf-8") as fh:
                            fh.write(json.dumps(rec) + "\n")
                        print(
                            f"  -> [{task['id']} r{round_idx} {arm}] ok={rec['ok']} pass={rec['passed']} "
                            f"turns={rec['turns']} pt_in={rec['post_tool_fresh_input']} "
                            f"gem=${rec['gem_usd']:.4f} hooks={rec['hook_fires']} "
                            f"rows={rec['tkr_stats_rows']}/{rec['rtk_db_rows']} "
                            f"trunc={rec['truncations']} t={rec['wall_time_s']:.1f}s",
                            flush=True,
                        )
                    return rec
                finally:
                    shutil.rmtree(clone_dir, ignore_errors=True)

            for round_idx in range(1, runs_per_task + 1):
                arm_order = latin_square_arm_order(arms, round_idx)
                for task in selected_tasks:
                    pending_arms = [
                        arm for arm in arm_order if (task["id"], round_idx, arm) not in done_keys
                    ]
                    if not pending_arms:
                        print(f"[skip] {task['id']} r{round_idx} (all arms already completed)", flush=True)
                        continue
                    if args.parallel_arms and len(pending_arms) > 1:
                        with concurrent.futures.ThreadPoolExecutor(max_workers=len(pending_arms)) as pool:
                            futs = [
                                pool.submit(_exec_trial, task, round_idx, arm, True)
                                for arm in pending_arms
                            ]
                            for fut in futs:
                                fut.result()
                    else:
                        for arm in pending_arms:
                            iso.activate_arm(arm)
                            _exec_trial(task, round_idx, arm, False)
            plugin_rule_texts = dict(iso.plugin_rule_texts)
    finally:
        shutil.rmtree(bench_tmp, ignore_errors=True)

    agg = aggregate_results(selected_tasks, trials, arms, runs_per_task)
    try:
        tasks_rel = str(tasks_path.relative_to(REPO_ROOT))
    except ValueError:
        tasks_rel = str(tasks_path)
    try:
        jsonl_rel = str(jsonl_path.relative_to(REPO_ROOT))
    except ValueError:
        jsonl_rel = str(jsonl_path)

    meta = {
        "date_utc": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%d %H:%M UTC"),
        "host_label": "Antigravity",
        "model": args.model,
        "effort": args.effort,
        "os_arch": f"{platform.system()} ({platform.machine()})",
        "repo_name": suite["target_repo"]["name"],
        "pinned_commit": pinned,
        "short_commit": suite["target_repo"]["short_commit"],
        "arms": arms,
        "runs": runs_per_task,
        "tasks_rel": tasks_rel,
        "jsonl_rel": jsonl_rel,
        "versions": {
            "agy": get_tool_version([args.agy_bin, "--version"]),
            "rtk": get_tool_version([args.rtk_bin, "--version"]),
            "tkr": get_tool_version([args.tkr_bin, "--version"]),
        },
        "plugin_rule_texts": plugin_rule_texts,
    }

    summary_path = out_dir / "summary.json"
    summary_path.write_text(
        json.dumps({"meta": meta, "summary": agg}, indent=2, default=str) + "\n",
        encoding="utf-8",
    )

    if args.report_prefix:
        prefix = Path(args.report_prefix)
        prefix.parent.mkdir(parents=True, exist_ok=True)
        test_md = Path(f"{prefix}_TEST.md")
        log_md = Path(f"{prefix}_LOG.md")
        meta["log_filename"] = log_md.name
        test_md.write_text(render_markdown_report(meta, agg), encoding="utf-8")
        log_md.write_text(render_execution_log(meta, trials), encoding="utf-8")
        print(f"Wrote {test_md} and {log_md}")
    else:
        (out_dir / "REPORT.md").write_text(render_markdown_report(meta, agg), encoding="utf-8")
        (out_dir / "LOG.md").write_text(render_execution_log(meta, trials), encoding="utf-8")
        print(f"Wrote {out_dir / 'REPORT.md'} and {out_dir / 'LOG.md'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
