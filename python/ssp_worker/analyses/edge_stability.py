import numpy as np
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.edge_windows import (
    EXPANDING,
    ROLLING,
    calmar_path,
    last_of,
    means_figure,
    not_closed,
    paths_figure,
    position_rows,
    sharpe_path,
    unknown_path,
)
from ssp_worker.figures.lines import drawn
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import POSITIONS as TRADES
from ssp_worker.series import Days, days_of, excess_returns, trades_of

NAME = "edge_stability"
WINDOWS = (20, 60)
SHORTEST = WINDOWS[0]
MEAN_20 = f"{NAME}.mean_per_position_{SHORTEST}"
SHARPE_20, SHARPE_60 = (f"{NAME}.sharpe_{window}" for window in WINDOWS)
CALMAR_20, CALMAR_60 = (f"{NAME}.calmar_{window}" for window in WINDOWS)
SHARPES = dict(zip(WINDOWS, (SHARPE_20, SHARPE_60)))
CALMARS = dict(zip(WINDOWS, (CALMAR_20, CALMAR_60)))
POSITIONS = f"{NAME}_positions"
RATIOS = f"{NAME}_ratios"
SHARPE_FIGURE = f"{NAME}_sharpe"
CALMAR_FIGURE = f"{NAME}_calmar"
UNIT = "annualised"
UNKNOWN_DAY = "a day of unknown P&L"
NO_SESSIONS = "the run has no sessions per year"
FLAT = "the days do not vary"
NO_FALL = "the equity never fell below its peak"
NOT_CLOSED = "not closed by the last session"
MEAN_METHOD = (
    f"the mean net P&L of the {{counted}} closed in the last {SHORTEST} sessions, "
    "each counted on the session of its exit, when its net is known, with its "
    "Student 95% interval clustered by entry day"
)
SHARPE_METHOD = (
    "the annualised Sharpe of the daily net P&L over the capital, less the "
    "risk-free rate in force where the run has one, over the last {window} sessions"
)
CALMAR_METHOD = (
    "the sessions per year times the mean daily net P&L over the maximum drawdown, "
    "over the last {window} sessions"
)
POSITION_COLUMNS = [
    (f"{side}_{key}", kind)
    for side in (ROLLING, EXPANDING)
    for key, kind in (
        ("positions", pa.int64()),
        ("mean", pa.float64()),
        ("low", pa.float64()),
        ("high", pa.float64()),
    )
]


def singular(counted: str, count: int) -> str:
    return counted if count != 1 else counted.removesuffix("s")


def fewer(window: int) -> str:
    return f"fewer than {window} sessions"


def counted_unit(counted: str) -> str:
    return f"paise per {counted.removesuffix('s')}"


def mean_item(rows: list[dict], counted: str, reason: str | None, left: int) -> dict:
    last = rows[-1] if rows and reason is None else {}
    mean, low, high = (last.get(f"{ROLLING}_{key}") for key in ("mean", "low", "high"))
    params = {"counted": counted, "window": SHORTEST}
    if left:
        params["not_closed"] = f"{left} {singular(counted, left)} {NOT_CLOSED}"
    if mean is None:
        params["reason"] = (
            reason or f"no {counted} closed in the last {SHORTEST} sessions"
        )
    ci = None if None in (low, high) else [low, high]
    n = last.get(f"{ROLLING}_positions") or 0
    method = MEAN_METHOD.format(counted=counted)
    return item(mean, n, counted_unit(counted), method, params, ci=ci)


def sharpe_item(window: int, path, view: View, excess, reason: str | None) -> dict:
    method = SHARPE_METHOD.format(window=window)
    params = {"window": window}
    if excess is not None:
        params["rate_deducted"] = excess.deducted
    value = None if reason else last_of(path)
    if value is None and reason is None:
        if view.record["capital_paise"] is None:
            return item(None, window, UNIT, method, params, needs="capital")
        reason = NO_SESSIONS if view.record["sessions_per_year"] is None else FLAT
    if value is None:
        params["reason"] = reason
    return item(value, window, UNIT, method, params)


def calmar_item(window: int, path, per_year, reason: str | None) -> dict:
    params = {"window": window}
    value = None if reason else last_of(path)
    if value is None:
        params["reason"] = reason or (NO_SESSIONS if per_year is None else NO_FALL)
    return item(value, window, UNIT, CALMAR_METHOD.format(window=window), params)


def ratio_paths(days: Days, view: View, excess) -> tuple[dict, dict]:
    per_year = view.record["sessions_per_year"]
    size = len(days.net)
    sharpes = {
        window: unknown_path(size)
        if excess is None
        else sharpe_path(excess.values, window, per_year)
        for window in WINDOWS
    }
    calmars = {window: calmar_path(days.net, window, per_year) for window in WINDOWS}
    return sharpes, calmars


def items_of(days: Days, view: View, rows: list[dict], counted: str) -> dict:
    excess = excess_returns(days, view.record)
    sharpes, calmars = ratio_paths(days, view, excess)
    paths = (excess, sharpes, calmars)
    return mean_and_ratios(days, view, (rows, 0), counted, paths)


def mean_and_ratios(days: Days, view: View, placed, counted: str, paths) -> dict:
    excess, sharpes, calmars = paths
    rows, left = placed
    per_year = view.record["sessions_per_year"]
    whole = None if days.known else UNKNOWN_DAY
    found = {MEAN_20: mean_item(rows, counted, whole or short(days, SHORTEST), left)}
    for window in WINDOWS:
        reason = whole or short(days, window)
        found[SHARPES[window]] = sharpe_item(
            window, sharpes[window], view, excess, reason
        )
        found[CALMARS[window]] = calmar_item(window, calmars[window], per_year, reason)
    return found


def short(days: Days, window: int) -> str | None:
    return fewer(window) if len(days.net) < window else None


def tables_of(days: Days, rows: list[dict], sharpes: dict, calmars: dict) -> dict:
    positions = pa.table(
        {"date": pa.array(list(days.dates), pa.date32())}
        | {
            name: pa.array([row[name] for row in rows], kind)
            for name, kind in POSITION_COLUMNS
        }
    )
    ratios = {"date": pa.array(list(days.dates), pa.date32())}
    for window in WINDOWS:
        for name, path in (
            (f"sharpe_{window}", sharpes),
            (f"calmar_{window}", calmars),
        ):
            values = [
                None if np.isnan(value) else float(value) for value in path[window]
            ]
            ratios[name] = pa.array(values, pa.float64())
    return {POSITIONS: positions, RATIOS: pa.table(ratios)}


def figures_of(days: Days, rows: list[dict], sharpes, calmars, counted: str) -> dict:
    names = {ROLLING: f"each {SHORTEST} days", EXPANDING: "every day so far"}
    noun = "trade" if counted == TRADES else "leg"
    title = f"The average {noun} over each {SHORTEST} days and over every day so far"
    windows = " and ".join(str(window) for window in WINDOWS)
    return drawn(
        {
            POSITIONS: means_figure(rows, names, title, f"₹ for an average {noun}"),
            SHARPE_FIGURE: paths_figure(
                days.dates,
                {f"each {window} days": sharpes[window] for window in WINDOWS},
                f"The Sharpe ratio over each {windows} days",
                "Sharpe ratio",
            ),
            CALMAR_FIGURE: paths_figure(
                days.dates,
                {f"each {window} days": calmars[window] for window in WINDOWS},
                f"The Calmar ratio over each {windows} days",
                "Calmar ratio",
            ),
        }
    )


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    days, trades = days_of(view), trades_of(view)
    if len(days.net) < SHORTEST:
        return Output(items=items_of(days, view, [], trades.counted))
    rows = position_rows(days, trades, SHORTEST)
    excess = excess_returns(days, view.record)
    sharpes, calmars = ratio_paths(days, view, excess)
    paths = (excess, sharpes, calmars)
    placed = (rows, not_closed(days, trades))
    return Output(
        items=mean_and_ratios(days, view, placed, trades.counted, paths),
        tables=tables_of(days, rows, sharpes, calmars),
        figures=figures_of(days, rows, sharpes, calmars, trades.counted),
    )


ANALYSIS = Analysis(
    NAME,
    (MEAN_20, SHARPE_20, SHARPE_60, CALMAR_20, CALMAR_60),
    (POSITIONS, RATIOS),
    (POSITIONS, SHARPE_FIGURE, CALMAR_FIGURE),
    compute,
)
