import math

import numpy as np
from scipy import stats

SIZE = 0.95
TAIL = (1 - SIZE) / 2
SIGNS = {math.inf: "+∞", -math.inf: "−∞"}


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


def bounded_params(params: dict, values: np.ndarray, ci) -> tuple[list | None, dict]:
    said = None if ci is None else unbounded_said(values, ci)
    if said is None:
        return ci, params
    bounds = [finite_or_none(bound) for bound in ci]
    return None, params | {"bounds": bounds, "unbounded": said}
