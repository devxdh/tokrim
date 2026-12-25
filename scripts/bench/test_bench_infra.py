"""Offline unit tests for scripts/bench/key_pool.py and scripts/bench/sync_reports.py."""

from __future__ import annotations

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


if __name__ == "__main__":
    unittest.main()
