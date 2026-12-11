import itertools
import json
from dataclasses import dataclass

import numpy as np
import plotly.graph_objects as go
import pyarrow as pa

from ssp_worker.analyses import plateau as grid
from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.diagnostics import plain_layout
from ssp_worker.figures.lines import lines
from ssp_worker.headline import drawdowns
from ssp_worker.inputs import InputRefused, SweepView, Trial
from ssp_worker.report import explained, item
from ssp_worker.series import PAISE_PER_RUPEE, Days, days_from
from ssp_worker.trials import ranked, score_of

NAME = "walk_forward"
NET = f"{NAME}.net_pnl"
DRAWDOWN = f"{NAME}.max_drawdown"
EFFICIENCY = f"{NAME}.efficiency"
EQUITY = f"{NAME}_equity"
PARAMETERS = f"{NAME}_parameters"
SCATTER = f"{NAME}_scatter"
NET_METHOD = "net P&L of the out-of-sample windows, stitched in order"
DRAWDOWN_METHOD = "maximum drawdown of the stitched out-of-sample equity"
EFFICIENCY_METHOD = (
    "mean daily net P&L out of sample over the same of the trials chosen in sample, "
    "annualised alike"
)
DROPPED = "trades_dropped"
UNSTABLE = "unstable when the in-sample P&L is small"
NO_GAIN = "the in-sample mean is not above zero"
SHORT_WINDOW = 60
SHORT = (
    "the shortest out-of-sample window has {} sessions, under {}: "
    "read the ratio as a note, not a headline"
)
NOTHING_TO_PURGE = "no position outlives a session, so nothing is purged"
PURGED = (
    "everything entered at or after the first spanning trade's decision is held out, "
    "companion legs and later trades too, even those closed inside the in-sample, "
    "and an embargo follows"
)


@dataclass(frozen=True)
class Window:
    number: int
    chosen: Trial
    tested: Trial
    chosen_days: Days
    tested_days: Days


def refuse_leakage(window: Window, trained: list[Trial]) -> None:
    number = window.number
    if window.tested.parameters != window.chosen.parameters:
        raise InputRefused(
            f"walk-forward window {number}: the tested trial's parameters are not "
            "the chosen trial's"
        )
    first = window.tested_days.dates[0]
    latest = max(d for t in trained for d in days_from(t.daily).dates)
    if latest >= first:
        raise InputRefused(
            f"walk-forward window {number}: an in-sample day, {latest}, is not "
            f"before the first tested day, {first}"
        )


def refuse_overlap(windows: list[Window]) -> None:
    for earlier, later in itertools.pairwise(windows):
        if earlier.tested_days.dates[-1] >= later.tested_days.dates[0]:
            raise InputRefused(
                f"walk-forward windows {earlier.number} and {later.number} overlap "
                "out of sample"
            )


def has_days(days: Days | None) -> bool:
    return days is not None and bool(days.dates)


def windows_of(sweep: SweepView) -> tuple[list[Window], list[int]]:
    numbers = sorted({t.window for t in sweep.trials if t.window is not None})
    found, incomplete = [], []
    for number in numbers:
        held = [trial for trial in sweep.trials if trial.window == number]
        tested = [trial for trial in held if trial.is_oos is True]
        trained = [trial for trial in held if trial.is_oos is not True]
        order = ranked(trained, sweep.objective)
        tested_days = days_from(tested[0].daily) if len(tested) == 1 else None
        chosen_days = days_from(order[0].daily) if order else None
        if not (has_days(tested_days) and has_days(chosen_days)):
            incomplete.append(number)
            continue
        window = Window(number, order[0], tested[0], chosen_days, tested_days)
        refuse_leakage(window, trained)
        found.append(window)
    found.sort(key=lambda window: window.tested_days.dates[0])
    refuse_overlap(found)
    return found, incomplete


def stitched(windows: list[Window]) -> tuple[list, np.ndarray]:
    dates = [day for window in windows for day in window.tested_days.dates]
    nets = [window.tested_days.net for window in windows]
    return dates, np.concatenate(nets) if nets else np.zeros(0)


def efficiency(windows: list[Window]) -> tuple[float | None, float, float]:
    outside = stitched(windows)[1].mean()
    inside = np.concatenate([window.chosen_days.net for window in windows]).mean()
    value = float(outside / inside) if inside > 0 else None
    return value, float(inside), float(outside)


def marked(windows: list[Window]) -> dict:
    shortest = min(len(window.tested_days.dates) for window in windows)
    found = {"shortest_window_sessions": shortest}
    if shortest < SHORT_WINDOW:
        found["short_windows"] = SHORT.format(shortest, SHORT_WINDOW)
    return found


def row_of(window: Window, objective: str) -> dict:
    return {
        "window": window.number,
        "chosen_trial": window.chosen.index,
        "tested_trial": window.tested.index,
        "in_sample_objective": score_of(window.chosen, objective),
        "out_of_sample_objective": score_of(window.tested, objective),
        "out_of_sample_net_pnl": float(window.tested_days.net.sum()),
        DROPPED: window.tested.metrics.get(DROPPED),
        "parameters": json.dumps(window.tested.parameters, sort_keys=True),
    }


def table_of(rows: list[dict]) -> pa.Table:
    schema = pa.schema(
        [
            ("window", pa.int32()),
            ("chosen_trial", pa.int32()),
            ("tested_trial", pa.int32()),
            ("in_sample_objective", pa.float64()),
            ("out_of_sample_objective", pa.float64()),
            ("out_of_sample_net_pnl", pa.float64()),
            (DROPPED, pa.int64()),
            ("parameters", pa.string()),
        ]
    )
    return pa.Table.from_pylist(rows, schema=schema)


def boundary(day: str) -> dict:
    line = {"type": "line", "yref": "paper", "x0": day, "x1": day, "y0": 0, "y1": 1}
    return line | {"line": {"color": "#7f7f7f", "dash": "dot"}}


def equity_figure(windows: list[Window], dates: list, nets: np.ndarray) -> go.Figure:
    starts = [
        boundary(window.tested_days.dates[0].isoformat())
        for window in windows[1:]
        if window.tested_days.dates
    ]
    return lines(
        [day.isoformat() for day in dates],
        {"out of sample": (np.cumsum(nets) / PAISE_PER_RUPEE).tolist()},
        "Stitched out-of-sample equity",
        "session",
        "₹",
        starts,
    )


def parameters_figure(windows: list[Window]) -> go.Figure:
    names = sorted({name for w in windows for name in w.tested.parameters})
    numbers = [window.number for window in windows]
    return lines(
        numbers,
        {
            name: [window.tested.parameters.get(name) for window in windows]
            for name in names
        },
        "The parameters chosen in each window",
        "window",
        "value",
        labels=("x",),
    )


def scatter_figure(rows: list[dict], objective: str) -> go.Figure:
    return go.Figure(
        go.Scatter(
            x=[row["in_sample_objective"] for row in rows],
            y=[row["out_of_sample_objective"] for row in rows],
            mode="markers",
            text=[f"window {row['window']}" for row in rows],
        ),
        layout=plain_layout(
            f"{objective} in sample against out of sample, each window",
            "in sample",
            "out of sample",
        ),
    )


def dropped_of(windows: list[Window], incomplete: list[int]) -> int | None:
    counts = [window.tested.metrics.get(DROPPED) for window in windows]
    if incomplete or not counts or None in counts:
        return None
    return sum(counts)


def purge_of(sweep: SweepView, dropped: int | None) -> dict:
    if sweep.embargo is None:
        return {}
    reading = PURGED if sweep.embargo else NOTHING_TO_PURGE
    return {"embargo_sessions": sweep.embargo, "purge": reading, DROPPED: dropped}


def unknown(reason: str, incomplete: list[int], purge: dict) -> dict:
    params = {"reason": reason, "incomplete_windows": incomplete} | purge
    return {
        NET: item(None, 0, "paise", NET_METHOD, params),
        DRAWDOWN: item(None, 0, "paise", DRAWDOWN_METHOD, params),
        EFFICIENCY: item(None, 0, "ratio", EFFICIENCY_METHOD, params),
    }


def mapped(sweep: SweepView, windows: list[Window]):
    return grid.plateau(sweep, {window.number: window.chosen for window in windows})


def compute(sweep: SweepView, seeded: Seeded, parameters: dict) -> Output:
    windows, incomplete = windows_of(sweep)
    purge = purge_of(sweep, dropped_of(windows, incomplete))
    if not windows:
        reason = "no window with a chosen and a tested trial"
        items = unknown(reason, incomplete, purge)
        return Output(items=items | {grid.PLATEAU: grid.unknown(reason)})
    plateau, grid_tables, grid_figures = mapped(sweep, windows)
    if not all(w.tested_days.known and w.chosen_days.known for w in windows):
        items = unknown("a day of unknown P&L", incomplete, purge)
        return Output(items | {grid.PLATEAU: plateau}, grid_tables, grid_figures)
    rows = [row_of(window, sweep.objective) for window in windows]
    tables = {NAME: table_of(rows)} | grid_tables
    figures = {
        PARAMETERS: parameters_figure(windows),
        SCATTER: scatter_figure(rows, sweep.objective),
    } | grid_figures
    if incomplete:
        reason = f"windows {incomplete} are incomplete, so the totals are unknown"
        items = unknown(reason, incomplete, purge)
        return Output(items | {grid.PLATEAU: plateau}, tables, figures)
    dates, nets = stitched(windows)
    ratio, inside, outside = efficiency(windows)
    params = {"windows": len(windows), "incomplete_windows": incomplete} | purge
    ratio_params = params | marked(windows)
    ratio_params |= {
        "in_sample_mean": inside,
        "out_of_sample_mean": outside,
        "reading": UNSTABLE,
    }
    return Output(
        items={
            NET: item(float(nets.sum()), len(nets), "paise", NET_METHOD, params),
            DRAWDOWN: item(
                float(drawdowns(nets[None, :])[0][0]),
                len(nets),
                "paise",
                DRAWDOWN_METHOD,
                params,
            ),
            EFFICIENCY: item(
                ratio,
                len(nets),
                "ratio",
                EFFICIENCY_METHOD,
                explained(ratio_params, ratio, NO_GAIN),
            ),
            grid.PLATEAU: plateau,
        },
        tables=tables,
        figures={EQUITY: equity_figure(windows, dates, nets)} | figures,
    )


ANALYSIS = Analysis(
    NAME,
    (NET, DRAWDOWN, EFFICIENCY, grid.PLATEAU),
    (NAME, grid.TABLE),
    (EQUITY, PARAMETERS, SCATTER),
    compute,
)
