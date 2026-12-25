import numpy as np
import pyarrow as pa
from arch.bootstrap import StationaryBootstrap, optimal_block_length

from ssp_worker.analyses.base import Analysis, Output, Seeded, repetitions
from ssp_worker.analyses.bootstrap_interval import (
    finite_or_none,
    interval,
)
from ssp_worker.figures.distribution import interval_distribution
from ssp_worker.headline import Frame, frame_of, measures, observed
from ssp_worker.inputs import View
from ssp_worker.report import explained, item

NAME = "bootstrap"
REPS = 10_000
CHUNK = 500
FEWEST_DAYS = 11
PAISE = "paise"
METHOD = "stationary bootstrap of the session days, Politis–White block length"
METRICS = {
    "net_pnl": PAISE,
    "es_95": PAISE,
}
OTHERWISE = "undefined on these days"
UNKNOWN_DAY = "a day of unknown P&L"
ONE_VALUE = "every resample gives the same value"
NO_VALUE = "no resample has a value"
DRAWN = {
    "net_pnl": ("Net profit, the days drawn again", "₹ net profit", 100.0),
}


def why_no_block(series: np.ndarray) -> str | None:
    if len(series) < FEWEST_DAYS:
        return f"fewer than {FEWEST_DAYS} days: {len(series)}"
    return "the daily net P&L does not vary" if np.ptp(series) == 0 else None


def block_length(series: np.ndarray) -> float:
    found = float(optimal_block_length(series)["stationary"].iloc[0])
    return max(found, 1.0)


def replicates(
    frame: Frame, block: float, reps: int, rng: np.random.Generator
) -> dict[str, np.ndarray]:
    sampler = StationaryBootstrap(block, np.arange(len(frame.net)), seed=rng)
    chunks, rows = [], []
    for (index,), _ in sampler.bootstrap(reps):
        rows.append(index)
        if len(rows) == CHUNK:
            chunks.append(measures(frame, np.stack(rows)))
            rows = []
    if rows:
        chunks.append(measures(frame, np.stack(rows)))
    return {name: np.concatenate([c[name] for c in chunks]) for name in chunks[0]}


def leave_one_out(frame: Frame) -> dict[str, np.ndarray]:
    size = len(frame.net)
    days = np.arange(size)
    return measures(frame, np.stack([np.delete(days, day) for day in days]))


def sample_of(found: dict) -> int:
    return int(found["days_total"])


def why_unread(metric: str, frame: Frame, found: dict) -> str | None:
    if np.isfinite(found[metric]):
        return None
    return UNKNOWN_DAY if np.isnan(frame.net).any() else None


def bare_item(metric: str, found: dict, reason: str) -> dict:
    return item(
        found[metric],
        sample_of(found),
        METRICS[metric],
        METHOD,
        params={"reason": reason},
    )


def why_bare(metric: str, frame: Frame, found: dict, reason: str) -> str:
    if np.isfinite(found[metric]):
        return reason
    unread = why_unread(metric, frame, found)
    return unread or OTHERWISE


def bare_items(frame: Frame, found: dict, reason: str) -> dict:
    return {
        f"{NAME}.{metric}": bare_item(
            metric, found, why_bare(metric, frame, found, reason)
        )
        for metric in METRICS
    }


def rupees_of(metric: str, values: np.ndarray, seen: float, ci: list[float]):
    scale = DRAWN[metric][2]
    return values / scale, seen / scale, [bound / scale for bound in ci]


def figure_of(metric: str, values: np.ndarray, seen: float, ci: list[float]):
    drawn, base, bounds = rupees_of(metric, values, seen, ci)
    title, axis, _ = DRAWN[metric]
    return interval_distribution(drawn, base, bounds, title, axis)


def table_of(rows: list[dict]) -> pa.Table:
    schema = pa.schema(
        [
            ("metric", pa.string()),
            ("value", pa.float64()),
            ("low", pa.float64()),
            ("high", pa.float64()),
            ("interval", pa.string()),
            ("replicates", pa.int64()),
        ]
    )
    return pa.Table.from_pylist(rows, schema=schema)


def row_of(metric: str, value: float, ci, method: str | None, defined: int) -> dict:
    low, high = (None, None) if ci is None else map(finite_or_none, ci)
    return {
        "metric": metric,
        "value": value if np.isfinite(value) else None,
        "low": low,
        "high": high,
        "interval": method,
        "replicates": defined,
    }


def interval_item(metric: str, found: dict, ci, params, seed) -> dict:
    if ci is None and np.isfinite(found[metric]):
        params = params | {"reason": ONE_VALUE if params["replicates"] else NO_VALUE}
    return item(
        found[metric],
        sample_of(found),
        METRICS[metric],
        METHOD,
        params=explained(params, found[metric], OTHERWISE),
        ci=ci,
        seed=seed,
    )


def intervals(frame: Frame, found: dict, block: float, seeded: Seeded, reps: int):
    drawn = replicates(frame, block, reps, seeded.rng)
    jackknife = leave_one_out(frame)
    items, rows, figures = {}, [], {}
    for metric in METRICS:
        values = drawn[metric]
        ci, method, defined = interval(values, found[metric], jackknife[metric])
        params = {"block": block, "reps": reps, "replicates": defined}
        params |= {"interval": method}
        items[f"{NAME}.{metric}"] = interval_item(
            metric, found, ci, params, seeded.seed
        )
        rows.append(row_of(metric, found[metric], ci, method, defined))
        if metric in DRAWN and ci is not None:
            figures[f"{NAME}_{metric}"] = figure_of(
                metric, drawn[metric], found[metric], ci
            )
    return items, rows, figures


def stated(view: View, frame: Frame) -> dict:
    found = observed(frame)
    if view.metrics is None:
        return found
    return found | {metric: float(view.metrics[metric]) for metric in METRICS}


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    reps = repetitions(parameters, NAME, REPS)
    frame = frame_of(view)
    found = stated(view, frame) if len(frame.net) else None
    if found is None:
        return Output(items={})
    if np.isnan(frame.net).any():
        return Output(items=bare_items(frame, found, UNKNOWN_DAY))
    reason = why_no_block(frame.net)
    if reason is not None:
        return Output(items=bare_items(frame, found, reason))
    block = block_length(frame.net)
    items, rows, figures = intervals(frame, found, block, seeded, reps)
    return Output(items=items, tables={NAME: table_of(rows)}, figures=figures)


ANALYSIS = Analysis(
    NAME,
    tuple(f"{NAME}.{metric}" for metric in METRICS),
    (NAME,),
    tuple(f"{NAME}_{metric}" for metric in DRAWN),
    compute,
)
