import numpy as np
import plotly.graph_objects as go
import pyarrow as pa

from ssp_worker.figures.diagnostics import plain_layout
from ssp_worker.hold_variance import (
    Hold,
    causes,
    holds_of,
    iv_less_realised,
    premium,
)
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import trades_of

NAME = "options"
SPREAD_HOLD = f"{NAME}.iv_minus_realised_hold"
PREMIUM_HOLD = f"{NAME}.variance_premium_hold"
HELD = f"{NAME}_variance_premium"
ANNUALISED = "annualised"
DAY_MS = 86_400_000
HOLD_BASIS = (
    "365 calendar days, the IV's own: implied variance over a hold is IV² times "
    "its calendar time over 365 days; the realised variance over it is each "
    "session's 1-second realised variance times the share of that session held, "
    "plus the squared log move of the spot over each night held, close to the "
    "next open"
)
PREMIUM_METHOD = (
    "per position, the ATM IV at its entry second (the smile's IV at the forward) "
    "squared over the hold, "
    "less the variance realised over the same hold; the run's figure is their sum "
    "over the years held: ex post, for evaluation only"
)
SPREAD_METHOD = (
    "per position, the ATM IV at its entry second less the volatility "
    "realised over its hold on the same basis, weighted by the time held: ex post"
)
NO_TRADE = "the view holds no trade"
SCHEMA = pa.schema(
    [
        ("position", pa.int64()),
        ("entry_ts", pa.int64()),
        ("exit_ts", pa.int64()),
        ("days_held", pa.float64()),
        ("iv", pa.float64()),
        ("implied_variance", pa.float64()),
        ("realised_variance", pa.float64()),
        ("premium", pa.float64()),
        ("iv_minus_realised", pa.float64()),
        ("unknown", pa.string()),
    ]
)


def figure_or_none(value: float) -> float | None:
    return None if value is None or np.isnan(value) else float(value)


def row_of(place: int, hold: Hold) -> dict:
    measured = hold.reason is None
    years = hold.years
    return {
        "position": place + 1,
        "entry_ts": int(hold.entry_ts),
        "exit_ts": None if np.isnan(hold.exit_ts) else int(hold.exit_ts),
        "days_held": figure_or_none((hold.exit_ts - hold.entry_ts) / DAY_MS),
        "iv": figure_or_none(hold.iv),
        "implied_variance": figure_or_none(hold.implied),
        "realised_variance": figure_or_none(hold.realised),
        "premium": (hold.implied - hold.realised) / years if measured else None,
        "iv_minus_realised": float(hold.iv - np.sqrt(hold.realised / years))
        if measured
        else None,
        "unknown": hold.reason,
    }


def held_figure(rows: list[dict], dates: tuple) -> go.Figure | None:
    traces = []
    for name, overnight in (("within a session", False), ("held overnight", True)):
        chosen = [
            (dates[place], row)
            for place, row in enumerate(rows)
            if row["premium"] is not None and (row["days_held"] >= 1) == overnight
        ]
        if chosen:
            traces.append(
                go.Scatter(
                    x=[day.isoformat() for day, _ in chosen],
                    y=[row["premium"] for _, row in chosen],
                    mode="markers",
                    name=name,
                )
            )
    if not traces:
        return None
    layout = plain_layout(
        "Variance premium of each position over its hold, IV's calendar basis",
        "entry",
        ANNUALISED,
    )
    return go.Figure(traces, layout=layout)


def held_item(value, holds: list[Hold], counted: str, method: str) -> dict:
    found = causes(holds)
    params = {"basis": HOLD_BASIS, "counted": counted, "unknown": found}
    if value is None:
        said = "; ".join(
            f"{reason}: {count} of {len(holds)} {counted}"
            for reason, count in found.items()
        )
        params |= {"reason": said or NO_TRADE}
    known = len(holds) - sum(found.values())
    return item(value, known, ANNUALISED, method, params)


def hold_parts(view: View) -> tuple[dict, dict, dict]:
    holds, trades = holds_of(view), trades_of(view)
    counted = trades.counted
    items = {
        PREMIUM_HOLD: held_item(premium(holds), holds, counted, PREMIUM_METHOD),
        SPREAD_HOLD: held_item(iv_less_realised(holds), holds, counted, SPREAD_METHOD),
    }
    if not holds:
        return items, {}, {}
    rows = [row_of(place, hold) for place, hold in enumerate(holds)]
    figure = held_figure(rows, trades.dates)
    tables = {HELD: pa.Table.from_pylist(rows, schema=SCHEMA)}
    return items, tables, {} if figure is None else {HELD: figure}
