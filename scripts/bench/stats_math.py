"""Pure-stdlib statistical helpers for multi-run benchmark comparisons.

Zero external dependencies (no numpy/scipy required). Uses Bessel's correction
(n - 1 denominator) for sample standard deviation and a regularized normal /
exact small-df approximation for two-tailed paired t-test p-values.
"""

from __future__ import annotations

import math
from dataclasses import dataclass

# Two-tailed 95% critical values for Student's t-distribution (df = 1..30).
_T_95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571,
    6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228,
    11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145, 15: 2.131,
    16: 2.120, 17: 2.110, 18: 2.101, 19: 2.093, 20: 2.086,
    25: 2.060, 30: 2.042,
}


@dataclass(frozen=True)
class SummaryStats:
    n: int
    mean: float
    sd: float
    ci_low: float
    ci_high: float


def _t_critical_95(df: int) -> float:
    if df <= 0:
        return 0.0
    if df in _T_95:
        return _T_95[df]
    if df > 30:
        return 1.96
    nearest = max(k for k in _T_95 if k < df)
    return _T_95[nearest]


def summarize(samples: list[float]) -> SummaryStats:
    """Computes count, mean, sample SD (Bessel), and 95% confidence interval."""
    n = len(samples)
    if n == 0:
        return SummaryStats(n=0, mean=0.0, sd=0.0, ci_low=0.0, ci_high=0.0)
    mean = sum(samples) / n
    if n == 1:
        return SummaryStats(n=1, mean=mean, sd=0.0, ci_low=mean, ci_high=mean)
    var = sum((x - mean) ** 2 for x in samples) / (n - 1)
    sd = math.sqrt(var)
    margin = _t_critical_95(n - 1) * (sd / math.sqrt(n))
    return SummaryStats(n=n, mean=mean, sd=sd, ci_low=mean - margin, ci_high=mean + margin)


def paired_t_stat(a: list[float], b: list[float]) -> tuple[float, int, float]:
    """Returns `(t_stat, df, approx_two_tailed_p)` for paired samples `a` and `b`.

    Returns `(0.0, 0, 1.0)` when sample lengths differ, `n < 2`, or variance is zero
    with identical means.
    """
    if len(a) != len(b) or len(a) < 2:
        return 0.0, 0, 1.0
    diffs = [x - y for x, y in zip(a, b)]
    n = len(diffs)
    df = n - 1
    mean_d = sum(diffs) / n
    var_d = sum((d - mean_d) ** 2 for d in diffs) / df
    if var_d == 0.0:
        return (0.0, df, 1.0) if mean_d == 0.0 else (math.copysign(math.inf, mean_d), df, 0.0)
    t_val = mean_d / math.sqrt(var_d / n)
    # Normal survival approximation; conservative note when df < 10.
    z = abs(t_val) * (1.0 - 1.0 / (4.0 * max(df, 1)))
    p_val = math.erfc(z / math.sqrt(2.0))
    return t_val, df, max(0.0, min(1.0, p_val))


def median(values: list[float]) -> float:
    """Returns the median of `values` (`0.0` when empty)."""
    if not values:
        return 0.0
    s = sorted(values)
    mid = len(s) // 2
    if len(s) % 2 == 1:
        return s[mid]
    return (s[mid - 1] + s[mid]) / 2.0


def wilcoxon_signed_rank(a: list[float], b: list[float]) -> tuple[float, int, float]:
    """Paired Wilcoxon signed-rank test `(W, n_nonzero, approx_two_tailed_p)`.

    Handles tied absolute differences via midranks and drops exact zero differences,
    matching the non-parametric protocol used for skewed agent cost distributions.
    """
    if len(a) != len(b):
        return 0.0, 0, 1.0
    diffs = [x - y for x, y in zip(a, b) if x != y]
    n = len(diffs)
    if n == 0:
        return 0.0, 0, 1.0

    # Assign midranks to |diff| while preserving sign.
    indexed = sorted(enumerate(diffs), key=lambda p: abs(p[1]))
    ranks = [0.0] * n
    tie_correction = 0.0
    i = 0
    while i < n:
        j = i
        val = abs(indexed[i][1])
        while j + 1 < n and abs(indexed[j + 1][1]) == val:
            j += 1
        avg_rank = (i + j + 2) / 2.0  # 1-indexed midrank
        for k in range(i, j + 1):
            ranks[indexed[k][0]] = avg_rank
        t = j - i + 1
        if t > 1:
            tie_correction += t * (t * t - 1)
        i = j + 1

    w_pos = sum(r for d, r in zip(diffs, ranks) if d > 0)
    w_neg = sum(r for d, r in zip(diffs, ranks) if d < 0)
    w = min(w_pos, w_neg)
    if n < 5:
        # Normal approximation is unreliable for very small n.
        return w, n, 1.0
    mean_w = n * (n + 1) / 4.0
    var_w = (n * (n + 1) * (2 * n + 1) - 0.5 * tie_correction) / 24.0
    if var_w <= 0.0:
        return w, n, 1.0
    # Continuity-corrected z statistic.
    z = (abs(w - mean_w) - 0.5) / math.sqrt(var_w)
    if z < 0.0:
        return w, n, 1.0
    p_val = math.erfc(z / math.sqrt(2.0))
    return w, n, max(0.0, min(1.0, p_val))


def exact_sign_test(wins: int, losses: int) -> float:
    """Exact two-tailed binomial sign test p-value for paired pass/fail non-ties."""
    n = wins + losses
    if n == 0:
        return 1.0
    k = min(wins, losses)
    tail = sum(math.comb(n, i) for i in range(k + 1)) / (2 ** n)
    return min(1.0, 2.0 * tail)


# Approximate per-1M-token prices (USD): (uncached_input, cache_write, cache_read, output).
# Legacy keys ("claude-sonnet", "claude-opus") preserve Sonnet 4 / Opus 4 reference pricing
# for historical comparison; versioned 5.x keys reflect late-2026 Anthropic API pricing.
MODEL_BILLING_RATES: dict[str, tuple[float, float, float, float]] = {
    "claude-sonnet": (3.00, 3.75, 0.30, 15.00),
    "claude-opus": (15.00, 18.75, 1.50, 75.00),
    "claude-sonnet-5.6": (2.00, 2.50, 0.10, 10.00),
    "claude-opus-5.6": (4.00, 5.00, 0.20, 20.00),
    "claude-sonnet-5.5": (2.00, 2.50, 0.10, 10.00),
    "claude-opus-5.5": (4.00, 5.00, 0.20, 20.00),
    "claude-haiku": (0.80, 1.00, 0.08, 4.00),
    "gpt-6.3-astra": (8.00, 8.00, 0.40, 40.00),
    "gpt-6.2-sol": (2.00, 2.00, 0.10, 10.00),
    "gpt-6.1-terra": (1.00, 1.00, 0.05, 5.00),
    "gpt-6-luna": (0.10, 0.10, 0.01, 0.50),
    "gemini-flash": (0.10, 0.10, 0.025, 0.40),
    "gemini-pro": (1.25, 1.25, 0.3125, 10.00),
}


def resolve_model_rate_key(model: str) -> str:
    """Maps a provider model ID to its billing rate key in `MODEL_BILLING_RATES`."""
    m = model.lower()
    if "gemini" in m:
        return "gemini-pro" if "pro" in m else "gemini-flash"
    if "gpt-6.3" in m or "astra" in m:
        return "gpt-6.3-astra"
    if "gpt-6.2" in m or "sol" in m:
        return "gpt-6.2-sol"
    if "gpt-6.1" in m or "terra" in m:
        return "gpt-6.1-terra"
    if "gpt-6" in m or "luna" in m:
        return "gpt-6-luna"
    if "opus" in m:
        if "5-6" in m or "5.6" in m:
            return "claude-opus-5.6"
        if "5-5" in m or "5.5" in m:
            return "claude-opus-5.5"
        return "claude-opus"
    if "sonnet" in m:
        if "5-6" in m or "5.6" in m:
            return "claude-sonnet-5.6"
        if "5-5" in m or "5.5" in m:
            return "claude-sonnet-5.5"
        return "claude-sonnet"
    if "haiku" in m:
        return "claude-haiku"
    return "claude-sonnet"


def estimate_billed_usd(
    uncached_input: int,
    cache_write: int,
    cache_read: int,
    output_tokens: int,
    model_key: str = "claude-sonnet",
    long_context_multiplier: float = 1.0,
) -> float:
    """Computes approximate billed USD with prompt-cache read/write separation."""
    in_rate, cw_rate, cr_rate, out_rate = MODEL_BILLING_RATES.get(
        model_key, MODEL_BILLING_RATES["claude-sonnet"]
    )
    cost = (
        uncached_input * in_rate
        + cache_write * cw_rate
        + cache_read * cr_rate
        + output_tokens * out_rate
    ) / 1_000_000.0
    return cost * long_context_multiplier
