import math

import numpy as np
import pyarrow as pa
from scipy import stats

SMALL_SAMPLE = 30
LEVEL = 0.95
UNKNOWN_TEXT = "{} of unknown P&L: {} of {}"


def small_text(counted: str) -> str:
    return (
        f"fewer than {SMALL_SAMPLE} {counted}: its interval is wide and its mean "
        "may not hold"
    )


def known(values) -> np.ndarray:
    found = np.asarray(values, dtype=np.float64)
    return found[~np.isnan(found)]


def mean_interval(values: np.ndarray) -> tuple:
    if len(values) == 0:
        return None, None, None
    mean = float(values.mean())
    if len(values) < 2:
        return mean, None, None
    half = stats.t.ppf((1 + LEVEL) / 2, len(values) - 1) * values.std(ddof=1)
    half /= math.sqrt(len(values))
    return mean, float(mean - half), float(mean + half)


def summary(values) -> dict:
    found = np.asarray(values, dtype=np.float64)
    kept = known(found)
    unknown = int(len(found) - len(kept))
    mean, low, high = mean_interval(kept)
    return {
        "positions": len(kept),
        "unknown": unknown,
        "mean_net_pnl": mean,
        "low": low,
        "high": high,
        "total_net_pnl": None if unknown else float(kept.sum()),
        "small_sample": len(kept) < SMALL_SAMPLE,
    }


def difference(first, second) -> tuple:
    one, two = known(first), known(second)
    if len(one) == 0 or len(two) == 0:
        return None, None, None
    value = float(one.mean() - two.mean())
    if len(one) < 2 or len(two) < 2:
        return value, None, None
    left, right = one.var(ddof=1) / len(one), two.var(ddof=1) / len(two)
    spread = math.sqrt(left + right)
    if spread == 0:
        return value, value, value
    freedom = (left + right) ** 2 / (
        left**2 / (len(one) - 1) + right**2 / (len(two) - 1)
    )
    half = stats.t.ppf((1 + LEVEL) / 2, freedom) * spread
    return value, value - half, value + half


SUMMARY = (
    ("positions", pa.int64()),
    ("unknown", pa.int64()),
    ("days", pa.int64()),
    ("mean_net_pnl", pa.float64()),
    ("low", pa.float64()),
    ("high", pa.float64()),
    ("total_net_pnl", pa.float64()),
    ("small_sample", pa.bool_()),
)


def grouped(keys: dict, labels: list, held: list, nets: list, order=None) -> list:
    rows = []
    found = {label for label in labels if label is not None}
    placed = [label for label in order if label in found] if order else sorted(found)
    for label in placed:
        chosen = [place for place, found in enumerate(labels) if found == label]
        found = summary([nets[place] for place in chosen])
        days = len({held[place].entry_date for place in chosen})
        rows.append(keys | {"bucket": label} | found | {"days": days})
    return rows


def table(rows: list[dict], keys: tuple) -> pa.Table:
    return pa.Table.from_pylist(rows, schema=pa.schema(list(keys) + list(SUMMARY)))


def unread(nets, counted: str = "positions") -> str | None:
    found = np.asarray(nets, dtype=np.float64)
    missing = int(np.isnan(found).sum())
    return UNKNOWN_TEXT.format(counted, missing, len(found)) if missing else None
