import numpy as np
import pyarrow as pa

from ssp_worker.mean_interval import day_difference, day_interval
from ssp_worker.split_half import halves, split_day

SMALL_SAMPLE = 30
UNKNOWN_TEXT = "{} of unknown P&L: {} of {}"


def small_text(counted: str) -> str:
    return (
        f"fewer than {SMALL_SAMPLE} {counted}: its interval is wide and its mean "
        "may not hold"
    )


def known(values) -> np.ndarray:
    found = np.asarray(values, dtype=np.float64)
    return found[~np.isnan(found)]


def summary(values, days) -> dict:
    found = np.asarray(values, dtype=np.float64)
    known_at = ~np.isnan(found)
    kept = found[known_at]
    unknown = int(len(found) - len(kept))
    on = [day for day, keep in zip(days, known_at) if keep]
    mean, low, high = day_interval(kept, on)
    return {
        "positions": len(kept),
        "unknown": unknown,
        "mean_net_pnl": mean,
        "low": low,
        "high": high,
        "total_net_pnl": None if unknown else float(kept.sum()),
        "small_sample": len(kept) < SMALL_SAMPLE,
    }


def difference(first, first_days, second, second_days) -> tuple:
    one, two = np.asarray(first, dtype=np.float64), np.asarray(second, dtype=np.float64)
    left, right = ~np.isnan(one), ~np.isnan(two)
    return day_difference(
        one[left],
        [day for day, keep in zip(first_days, left) if keep],
        two[right],
        [day for day, keep in zip(second_days, right) if keep],
    )


SUMMARY = (
    ("positions", pa.int64()),
    ("unknown", pa.int64()),
    ("days", pa.int64()),
    ("mean_net_pnl", pa.float64()),
    ("low", pa.float64()),
    ("high", pa.float64()),
    ("total_net_pnl", pa.float64()),
    ("small_sample", pa.bool_()),
    ("first_half_count", pa.int64()),
    ("first_half_mean", pa.float64()),
    ("second_half_count", pa.int64()),
    ("second_half_mean", pa.float64()),
    ("sign_holds_in_halves", pa.bool_()),
)
UNSPLIT = object()


def grouped(
    keys: dict, labels: list, held: list, nets: list, order=None, split=UNSPLIT
) -> list:
    if split is UNSPLIT:
        split = split_day([row.entry_date for row in held])
    rows = []
    found = {label for label in labels if label is not None}
    placed = [label for label in order if label in found] if order else sorted(found)
    for label in placed:
        chosen = [place for place, found in enumerate(labels) if found == label]
        values = [nets[place] for place in chosen]
        on = [held[place].entry_date for place in chosen]
        found = summary(values, on) | halves(values, on, split)
        rows.append(keys | {"bucket": label} | found | {"days": len(set(on))})
    return rows


def table(rows: list[dict], keys: tuple) -> pa.Table:
    return pa.Table.from_pylist(rows, schema=pa.schema(list(keys) + list(SUMMARY)))


def unread(nets, counted: str = "positions") -> str | None:
    found = np.asarray(nets, dtype=np.float64)
    missing = int(np.isnan(found).sum())
    return UNKNOWN_TEXT.format(counted, missing, len(found)) if missing else None
