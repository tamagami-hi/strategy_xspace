import math

import numpy as np
from scipy import stats

SIZE = 0.95
TAIL = (1 - SIZE) / 2
AT_LIMIT = {
    "profit_factor": "a resample with a winning trade and no losing one counts at +∞",
    "calmar": "a resample with a positive mean and no drawdown counts at +∞",
    "sortino": "a resample with a positive mean and no day below the rate counts at +∞",
    "sharpe": "a resample whose days do not vary counts at ±∞, by its mean's sign",
    "min_trl": (
        "a resample whose Sharpe ratio is not above zero counts at +∞: "
        "no track record is long enough"
    ),
}
LEFT_OUT = {
    "win_rate": "no trade",
    "expectancy_trade": "no trade",
    "avg_win": "no winning trade",
    "avg_loss": "no losing trade",
    "profit_factor": "no trade that won or lost",
    "calmar": "every day flat",
    "sortino": "every day at the rate",
    "sharpe": "every day at the rate",
    "psr_0": "days that do not vary",
    "min_trl": "days that do not vary",
}
SIGNS = {math.inf: "+∞", -math.inf: "−∞"}
LEANING = {
    "psr_0": (
        "such a resample's limit rests on a kurtosis it does not have, so none is "
        "kept, and the interval leans low where its mean is above zero (the most "
        "favourable resample) and high where it is below"
    ),
    "min_trl": (
        "one whose mean is above zero, the most favourable, has a limit resting on a "
        "kurtosis it does not have, so none is kept, and the interval leans high"
    ),
}


def at_limits(drawn: dict[str, np.ndarray]) -> dict[str, np.ndarray]:
    factor = drawn["profit_factor"]
    no_loss = np.isnan(factor) & (drawn["avg_win"] > 0) & np.isnan(drawn["avg_loss"])
    record = drawn["min_trl"]
    endless = np.isnan(record) & (drawn["sharpe"] <= 0)
    return drawn | {
        "profit_factor": np.where(no_loss, math.inf, factor),
        "min_trl": np.where(endless, math.inf, record),
    }


def quantile(ordered: np.ndarray, level: float) -> float:
    place = level * (len(ordered) - 1)
    below, above = ordered[math.floor(place)], ordered[math.ceil(place)]
    if below == above or math.isinf(below):
        return float(below)
    if math.isinf(above):
        return float(above)
    return float(below + (above - below) * (place - math.floor(place)))


def acceleration(jackknife: np.ndarray) -> float | None:
    if not np.isfinite(jackknife).all():
        return None
    gaps = jackknife.mean() - jackknife
    numerator = float((gaps**3).sum())
    denominator = 6 * float((gaps**2).sum()) ** 1.5
    if denominator <= abs(numerator) * np.finfo(np.float64).eps:
        return None
    return numerator / denominator


def interval(
    values: np.ndarray, base: float, jackknife: np.ndarray
) -> tuple[list[float] | None, str | None, int]:
    defined = np.sort(values[~np.isnan(values)])
    if not np.isfinite(base) or len(defined) == 0 or defined[0] == defined[-1]:
        return None, None, len(defined)
    levels = np.array([TAIL, 1 - TAIL])
    share = float((defined < base).mean())
    accelerated = acceleration(jackknife)
    method = "percentile"
    if 0 < share < 1 and accelerated is not None:
        bias = stats.norm.ppf(share)
        normal = stats.norm.ppf(levels)
        levels = stats.norm.cdf(
            bias + (bias + normal) / (1 - accelerated * (bias + normal))
        )
        method = "bca"
    return [quantile(defined, level) for level in levels], method, len(defined)


def resamples_said(metric: str) -> str | None:
    left = LEFT_OUT.get(metric)
    parts = [
        AT_LIMIT.get(metric),
        None if left is None else f"one with {left} has no value and is left out",
        LEANING.get(metric),
    ]
    said = "; ".join(part for part in parts if part)
    return said or None


def unbounded_said(values: np.ndarray, ci: list[float]) -> str | None:
    ends = [bound for bound in ci if math.isinf(bound)]
    if not ends:
        return None
    defined = values[~np.isnan(values)]
    said = []
    for bound in ends:
        side, end = ("above", "upper") if bound > 0 else ("below", "lower")
        share = float((defined == bound).mean())
        said.append(
            f"unbounded {side}: {share:.1%} of the resamples are at {SIGNS[bound]}, "
            f"and the interval's {end} percentile falls among them"
        )
    return "; ".join(said)


def finite_or_none(bound: float) -> float | None:
    return bound if math.isfinite(bound) else None
