"""Multi-key API pool with `.env` loading, rotation, cooldown, and redaction.

Pure standard library (zero extra dependencies). Supports 1 key or N keys:
- `GEMINI_API_KEY`
- `GEMINI_API_KEY2`, `GEMINI_API_KEY3`, ... (sorted numerically)
- `GEMINI_API_KEYS` (optional comma-separated list)
"""

from __future__ import annotations

import os
import random
import re
import threading
import time
import urllib.error
from dataclasses import dataclass
from pathlib import Path
from typing import Callable, TypeVar

T = TypeVar("T")


def load_dotenv(path: Path) -> None:
    """Loads KEY=VALUE entries from `path` into `os.environ` without overriding existing vars."""
    if not path.is_file():
        return
    for raw_line in path.read_text(encoding="utf-8").splitlines():
        line = raw_line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        if line.startswith("export "):
            line = line[len("export ") :].strip()
        key, value = line.split("=", 1)
        key = key.strip()
        value = value.strip()
        if len(value) >= 2 and value[0] == value[-1] and value[0] in ("'", '"'):
            value = value[1:-1]
        if key and key not in os.environ:
            os.environ[key] = value


def discover_keys(
    env_prefix: str = "GEMINI_API_KEY",
    extra_csv_var: str = "GEMINI_API_KEYS",
) -> list[str]:
    """Discovers API keys from environment variables, deduped in stable order."""
    keys: list[str] = []
    seen: set[str] = set()

    def add(raw: str) -> None:
        val = raw.strip()
        if val and val not in seen:
            seen.add(val)
            keys.append(val)

    primary = os.environ.get(env_prefix, "")
    if primary:
        add(primary)

    numbered: list[tuple[int, str]] = []
    pattern = re.compile(rf"^{re.escape(env_prefix)}_?([0-9]+)$")
    for name, val in os.environ.items():
        m = pattern.match(name)
        if m and val.strip():
            numbered.append((int(m.group(1)), val))
    for _, val in sorted(numbered, key=lambda item: item[0]):
        add(val)

    csv_raw = os.environ.get(extra_csv_var, "")
    if csv_raw:
        for part in csv_raw.split(","):
            add(part)

    return keys


def mask_key(key: str) -> str:
    """Returns a non-secret display suffix (e.g. `...nmw1`)."""
    clean = key.strip()
    if len(clean) <= 4:
        return "***"
    return f"...{clean[-4:]}"


@dataclass
class _KeyState:
    key: str
    cooldown_until: float = 0.0
    backoff_secs: float = 10.0
    dead: bool = False
    requests: int = 0
    errors: int = 0


class KeyPool:
    """Round-robin API key pool with per-key cooldowns and automatic failover."""

    def __init__(
        self,
        keys: list[str],
        max_wait_secs: float = 90.0,
        max_attempts: int = 8,
        sleep_fn: Callable[[float], None] = time.sleep,
        clock_fn: Callable[[], float] = time.monotonic,
    ) -> None:
        if not keys:
            raise ValueError("KeyPool requires at least one API key")
        self._states = [_KeyState(key=k) for k in keys]
        self._cursor = 0
        self._max_wait_secs = max_wait_secs
        self._max_attempts = max(max_attempts, len(keys) * 2)
        self._sleep = sleep_fn
        self._clock = clock_fn
        self._lock = threading.Lock()
        self.retries = 0

    def __len__(self) -> int:
        return len(self._states)

    def redact(self, text: str) -> str:
        """Scrubs every known API key from error text before logging or saving."""
        out = text
        for st in self._states:
            if st.key and st.key in out:
                out = out.replace(st.key, f"<REDACTED:{mask_key(st.key)}>")
        return out

    def _pick_next(self) -> tuple[_KeyState | None, float]:
        now = self._clock()
        alive = [st for st in self._states if not st.dead]
        if not alive:
            return None, -1.0

        n = len(self._states)
        for offset in range(n):
            idx = (self._cursor + offset) % n
            st = self._states[idx]
            if not st.dead and st.cooldown_until <= now:
                self._cursor = (idx + 1) % n
                return st, 0.0

        soonest = min(st.cooldown_until for st in alive)
        return None, max(0.0, soonest - now)

    def execute(self, fn: Callable[[str], T]) -> T:
        """Calls `fn(api_key)`, rotating on 429/5xx/timeouts and retiring 401/403 keys."""
        last_err: Exception | None = None
        for attempt in range(self._max_attempts):
            with self._lock:
                state, wait_secs = self._pick_next()
            if state is None:
                if wait_secs < 0:
                    raise RuntimeError("all API keys failed authorization (401/403)") from last_err
                sleep_for = min(wait_secs + random.uniform(0.1, 0.5), self._max_wait_secs)
                self._sleep(sleep_for)
                with self._lock:
                    state, _ = self._pick_next()
                if state is None:
                    raise RuntimeError("no API keys available after cooldown") from last_err

            with self._lock:
                state.requests += 1
            try:
                result = fn(state.key)
                with self._lock:
                    state.backoff_secs = 10.0
                return result
            except urllib.error.HTTPError as err:
                with self._lock:
                    state.errors += 1
                    last_err = err
                    code = err.code
                    if code in (401, 403):
                        state.dead = True
                        self.retries += 1
                        continue
                    if code == 429:
                        retry_after = err.headers.get("Retry-After") if err.headers else None
                        if retry_after and retry_after.strip().isdigit():
                            delay = float(retry_after.strip())
                        else:
                            delay = state.backoff_secs + random.uniform(0.2, 1.5)
                            state.backoff_secs = min(state.backoff_secs * 2.0, 60.0)
                        state.cooldown_until = self._clock() + delay
                        self.retries += 1
                        continue
                    if 500 <= code < 600:
                        delay = 2.0 + random.uniform(0.2, 1.0)
                        state.cooldown_until = self._clock() + delay
                        self.retries += 1
                        continue
                raise RuntimeError(self.redact(f"HTTP {code}: {err.reason}")) from err
            except (urllib.error.URLError, TimeoutError, OSError) as err:
                with self._lock:
                    state.errors += 1
                    last_err = err
                    state.cooldown_until = self._clock() + 2.0 + random.uniform(0.2, 0.8)
                    self.retries += 1
                if attempt + 1 == self._max_attempts:
                    raise RuntimeError(self.redact(f"network error: {err}")) from err

        raise RuntimeError(self.redact(f"exhausted API key retries: {last_err}")) from last_err

    def summary(self) -> str:
        """Returns a safe, key-redacted usage summary."""
        parts = []
        for st in self._states:
            tag = "dead" if st.dead else "ok"
            parts.append(f"{mask_key(st.key)}({tag},req={st.requests},err={st.errors})")
        return f"{len(self._states)} key(s), retries={self.retries}: " + ", ".join(parts)
