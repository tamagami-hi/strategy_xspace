import math

import numpy as np
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.decisions.drawn import drawn, mean_bars
from ssp_worker.analyses.decisions.held import Book, book_of
from ssp_worker.analyses.decisions.stats import grouped, table
from ssp_worker.hold_variance import causes, holds_of, spread_of
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import NEEDS_MARKET, WARM_UP_SESSIONS, Market, market_of

NAME = "filters"
IV = f"{NAME}.iv_percentile"
SPREAD = f"{NAME}.iv_minus_realised"
GAP = f"{NAME}.gap_size"
SHAPE = f"{NAME}.day_shape"
MIN_SESSIONS = 20
QUARTERS = ("0-25", "25-50", "50-75", "75-100")
GAPS = ("small", "mid", "large")
SHAPES = ("range", "mixed", "trend")
METHODS = {
    IV: (
        "positions by the percentile of the day's opening ATM IV among the closing "
        "ATM IVs of up to 120 earlier sessions, at least 20"
    ),
    GAP: (
        "positions by the third of the day's opening gap, open against the previous "
        "close in either direction, among up to 120 earlier sessions' gaps, at least 20"
    ),
    SHAPE: (
        "positions by the third of the day's net move over its realised spread, "
        "|ln(close / open)| / sqrt(realised_var_1s), among up to 120 earlier "
        "sessions', at least 20"
    ),
    SPREAD: (
        "positions by the quarter of the percentile of each one's ATM IV at its "
        "entry second less the volatility realised over its hold, on the IV's "
        "calendar basis, among up to 120 earlier positions' that had ended by its "
        "entry, at least 20"
    ),
}
BREAKDOWNS = {
    IV: "iv_percentile",
    GAP: "gap_size",
    SHAPE: "day_shape",
    SPREAD: "iv_minus_realised",
}
ORDERS = {IV: QUARTERS, GAP: GAPS, SHAPE: SHAPES, SPREAD: QUARTERS}
TITLES = {
    IV: ("Net P&L per position by IV percentile at the open", "ATM IV percentile"),
    GAP: ("Net P&L per position by the size of the opening gap", "opening gap"),
    SHAPE: ("Net P&L per position by the shape of the day", "the day's shape"),
    SPREAD: (
        "Net P&L per position by its IV less the volatility realised over its hold",
        "IV less realised",
    ),
}
AT_THE_EXIT = (
    "a position's IV less realised is known only at its exit: it describes the "
    "hold and cannot filter an entry"
)
AT_THE_CLOSE = (
    "the day's shape is known only at the close: it describes the day and cannot "
    "filter an entry"
)
EVENT_DAYS = "event days unknown: the view's files mark no event day"


def nearest_rank(ordered: list, numerator: int) -> float:
    return ordered[math.ceil(len(ordered) * numerator / 3) - 1]


def tercile(value: float, history: list, names: tuple) -> str | None:
    if len(history) < MIN_SESSIONS or math.isnan(value):
        return None
    ordered = sorted(history)
    lower, upper = nearest_rank(ordered, 1), nearest_rank(ordered, 2)
    if value <= lower:
        return names[0]
    return names[2] if value > upper else names[1]


def percentile_bucket(share: float) -> str:
    return QUARTERS[min(int(share * len(QUARTERS)), len(QUARTERS) - 1)]


def earlier(values: np.ndarray, place: int) -> list:
    window = values[max(0, place - WARM_UP_SESSIONS) : place]
    return [float(value) for value in window if not math.isnan(value)]


def quarter(value: float, history: list) -> str | None:
    if len(history) < MIN_SESSIONS or math.isnan(value):
        return None
    share = sum(1 for found in history if found <= value) / len(history)
    return percentile_bucket(share)


def iv_label(market: Market, place: int) -> str | None:
    return quarter(float(market.iv_open[place]), earlier(market.iv_close, place))


def shape_ratio(spot_open: float, spot_close: float, variance: float) -> float:
    if not (spot_open > 0 and spot_close > 0 and variance > 0):
        return math.nan
    return abs(math.log(spot_close / spot_open)) / math.sqrt(variance)


def series_of(market: Market) -> dict:
    closes = np.concatenate([[np.nan], market.spot_close[:-1]])
    gaps = np.abs(market.spot_open / closes - 1)
    shapes = [
        shape_ratio(*values)
        for values in zip(market.spot_open, market.spot_close, market.realised_var)
    ]
    return {GAP: gaps, SHAPE: np.asarray(shapes, dtype=np.float64)}


def labels_by_day(market: Market) -> dict:
    found = series_of(market)
    labelled = {}
    for place, day in enumerate(market.dates):
        labelled[day] = {
            IV: iv_label(market, place),
            GAP: tercile(float(found[GAP][place]), earlier(found[GAP], place), GAPS),
            SHAPE: tercile(
                float(found[SHAPE][place]), earlier(found[SHAPE], place), SHAPES
            ),
        }
    return labelled


def spread_labels(view: View) -> tuple[list, dict]:
    holds = holds_of(view)
    spreads = [spread_of(hold) for hold in holds]
    ended = sorted(
        (hold.exit_ts, value)
        for hold, value in zip(holds, spreads)
        if not math.isnan(value)
    )
    labels = []
    for hold, value in zip(holds, spreads):
        history = [found for exit_ts, found in ended if exit_ts <= hold.entry_ts]
        labels.append(quarter(value, history[-WARM_UP_SESSIONS:]))
    return labels, causes(holds)


def unknown(book: Book) -> Output:
    n = len(book.held)
    return Output(
        items={
            key: item(None, n, "positions", METHODS[key], needs=NEEDS_MARKET)
            for key in METHODS
        }
    )


def params_of(key: str, market: Market) -> dict:
    params = {"warm_up_sessions": market.warm_up}
    if key == SHAPE:
        params |= {"reading": AT_THE_CLOSE}
    if key != IV:
        params |= {"event_days": EVENT_DAYS}
    return params


def labels_of(view: View, market: Market, held: list) -> tuple[dict, dict]:
    labelled = labels_by_day(market)
    spreads, unread = spread_labels(view)
    found = {
        key: [labelled.get(row.entry_date, {}).get(key) for row in held]
        for key in (IV, GAP, SHAPE)
    }
    params = {key: params_of(key, market) for key in (IV, GAP, SHAPE)}
    params[SPREAD] = {"reading": AT_THE_EXIT, "unknown": unread}
    return found | {SPREAD: spreads}, params


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    book = book_of(view)
    market = market_of(view)
    if market is None:
        return unknown(book)
    held, nets = list(book.held), book.nets
    labelled, params = labels_of(view, market, held)
    rows, items, figures = [], {}, {}
    for key, breakdown in BREAKDOWNS.items():
        labels = labelled[key]
        found = grouped({"breakdown": breakdown}, labels, held, nets, ORDERS[key])
        rows += found
        placed = sum(1 for label in labels if label is not None)
        items[key] = item(placed, len(held), "positions", METHODS[key], params[key])
        title, axis = TITLES[key]
        figures[f"{NAME}_{breakdown}"] = mean_bars({None: found}, title, axis)
    keys = (("breakdown", pa.string()), ("bucket", pa.string()))
    return Output(items=items, tables={NAME: table(rows, keys)}, figures=drawn(figures))


ANALYSIS = Analysis(
    NAME,
    tuple(METHODS),
    (NAME,),
    tuple(f"{NAME}_{breakdown}" for breakdown in BREAKDOWNS.values()),
    compute,
)
