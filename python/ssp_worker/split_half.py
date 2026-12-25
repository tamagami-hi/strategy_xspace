import numpy as np

FEWEST = 5
HOLDS = "holds in both halves of the run"
FLIPS = "differs between the halves of the run"
UNKNOWN = "too few to compare the halves of the run"


def split_day(dates):
    days = sorted(set(dates))
    if len(days) < 2:
        return None
    return days[len(days) // 2]


def half_mean(values: np.ndarray) -> float | None:
    return float(values.mean()) if len(values) else None


def halves(values, dates, split) -> dict:
    found = np.asarray(values, dtype=np.float64)
    known = ~np.isnan(found)
    later = np.asarray(
        [split is not None and day >= split for day in dates], dtype=bool
    )
    first, second = found[known & ~later], found[known & later]
    one, two = half_mean(first), half_mean(second)
    holds = None
    if min(len(first), len(second)) >= FEWEST:
        holds = bool((one > 0 and two > 0) or (one < 0 and two < 0))
    return {
        "first_half_count": len(first),
        "first_half_mean": one,
        "second_half_count": len(second),
        "second_half_mean": two,
        "sign_holds_in_halves": holds,
    }


def verdict(holds: bool | None) -> str:
    if holds is None:
        return UNKNOWN
    return HOLDS if holds else FLIPS
