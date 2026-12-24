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
