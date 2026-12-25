import numpy as np
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded, repetitions
from ssp_worker.analyses.bootstrap_interval import (
    bounded_params,
    finite_or_none,
    interval,
)
from ssp_worker.analyses.montecarlo import CHUNK_CELLS, block_index, block_length
from ssp_worker.headline import Frame, drawdowns, frame_of, observed, ratios
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import NO_RATE_DEDUCTED

NAME = "scorecard"
NET = f"{NAME}.net_pnl"
SHARPE = f"{NAME}.sharpe"
CALMAR = f"{NAME}.calmar"
DRAWDOWN = f"{NAME}.max_drawdown"
PSR = f"{NAME}.psr_0"
MIN_TRL = f"{NAME}.min_trl"
SESSIONS = f"{NAME}.sessions"
ENOUGH = f"{NAME}.enough_data"
ITEMS = (NET, SHARPE, CALMAR, DRAWDOWN, PSR, MIN_TRL, SESSIONS, ENOUGH)
REPS = 10_000
FEWEST_DAYS = 11
BOUNDED = ("sharpe", "calmar")
ON_CAPITAL = ("sharpe", "psr_0", "min_trl", "enough_data")
STATED = ("net_pnl", "sharpe", "calmar", "max_drawdown", "psr_0", "min_trl")
UNITS = {
    "net_pnl": "paise",
    "sharpe": "annualised",
    "calmar": "annualised",
    "max_drawdown": "paise",
    "psr_0": "probability",
    "min_trl": "days",
    "sessions": "days",
    "enough_data": "flag",
}
FROM_RUST = (
    "the engine's figure for this view (metrics.json), the worker's own before it"
)
METHOD = {
    "net_pnl": f"the view's net P&L, {FROM_RUST}",
    "sharpe": f"the annualised Sharpe of the daily excess return on capital, {FROM_RUST}; "
    "its interval from a stationary block bootstrap of the session days",
    "calmar": f"the sessions per year times the mean daily net P&L over the maximum "
    f"drawdown, {FROM_RUST}; its interval from a stationary block bootstrap of the "
    "session days",
    "max_drawdown": f"the deepest fall of the equity from its peak, {FROM_RUST}",
    "psr_0": f"the probability that the true Sharpe is above zero, {FROM_RUST}",
    "min_trl": "the days a Sharpe this size needs before its probability above zero "
    f"reaches 95%, {FROM_RUST}",
    "sessions": "the session days the view counts, its days with a known status",
    "enough_data": "whether the days run reach the minimum track record length",
}
RULE = (
    "enough once the days run reach the minimum track record length, the days a "
    "Sharpe this size needs before the probability that it is above zero reaches "
    "95%; a Sharpe at or below zero is never enough"
)
SAMPLING = (
    "whole session days drawn in stationary blocks, Politis–White mean block length, "
    "so a run of losing days stays together"
)
UNKNOWN_DAY = "a day of unknown P&L"
OTHERWISE = "undefined on these days"
FLAT = "the daily net P&L does not vary"
ONE_VALUE = "the resamples give one value or none, so no interval"
NO_EDGE = "no positive Sharpe to confirm"
NO_LENGTH = "the minimum track record length is undefined for these days"
TABLE = pa.schema(
    [
        ("metric", pa.string()),
        ("value", pa.float64()),
        ("low", pa.float64()),
        ("high", pa.float64()),
        ("n", pa.int64()),
        ("unit", pa.string()),
        ("method", pa.string()),
    ]
)


def stated(view: View, frame: Frame) -> dict:
    found = observed(frame)
    if view.metrics is None:
        return found
    return found | {name: float(view.metrics[name]) for name in STATED}


def figures_of(frame: Frame, index: np.ndarray) -> dict[str, np.ndarray]:
    net = frame.net[index]
    deepest, _ = drawdowns(net)
    sessions = np.nan if frame.sessions is None else frame.sessions
    with np.errstate(divide="ignore", invalid="ignore"):
        calmar = sessions * net.mean(axis=1) / deepest
        sharpe = ratios(frame, index)["sharpe"]
    return {"sharpe": sharpe, "calmar": calmar}


def resampled(frame: Frame, block: float, reps: int, rng) -> dict[str, np.ndarray]:
    size = len(frame.net)
    rows = max(1, CHUNK_CELLS // size)
    chunks = [
        figures_of(frame, block_index(size, block, min(rows, reps - start), rng))
        for start in range(0, reps, rows)
    ]
    return {name: np.concatenate([chunk[name] for chunk in chunks]) for name in BOUNDED}


def leave_one_out(frame: Frame) -> dict[str, np.ndarray]:
    days = np.arange(len(frame.net))
    return figures_of(frame, np.stack([np.delete(days, day) for day in days]))


def why_no_interval(frame: Frame) -> str | None:
    if np.isnan(frame.net).any():
        return UNKNOWN_DAY
    if len(frame.net) < FEWEST_DAYS:
        return f"fewer than {FEWEST_DAYS} days: {len(frame.net)}"
    return FLAT if np.ptp(frame.net) == 0 else None


def needs_of(name: str, frame: Frame) -> str | None:
    return "capital" if name in ON_CAPITAL and frame.excess is None else None


def plain_item(name: str, frame: Frame, value: float, params: dict) -> dict:
    needs = needs_of(name, frame)
    if needs is None and not np.isfinite(value):
        params = params | {"reason": params.get("reason", OTHERWISE)}
    return item(value, len(frame.net), UNITS[name], METHOD[name], params, needs=needs)


def bounded_item(name, frame, value, found, seeded, params) -> dict:
    values, jackknife = found
    ci, method, defined = interval(values, value, jackknife)
    said = params | {"interval": method, "replicates": defined, "sampling": SAMPLING}
    shown, said = bounded_params(said, values, ci)
    needs = needs_of(name, frame)
    if needs is None and not np.isfinite(value):
        said |= {"reason": OTHERWISE}
    elif needs is None and shown is None and "unbounded" not in said:
        said |= {"reason": ONE_VALUE}
    return item(
        value,
        len(frame.net),
        UNITS[name],
        METHOD[name],
        said,
        ci=shown,
        seed=seeded.seed,
        needs=needs,
    )


def interval_items(frame, values, seeded, reps, extra) -> dict:
    reason = why_no_interval(frame)
    if reason is not None:
        return {
            name: plain_item(
                name, frame, values[name], extra[name] | {"reason": reason}
            )
            for name in BOUNDED
        }
    block = block_length(frame.net)
    drawn = resampled(frame, block, reps, seeded.rng)
    jackknife = leave_one_out(frame)
    return {
        name: bounded_item(
            name,
            frame,
            values[name],
            (drawn[name], jackknife[name]),
            seeded,
            extra[name] | {"block": block, "reps": reps},
        )
        for name in BOUNDED
    }


def enough_item(frame: Frame, values: dict) -> dict:
    days, trl, sharpe = len(frame.net), values["min_trl"], values["sharpe"]
    params = {"rule": RULE, "days_run": days}
    if frame.excess is None:
        return plain_item("enough_data", frame, np.nan, params)
    if np.isfinite(trl):
        return plain_item("enough_data", frame, float(days >= trl), params)
    if np.isfinite(sharpe) and sharpe <= 0:
        return plain_item("enough_data", frame, 0.0, params | {"reading": NO_EDGE})
    return plain_item("enough_data", frame, np.nan, params | {"reason": NO_LENGTH})


def label_of(frame: Frame) -> dict:
    if frame.excess is None or frame.deducted:
        return {}
    return {"label": NO_RATE_DEDUCTED}


def scored(frame: Frame, values: dict, seeded: Seeded, reps: int) -> dict:
    days = len(frame.net)
    extra = {"sharpe": label_of(frame), "calmar": {"sessions": days}}
    found = interval_items(frame, values, seeded, reps, extra)
    for name in ("net_pnl", "max_drawdown", "psr_0"):
        found[name] = plain_item(name, frame, values[name], {})
    found["min_trl"] = plain_item(
        "min_trl", frame, values["min_trl"], {"days_run": days}
    )
    found["sessions"] = plain_item("sessions", frame, float(days), {})
    found["enough_data"] = enough_item(frame, values)
    return found


def row_of(name: str, found: dict) -> dict:
    low, high = (
        (None, None) if found["ci"] is None else map(finite_or_none, found["ci"])
    )
    return {
        "metric": name,
        "value": found["value"],
        "low": low,
        "high": high,
        "n": found["n"],
        "unit": found["unit"],
        "method": found["method"],
    }


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    reps = repetitions(parameters, NAME, REPS)
    frame = frame_of(view)
    if not len(frame.net):
        return Output(items={})
    found = scored(frame, stated(view, frame), seeded, reps)
    rows = [row_of(name, found[name]) for name in UNITS]
    return Output(
        items={f"{NAME}.{name}": found[name] for name in UNITS},
        tables={NAME: pa.Table.from_pylist(rows, schema=TABLE)},
    )


ANALYSIS = Analysis(NAME, ITEMS, (NAME,), (), compute)
