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


if __name__ == "__main__":
    unittest.main()
