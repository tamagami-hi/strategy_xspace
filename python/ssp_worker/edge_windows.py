import math
from datetime import date

import numpy as np
import plotly.graph_objects as go
from numpy.lib.stride_tricks import sliding_window_view

from ssp_worker.figures.diagnostics import labelled, plain_layout
from ssp_worker.headline import drawdowns
from ssp_worker.mean_interval import day_interval
from ssp_worker.report import known, known_list
from ssp_worker.series import PAISE_PER_RUPEE, Days, Trades
from ssp_worker.trading_clock import MS_PER_SECOND, ist_date

NEVER = date.max.toordinal()
ROLLING = "rolling"
EXPANDING = "expanding"
SHADES = {ROLLING: "#1f77b4", EXPANDING: "#7f7f7f"}
BAND = {ROLLING: "rgba(31, 119, 180, 0.15)", EXPANDING: "rgba(127, 127, 127, 0.15)"}


def unknown_path(size: int) -> np.ndarray:
    return np.full(size, np.nan)


def placed(found: np.ndarray, window: int, size: int) -> np.ndarray:
    path = unknown_path(size)
    path[window - 1 :] = np.where(np.isfinite(found), found, np.nan)
    return path


def sharpe_path(excess: np.ndarray, window: int, per_year: float) -> np.ndarray:
    if len(excess) < window:
        return unknown_path(len(excess))
    windows = sliding_window_view(excess, window)
    flat = np.ptp(windows, axis=1) == 0
    with np.errstate(divide="ignore", invalid="ignore"):
        found = windows.mean(axis=1) / windows.std(axis=1, ddof=1)
    found = np.where(flat, np.nan, found * math.sqrt(per_year))
    return placed(found, window, len(excess))


def calmar_path(net: np.ndarray, window: int, per_year: float | None) -> np.ndarray:
    if per_year is None or len(net) < window:
        return unknown_path(len(net))
    windows = sliding_window_view(net, window)
    deepest, _ = drawdowns(windows)
    with np.errstate(divide="ignore", invalid="ignore"):
        found = per_year * windows.mean(axis=1) / deepest
    return placed(np.where(deepest > 0, found, np.nan), window, len(net))


def interval_of(values: np.ndarray, dates: np.ndarray) -> dict:
    mean, low, high = day_interval(values, dates)
    return {"positions": len(values), "mean": mean, "low": low, "high": high}


def closing_sessions(days: Days, trades: Trades) -> np.ndarray:
    sessions = np.array([day.toordinal() for day in days.dates], dtype=np.int64)
    exits = trades.entry_ts + trades.holding_seconds * MS_PER_SECOND
    closed = [ist_date(ts).toordinal() if np.isfinite(ts) else NEVER for ts in exits]
    return np.searchsorted(sessions, np.asarray(closed, dtype=np.int64), side="left")


def not_closed(days: Days, trades: Trades) -> int:
    return int((closing_sessions(days, trades) >= len(days.dates)).sum())


def position_rows(days: Days, trades: Trades, window: int) -> list[dict]:
    session = closing_sessions(days, trades)
    order = np.argsort(session, kind="stable")
    order = order[session[order] < len(days.dates)]
    session, values = session[order], trades.net[order]
    dates = np.asarray(trades.dates, dtype=object)[order]
    return [
        windowed(day, end, window, session, values, dates)
        for end, day in enumerate(days.dates)
    ]


def windowed(day, end: int, window: int, session, values, dates) -> dict:
    upto = int(np.searchsorted(session, end, side="right"))
    whole = interval_of(values[:upto], dates[:upto])
    if end < window - 1:
        recent = dict.fromkeys(whole)
    else:
        start = int(np.searchsorted(session, end - window + 1, side="left"))
        recent = interval_of(values[start:upto], dates[start:upto])
    return (
        {"date": day}
        | {f"{ROLLING}_{key}": value for key, value in recent.items()}
        | {f"{EXPANDING}_{key}": value for key, value in whole.items()}
    )


def band(x: list, low: list, high: list, side: str, name: str) -> go.Scatter:
    shown = [(at, lo, hi) for at, lo, hi in zip(x, low, high) if None not in (lo, hi)]
    steps = [at for at, _, _ in shown]
    return go.Scatter(
        x=steps + steps[::-1],
        y=[hi for _, _, hi in shown] + [lo for _, lo, _ in shown][::-1],
        fill="toself",
        fillcolor=BAND[side],
        line={"width": 0},
        hoverinfo="skip",
        name=f"{name}, likely range",
    )


def in_rupees(values: list) -> list:
    return [None if value is None else value / PAISE_PER_RUPEE for value in values]


def means_figure(rows: list[dict], names: dict, title: str, unit: str) -> go.Figure:
    x = [row["date"].isoformat() for row in rows]
    traces = []
    for side, name in names.items():
        low = in_rupees([row[f"{side}_low"] for row in rows])
        high = in_rupees([row[f"{side}_high"] for row in rows])
        mean = in_rupees([row[f"{side}_mean"] for row in rows])
        traces.append(band(x, low, high, side, name))
        line = {"color": SHADES[side], "width": 2}
        traces.append(go.Scatter(x=x, y=mean, mode="lines", name=name, line=line))
    layout = labelled(plain_layout(title, "trading day", unit), "x")
    figure = go.Figure(traces, layout=layout)
    return figure.update_xaxes(categoryorder="array", categoryarray=x)


def paths_figure(dates, paths: dict, title: str, unit: str) -> go.Figure:
    x = [day.isoformat() for day in dates]
    traces = [
        go.Scatter(x=x, y=known_list(path), mode="lines", name=name)
        for name, path in paths.items()
        if np.isfinite(path).any()
    ]
    layout = labelled(plain_layout(title, "trading day", unit), "x")
    return go.Figure(traces, layout=layout)


def last_of(path: np.ndarray) -> float | None:
    return known(float(path[-1])) if len(path) else None
