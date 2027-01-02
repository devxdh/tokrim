"""Offline unit tests for scripts/bench/key_pool.py and scripts/bench/sync_reports.py."""

from __future__ import annotations

import json
import os
import sys
import tempfile
import unittest
import urllib.error
from pathlib import Path
from unittest import mock

BENCH_DIR = Path(__file__).resolve().parent
if str(BENCH_DIR) not in sys.path:
    sys.path.insert(0, str(BENCH_DIR))

import key_pool  # noqa: E402
import nap_eval  # noqa: E402
import stats_math  # noqa: E402
import sync_reports  # noqa: E402


class FakeClock:
    def __init__(self) -> None:
        self.t = 0.0

    def now(self) -> float:
        return self.t

    def sleep(self, secs: float) -> None:
        self.t += secs


class KeyPoolTests(unittest.TestCase):
    def test_load_dotenv_preserves_existing_env(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            env_file = Path(tmp) / ".env"
            env_file.write_text(
                '# comment\nKEY_A="alpha"\nexport KEY_B=\'beta\'\nKEY_EXISTING="ignored"\n',
                encoding="utf-8",
            )
            with mock.patch.dict(os.environ, {"KEY_EXISTING": "kept"}, clear=True):
                key_pool.load_dotenv(env_file)
                self.assertEqual(os.environ["KEY_A"], "alpha")
                self.assertEqual(os.environ["KEY_B"], "beta")
                self.assertEqual(os.environ["KEY_EXISTING"], "kept")

    def test_discover_keys_numeric_order_and_dedupe(self) -> None:
        fake_env = {
            "GEMINI_API_KEY": "k1",
            "GEMINI_API_KEY10": "k10",
            "GEMINI_API_KEY2": "k2",
            "GEMINI_API_KEYS": "k2, k3",
        }
        with mock.patch.dict(os.environ, fake_env, clear=True):
            self.assertEqual(key_pool.discover_keys(), ["k1", "k2", "k10", "k3"])

    def test_round_robin_and_429_failover(self) -> None:
        clock = FakeClock()
        pool = key_pool.KeyPool(
            ["key-one-1111", "key-two-2222"],
            sleep_fn=clock.sleep,
            clock_fn=clock.now,
        )
        seen: list[str] = []

        def flaky(k: str) -> str:
            seen.append(k)
            if k == "key-one-1111":
                raise urllib.error.HTTPError("https://x", 429, "rate limit", hdrs=None, fp=None)
            return "ok"

        self.assertEqual(pool.execute(flaky), "ok")
        self.assertEqual(seen, ["key-one-1111", "key-two-2222"])
        self.assertEqual(pool.retries, 1)

    def test_401_retires_bad_key_and_redacts(self) -> None:
        clock = FakeClock()
        pool = key_pool.KeyPool(
            ["secret-bad-9999", "secret-good-8888"],
            sleep_fn=clock.sleep,
            clock_fn=clock.now,
        )

        def auth_call(k: str) -> str:
            if k == "secret-bad-9999":
                raise urllib.error.HTTPError("https://x", 401, "unauthorized", hdrs=None, fp=None)
            return "ok"

        self.assertEqual(pool.execute(auth_call), "ok")
        scrubbed = pool.redact("failed with secret-bad-9999 and secret-good-8888")
        self.assertNotIn("secret-bad-9999", scrubbed)
        self.assertNotIn("secret-good-8888", scrubbed)
        self.assertIn("<REDACTED:...9999>", scrubbed)


class SyncReportsTests(unittest.TestCase):
    def test_replace_marker_block_ignores_code_fences(self) -> None:
        doc = (
            "# Title\n"
            "```md\n"
            "<!-- BEGIN:DEMO -->\n"
            "inside fence\n"
            "<!-- END:DEMO -->\n"
            "```\n"
            "<!-- BEGIN:DEMO -->\n"
            "old\n"
            "<!-- END:DEMO -->\n"
            "Footer\n"
        )
        updated, found = sync_reports.replace_marker_block(doc, "DEMO", "new content")
        self.assertTrue(found)
        self.assertIn("inside fence", updated)
        self.assertNotIn("\nold\n", updated)
        self.assertIn("<!-- BEGIN:DEMO -->\nnew content\n<!-- END:DEMO -->\nFooter\n", updated)

    def test_sync_file_fails_closed_when_required_marker_missing(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            doc = Path(tmp) / "REPORT.md"
            doc.write_text("# Report\n<!-- BEGIN:A -->\nold\n<!-- END:A -->\n", encoding="utf-8")
            changed, missing = sync_reports.sync_file(
                doc,
                {"A": "new", "B": "missing"},
                check_only=True,
                require_all=True,
            )
            self.assertEqual(changed, ["REPORT.md"])
            self.assertEqual(missing, ["REPORT.md:B"])

    def test_render_overview_prompt_and_nap_from_committed_json(self) -> None:
        prompt_eval = sync_reports.load_prompt_eval_results()
        nap_eval = sync_reports.load_nap_eval_results()
        tools = sync_reports.load_bench_results()
        eval_tasks = sync_reports.load_agent_eval_results()
        self.assertIsNotNone(prompt_eval)
        self.assertIsNotNone(nap_eval)
        overview = sync_reports.render_report_overview(prompt_eval, eval_tasks, nap_eval, tools)
        self.assertIn("Prompting vs. `tkr`", overview)
        self.assertIn("`raw` vs. `rtk` vs. `tkr`", overview)
        self.assertIn("Same-action check", overview)
        self.assertIn("Single-command cuts", overview)
        prompt_md = sync_reports.render_prompt_eval_summary(prompt_eval)
        self.assertIn("Wilcoxon", prompt_md)
        self.assertIn("saved", prompt_md)
        self.assertIn("cheaper", prompt_md)
        nap_md = sync_reports.render_nap_summary(nap_eval)
        self.assertIn("Exact Match", nap_md)
        readme_block = sync_reports.render_readme_prompt_and_nap(prompt_eval, nap_eval)
        self.assertIn("reports/prompt_vs_tkr.md", readme_block)
        self.assertIn("reports/nap_eval.md", readme_block)


class StatsMathTests(unittest.TestCase):
    def test_summarize_and_paired_t_stat(self) -> None:
        s = stats_math.summarize([10.0, 12.0, 14.0, 16.0])
        self.assertEqual(s.n, 4)
        self.assertAlmostEqual(s.mean, 13.0)
        self.assertGreater(s.sd, 0.0)
        self.assertLess(s.ci_low, s.mean)
        self.assertGreater(s.ci_high, s.mean)

        # Identical paired samples -> p = 1.0
        t0, df0, p0 = stats_math.paired_t_stat([10.0, 20.0, 30.0], [10.0, 20.0, 30.0])
        self.assertEqual((t0, df0, p0), (0.0, 2, 1.0))

        # Strong consistent improvement -> p < 0.05
        a = [100.0, 102.0, 99.0, 101.0, 98.0, 100.0]
        b = [60.0, 61.0, 59.0, 60.0, 58.0, 62.0]
        t1, df1, p1 = stats_math.paired_t_stat(a, b)
        self.assertEqual(df1, 5)
        self.assertGreater(t1, 10.0)
        self.assertLess(p1, 0.01)

    def test_wilcoxon_sign_test_and_billed_usd(self) -> None:
        self.assertAlmostEqual(stats_math.median([10.0, 2.0, 4.0]), 4.0)
        self.assertAlmostEqual(stats_math.median([1.0, 2.0, 3.0, 4.0]), 2.5)

        a = [100.0, 105.0, 98.0, 110.0, 102.0, 99.0, 104.0, 108.0]
        b = [80.0, 82.0, 79.0, 85.0, 81.0, 80.0, 82.0, 84.0]
        w, n, p = stats_math.wilcoxon_signed_rank(a, b)
        self.assertEqual(n, 8)
        self.assertEqual(w, 0.0)
        self.assertLess(p, 0.02)

        # JetBrains quality result: 5 better / 4 worse -> sign test p = 1.0
        self.assertAlmostEqual(stats_math.exact_sign_test(5, 4), 1.0)
        self.assertLess(stats_math.exact_sign_test(10, 0), 0.01)

        cost = stats_math.estimate_billed_usd(10_000, 5_000, 100_000, 2_000, "claude-sonnet")
        self.assertAlmostEqual(cost, 0.10875, places=5)


class AgentEvalMergeTests(unittest.TestCase):
    def test_merge_results_preserves_untouched_tools(self) -> None:
        import agent_eval

        tasks = [
            {"id": "gh_pr", "title": "GH PR", "tool_group": "gh"},
            {"id": "dedup", "title": "Dedup", "tool_group": "dedup"},
            {"id": "k8s", "title": "K8s", "tool_group": "kubectl"},
        ]
        saved = {
            "gh_pr": {"id": "gh_pr", "tool_group": "gh", "modes": {"tkr": {"total_tokens": 100}}},
            "dedup": {"id": "dedup", "tool_group": "dedup", "modes": {"tkr": {"total_tokens": 999}}},
        }
        fresh = [
            {"id": "dedup", "tool_group": "dedup", "modes": {"tkr": {"total_tokens": 200}}},
        ]
        merged, skipped = agent_eval.merge_results_for_report(fresh, saved, tasks)
        self.assertEqual([m["id"] for m in merged], ["gh_pr", "dedup"])
        self.assertEqual(merged[1]["modes"]["tkr"]["total_tokens"], 200)
        self.assertEqual([s["id"] for s in skipped], ["k8s"])


class NapEvalTests(unittest.TestCase):
    def test_parse_action_json_and_match(self) -> None:
        raw_act = nap_eval.parse_action_json('```json\n{"action": "Edit", "target": "src/parser.rs"}\n```')
        tkr_act = nap_eval.parse_action_json('{"action":"edit","target":"src/parser.rs"}')
        self.assertEqual(raw_act, ("edit", "src/parser.rs"))
        self.assertTrue(nap_eval.actions_match(raw_act, tkr_act))
        self.assertFalse(nap_eval.actions_match(raw_act, ("read", "src/parser.rs")))
        bad = nap_eval.parse_action_json("not json")
        self.assertFalse(nap_eval.actions_match(bad, bad))
        self.assertGreaterEqual(len(nap_eval.build_cases()), 20)


class PromptBaselineEvalTests(unittest.TestCase):
    def test_turn_billed_usd_and_markdown_render(self) -> None:
        import prompt_baseline_eval as pe

        # Turn 1: 10k prompt (cache write @ $3.75/M) + 500 out (@ $15/M) = 0.0375 + 0.0075 = 0.045
        # Turn 2: 12k prompt (10k cache read @ $0.30/M + 2k cache write @ $3.75/M) + 500 out (@ $15/M)
        #       = 0.003 + 0.0075 + 0.0075 = 0.018 -> total = 0.063
        usd = pe.compute_turn_billed_usd(
            [
                {"prompt_tokens": 10_000, "candidate_tokens": 500, "thought_tokens": 0},
                {"prompt_tokens": 12_000, "candidate_tokens": 500, "thought_tokens": 0},
            ],
            "claude-sonnet",
        )
        self.assertAlmostEqual(usd, 0.063, places=6)
        self.assertGreaterEqual(len(pe.TASKS), 8)
        # Ensure zero artificial pipe/redirect bans in any task prompt.
        for t in pe.TASKS:
            self.assertNotIn("no pipes", t["prompt"].lower())
            self.assertNotIn("do not redirect", t["prompt"].lower())

        # Selective --task merge preserves untouched tasks in canonical order.
        defs = [{"id": "a"}, {"id": "b"}, {"id": "c"}]
        saved = {"a": {"id": "a", "v": 1}, "b": {"id": "b", "v": 1}, "c": {"id": "c", "v": 1}}
        fresh = [{"id": "b", "v": 2}]
        merged = pe.merge_task_results(fresh, saved, defs)
        self.assertEqual(merged, [{"id": "a", "v": 1}, {"id": "b", "v": 2}, {"id": "c", "v": 1}])

    def test_provider_cache_fields_override_simulation_and_out_dir(self) -> None:
        import prompt_baseline_eval as pe

        # Real provider cache counts: 1k uncached ($2/M), 4k cache_write ($2.50/M), 20k cache_read ($0.10/M), 1k out ($10/M)
        # = 0.002 + 0.010 + 0.002 + 0.010 = 0.024
        usd = pe.compute_turn_billed_usd(
            [
                {
                    "prompt_tokens": 25_000,
                    "uncached_input_tokens": 1_000,
                    "cache_write_tokens": 4_000,
                    "cache_read_tokens": 20_000,
                    "candidate_tokens": 1_000,
                    "thought_tokens": 0,
                }
            ],
            "claude-sonnet-5.6",
        )
        self.assertAlmostEqual(usd, 0.024, places=6)

        jdir, jpath, mpath, is_custom = pe.resolve_output_paths("/tmp/peval-test")
        self.assertTrue(is_custom)
        self.assertEqual(jdir, Path("/tmp/peval-test"))
        self.assertEqual(jpath, Path("/tmp/peval-test/results.json"))
        self.assertEqual(mpath, Path("/tmp/peval-test/prompt_vs_tkr.md"))
        _, c_json, c_md, c_custom = pe.resolve_output_paths("")
        self.assertFalse(c_custom)
        self.assertEqual(c_json, pe.OUT_JSON)
        self.assertEqual(c_md, pe.OUT_MD)

    def test_resolve_model_rate_key_and_anthropic_caching(self) -> None:
        import agent_eval

        self.assertEqual(stats_math.resolve_model_rate_key("claude-sonnet-5-6"), "claude-sonnet-5.6")
        self.assertEqual(stats_math.resolve_model_rate_key("claude-opus-5-6"), "claude-opus-5.6")
        self.assertEqual(stats_math.resolve_model_rate_key("claude-sonnet-5-5"), "claude-sonnet-5.5")
        self.assertEqual(stats_math.resolve_model_rate_key("claude-opus-5-5"), "claude-opus-5.5")
        self.assertEqual(stats_math.resolve_model_rate_key("claude-sonnet-4-20250514"), "claude-sonnet")
        self.assertEqual(stats_math.resolve_model_rate_key("gpt-6.3-astra"), "gpt-6.3-astra")
        self.assertEqual(stats_math.resolve_model_rate_key("gpt-6.2-sol"), "gpt-6.2-sol")
        self.assertEqual(stats_math.resolve_model_rate_key("gpt-6.1-terra"), "gpt-6.1-terra")
        self.assertEqual(stats_math.resolve_model_rate_key("gpt-6-luna"), "gpt-6-luna")
        self.assertEqual(stats_math.resolve_model_rate_key("gemini-2.5-pro"), "gemini-pro")
        self.assertEqual(stats_math.resolve_model_rate_key("gemini-3.1-flash-lite-preview"), "gemini-flash")

        captured: dict[str, object] = {}

        def fake_post(url: str, headers: dict[str, str], payload: dict[str, object]) -> dict[str, object]:
            captured["url"] = url
            captured["payload"] = payload
            return {
                "usage": {
                    "input_tokens": 120,
                    "cache_creation_input_tokens": 800,
                    "cache_read_input_tokens": 4000,
                    "output_tokens": 50,
                },
                "content": [{"type": "text", "text": "done"}],
            }

        orig_messages = [{"role": "user", "content": "check repo"}]
        with mock.patch.object(agent_eval, "_http_post_json", side_effect=fake_post):
            res = agent_eval.call_llm_turn(
                "anthropic", "sk-test", "https://api.anthropic.com", "claude-sonnet-5-6", "sys prompt", orig_messages
            )

        # Caller's original message list is never mutated.
        self.assertEqual(orig_messages, [{"role": "user", "content": "check repo"}])
        payload = captured["payload"]
        assert isinstance(payload, dict)
        self.assertNotIn("temperature", payload)
        self.assertEqual(payload["system"][0]["cache_control"], {"type": "ephemeral"})
        self.assertEqual(payload["messages"][0]["content"][0]["cache_control"], {"type": "ephemeral"})
        # Total prompt tokens sum uncached + cache_write + cache_read.
        self.assertEqual(res["usage"]["prompt_tokens"], 4920)
        self.assertEqual(res["usage"]["total_tokens"], 4970)
        self.assertEqual(res["usage"]["uncached_input_tokens"], 120)
        self.assertEqual(res["usage"]["cache_write_tokens"], 800)
        self.assertEqual(res["usage"]["cache_read_tokens"], 4000)

    def test_temperature_omitted_for_newer_claude_and_gpt6_and_render_provider_usd(self) -> None:
        import agent_eval
        import prompt_baseline_eval as pe

        for provider, model in (
            ("anthropic", "claude-sonnet-5-6"),
            ("anthropic", "claude-opus-5-6"),
            ("anthropic", "claude-sonnet-5-5"),
            ("anthropic", "claude-4-7"),
            ("openai", "gpt-6.2-sol"),
            ("openai", "gpt-6.1-terra"),
            ("openai", "gpt-6.3-astra"),
            ("openai", "gpt-5-mini"),
            ("openai", "o3-mini"),
        ):
            self.assertFalse(agent_eval._supports_temperature_zero(provider, model), f"{provider}:{model}")

        for provider, model in (
            ("gemini", "gemini-3.1-flash-lite-preview"),
            ("openai", "gpt-4.1"),
            ("openai", "gpt-4o-mini"),
            ("anthropic", "claude-sonnet-4-20250514"),
        ):
            self.assertTrue(agent_eval._supports_temperature_zero(provider, model), f"{provider}:{model}")

        seen_payloads: list[dict[str, object]] = []

        def fake_openai_post(url: str, headers: dict[str, str], payload: dict[str, object]) -> dict[str, object]:
            seen_payloads.append(payload)
            return {
                "usage": {"prompt_tokens": 100, "completion_tokens": 20, "total_tokens": 120},
                "choices": [{"message": {"role": "assistant", "content": "ok"}}],
            }

        with mock.patch.object(agent_eval, "_http_post_json", side_effect=fake_openai_post):
            agent_eval.call_llm_turn("openai", "sk-test", "https://api.openai.com/v1", "gpt-6.2-sol", "sys", [{"role": "user", "content": "hi"}])
            agent_eval.call_llm_turn("openai", "sk-test", "https://api.openai.com/v1", "gpt-4.1", "sys", [{"role": "user", "content": "hi"}])

        self.assertNotIn("temperature", seen_payloads[0])
        self.assertEqual(seen_payloads[1]["temperature"], 0.0)

        def _mode(usd_s4: float, usd_prov: float, cache_acct: str) -> dict[str, object]:
            return {
                "median_total_tokens": 1000,
                "median_output_tokens": 100,
                "median_sonnet_usd": usd_s4,
                "median_provider_usd": usd_prov,
                "cache_accounting": cache_acct,
                "turns": 2,
                "failed_shells": 0,
                "pipes_or_filters": 0,
                "facts_passed": 1,
                "facts_total": 1,
                "shell_calls": [],
            }

        md_anth = pe.render_markdown(
            {
                "updated": "2026-12-26 00:00 UTC",
                "provider": "anthropic",
                "model": "claude-sonnet-5-6",
                "runs_per_mode": 3,
                "tasks": [
                    {
                        "id": "t1",
                        "title": "Test",
                        "modes": {
                            "raw": _mode(0.10, 0.04, "provider"),
                            "prompt_only": _mode(0.08, 0.03, "provider"),
                            "tkr": _mode(0.05, 0.02, "provider"),
                        },
                    }
                ],
            }
        )
        self.assertIn("claude-sonnet-5.6 rates", md_anth)
        self.assertIn("provider-reported cache tokens", md_anth)
        self.assertIn("default temperature", md_anth)
        self.assertIn("$0.0200", md_anth)

        md_gem = pe.render_markdown(
            {
                "updated": "2026-12-26 00:00 UTC",
                "provider": "gemini",
                "model": "gemini-3.1-flash-lite-preview",
                "runs_per_mode": 3,
                "tasks": [
                    {
                        "id": "t1",
                        "title": "Test",
                        "modes": {
                            "raw": _mode(0.10, 0.001, "simulated"),
                            "prompt_only": _mode(0.08, 0.0008, "simulated"),
                            "tkr": _mode(0.05, 0.0005, "simulated"),
                        },
                    }
                ],
            }
        )
        self.assertIn("Claude Sonnet 4 rates", md_gem)
        self.assertIn("simulated prefix caching", md_gem)
        self.assertIn("temperature=0.0", md_gem)


class CanonicalLiveBenchTests(unittest.TestCase):
    def test_exact_wilcoxon_hl_iqr_bootstrap_and_noise(self) -> None:
        # n=6 all positive -> exact two-tailed p = 2 / 2^6 = 0.03125
        a6 = [10.0, 20.0, 30.0, 40.0, 50.0, 60.0]
        b6 = [8.0, 17.0, 26.0, 35.0, 44.0, 53.0]
        w, n, p_exact = stats_math.wilcoxon_signed_rank(a6, b6, exact=True)
        self.assertEqual((w, n), (0.0, 6))
        self.assertAlmostEqual(p_exact, 2.0 / 64.0, places=6)

        # Default exact=False preserves existing normal-approx behavior
        _, _, p_approx = stats_math.wilcoxon_signed_rank(a6, b6)
        self.assertGreater(p_approx, p_exact)

        # Hodges-Lehmann shift on constant -2.0 diffs is -2.0
        hl = stats_math.hodges_lehmann_paired([8.0, 18.0, 28.0], [10.0, 20.0, 30.0])
        self.assertAlmostEqual(hl, -2.0, places=6)

        q25, med, q75 = stats_math.iqr([1.0, 2.0, 3.0, 4.0, 5.0])
        self.assertEqual((q25, med, q75), (2.0, 3.0, 4.0))

        lo, hi = stats_math.bootstrap_median_ci([-5.0, -4.0, -3.0, -2.0, -1.0])
        self.assertLessEqual(lo, -3.0)
        self.assertGreaterEqual(hi, -3.0)

        # Spread on [100, 102, 104]: (104-100)/102 * 100 = 3.9216%
        self.assertAlmostEqual(stats_math.baseline_spread_pct([100.0, 102.0, 104.0]), 3.9215686, places=4)

    def test_latin_square_dual_usd_and_transcript_parser(self) -> None:
        import live_harness_bench as lhb

        arms = ["raw", "rtk", "tkr"]
        self.assertEqual(lhb.latin_square_arm_order(arms, 1), ["raw", "rtk", "tkr"])
        self.assertEqual(lhb.latin_square_arm_order(arms, 2), ["rtk", "tkr", "raw"])
        self.assertEqual(lhb.latin_square_arm_order(arms, 3), ["tkr", "raw", "rtk"])

        # Exact match against AGY_GEMINI_NEON_HIGH_TEST.md row 1 (`git_cargo_triage` raw)
        gem, s56 = lhb.estimate_dual_usd(26_314, 38_699, 732)
        self.assertAlmostEqual(gem, 0.0523, places=4)
        self.assertAlmostEqual(s56, 0.0638, places=4)

        # Stripping [hooks].exclude_commands handles both inline and multi-line arrays
        cfg = '[hooks]\nexclude_commands = [\n  "git",\n  "cargo",\n]\nfoo = 1\n'
        self.assertEqual(lhb._strip_rtk_exclude_commands(cfg), "[hooks]\nexclude_commands = []\nfoo = 1\n")

        with tempfile.TemporaryDirectory() as tmp:
            tr_path = Path(tmp) / "transcript.jsonl"
            events = [
                {
                    "type": "PLANNER_RESPONSE",
                    "input_tokens": 16500,
                    "cache_read_tokens": 0,
                    "output_tokens": 200,
                    "tool_calls": [{"name": "run_command", "args": {"CommandLine": "cargo test -p rtk-engine"}}],
                },
                {
                    "type": "GENERIC",
                    "exit_code": 0,
                    "content": "A pre-tool hook changed the arguments of this tool call before it ran.\n[tkr: compacted 10KB -> 200B]",
                },
                {
                    "type": "PLANNER_RESPONSE",
                    "input_tokens": 450,
                    "cache_read_tokens": 16500,
                    "output_tokens": 300,
                    "tool_calls": [{"name": "read_file", "args": {"Path": "/run/user/1000/tokrim/cargo-abc.raw"}}],
                },
                {
                    "type": "GENERIC",
                    "exit_code": 1,
                    "content": "The tool's output was truncated due to being too long.",
                },
                {
                    "type": "PLANNER_RESPONSE",
                    "input_tokens": 200,
                    "cache_read_tokens": 17000,
                    "output_tokens": 100,
                    "content": "Final summary: 299 passed, 0 failed.",
                },
            ]
            tr_path.write_text("\n".join(json.dumps(e) for e in events) + "\n", encoding="utf-8")
            m = lhb.parse_agy_transcript(tr_path)
            self.assertEqual(m["turns"], 3)
            self.assertEqual(m["turn1_input_tokens"], 16500)
            self.assertEqual(m["post_tool_fresh_input"], 650)
            self.assertEqual(m["input_tokens"], 17150)
            self.assertEqual(m["cache_read_tokens"], 33500)
            self.assertEqual(m["output_tokens"], 600)
            self.assertEqual(m["shell_calls"], 1)
            self.assertEqual(m["builtin_file_calls"], 1)
            self.assertEqual(m["hook_fires"], 1)
            self.assertEqual(m["post_hook_compactions"], 1)
            self.assertEqual(m["truncations"], 1)
            self.assertEqual(m["recalls"], 1)
            self.assertEqual(m["cmd_errors"], 1)
            self.assertEqual(m["final_text"], "Final summary: 299 passed, 0 failed.")

    def test_tasks_rtk_manifest_and_report_rendering(self) -> None:
        import live_harness_bench as lhb

        manifest = json.loads((BENCH_DIR / "tasks_rtk.json").read_text(encoding="utf-8"))
        tasks = manifest["tasks"]
        self.assertEqual(len(tasks), 12)
        self.assertEqual(sum(1 for t in tasks if t["bucket"] == "shell_heavy"), 6)
        self.assertEqual(sum(1 for t in tasks if t["bucket"] == "mixed_coding"), 6)
        self.assertEqual(len({t["id"] for t in tasks}), 12)
        for t in tasks:
            p_low = t["prompt"].lower()
            self.assertNotIn("no pipes", p_low)
            self.assertNotIn("tokrim", p_low)
            self.assertNotIn("tkr ", p_low)
            self.assertTrue(t["grader"]["required_regexes"])

        # Synthetic 3-arm aggregation & report rendering check (zero em-dashes).
        trials: list[dict[str, object]] = []
        for idx, t in enumerate(tasks[:6]):
            for r in (1, 2, 3):
                for arm, mult in (("raw", 1.0), ("rtk", 0.95), ("tkr", 0.80)):
                    trials.append(
                        {
                            "task_id": t["id"],
                            "bucket": t["bucket"],
                            "overlap": t["overlap"],
                            "round": r,
                            "arm": arm,
                            "ok": True,
                            "error": "",
                            "conversation_id": f"conv{idx}{r}{arm}",
                            "wall_time_s": 10.0 * mult,
                            "turns": 3 if arm == "raw" else 2,
                            "turn1_input_tokens": 16500 + (0 if arm == "raw" else 80),
                            "input_tokens": int(22000 * mult),
                            "post_tool_fresh_input": int(6000 * mult),
                            "cache_read_tokens": int(20000 * mult),
                            "cache_write_tokens": 0,
                            "output_tokens": 700,
                            "thinking_tokens": 300,
                            "gem_usd": round(0.05 * mult + r * 0.0005, 6),
                            "sonnet56_usd": round(0.06 * mult + r * 0.0005, 6),
                            "truncations": 1 if arm == "raw" else 0,
                            "hook_fires": 0 if arm == "raw" else 3,
                            "tkr_stats_rows": 3 if arm == "tkr" else 0,
                            "rtk_db_rows": 3 if arm == "rtk" else 0,
                            "recalls": 0,
                            "cmd_errors": 0,
                            "hook_cmd_errors": 0,
                            "passed": True,
                        }
                    )

        agg = lhb.aggregate_results(tasks[:6], trials, ["raw", "rtk", "tkr"], 3)
        self.assertEqual(len(agg["clean_tasks"]), 6)
        self.assertEqual(len(agg["excluded_trials"]), 0)
        tkr_vs_raw = [p for p in agg["pairwise"] if p["comparison"] == "tkr vs raw" and p["scope"] == "Overall"][0]
        self.assertAlmostEqual(tkr_vs_raw["p_gem"], 2.0 / 64.0, places=6)
        self.assertEqual(tkr_vs_raw["cost_wins"], 6)

        meta = {
            "date_utc": "2027-01-02 00:00 UTC",
            "host_label": "Antigravity",
            "model": "gemini-4-neon-high",
            "effort": "high",
            "os_arch": "Linux (x86_64)",
            "repo_name": "rtk-ai/rtk",
            "pinned_commit": manifest["target_repo"]["pinned_commit"],
            "short_commit": "71ee8894",
            "arms": ["raw", "rtk", "tkr"],
            "runs": 3,
            "tasks_rel": "scripts/bench/tasks_rtk.json",
            "jsonl_rel": "scripts/bench/results/live/TEST/trials.jsonl",
            "log_filename": "TEST_LOG.md",
            "versions": {"agy": "1.6.7", "rtk": "1.4.0", "tkr": "1.39.1"},
            "plugin_rule_texts": {"raw": "", "rtk": "rtk rule", "tkr": "tkr rule"},
        }
        md = lhb.render_markdown_report(meta, agg)
        self.assertIn("Exact Wilcoxon", md)
        self.assertIn("Shell-Heavy (Overlap-Only)", md)
        self.assertIn("Appendix A: Exact Plugin Rules Loaded Per Arm", md)
        self.assertNotIn("\u2014", md)
        log_md = lhb.render_execution_log(meta, trials)
        self.assertIn("Chronological Benchmark Log", log_md)


if __name__ == "__main__":
    unittest.main()
