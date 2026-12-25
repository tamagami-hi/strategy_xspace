import math

import numpy as np

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.decisions.drawn import drawn, mean_bars
from ssp_worker.analyses.decisions.filters import GROUP_KEYS, earlier, quarter, tercile
from ssp_worker.analyses.decisions.held import Book, book_of
from ssp_worker.analyses.decisions.stats import grouped, table
from ssp_worker.hold_variance import causes, holds_of, spread_of
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import NEEDS_MARKET, WARM_UP_SESSIONS, Market, market_of

NAME = "described"
SHAPE = f"{NAME}.day_shape"
SPREAD = f"{NAME}.iv_minus_realised"
QUARTERS = ("0-25", "25-50", "50-75", "75-100")
SHAPES = ("range", "mixed", "trend")
METHODS = {
    SHAPE: (
        "positions by the third of the day's net move over its realised spread, "
        "|ln(close / open)| / sqrt(realised_var_1s), among up to 120 earlier "
        "sessions', at least 20"
    ),
    SPREAD: (
        "positions by the quarter of the percentile of each one's ATM IV at its "
        "entry second less the volatility realised over its hold, on the hold's "
        "trading-time clock measured up to its entry, among up to 120 earlier "
        "positions' that had ended by its entry, at least 20"
    ),
}
BREAKDOWNS = {SHAPE: "day_shape", SPREAD: "iv_minus_realised"}
ORDERS = {SHAPE: SHAPES, SPREAD: QUARTERS}
TITLES = {
    SHAPE: ("The average trade by the shape of its day", "shape of the day"),
    SPREAD: (
        "The average trade by implied less actual volatility",
        "implied less actual volatility, against earlier trades",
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


NONE_PLACED = {
    SHAPE: "no trade's day has 20 earlier days of known shape to stand against",
    SPREAD: "no trade has 20 earlier trades of known volatility to stand against",
}


def shape_ratio(spot_open: float, spot_close: float, variance: float) -> float:
    if not (spot_open > 0 and spot_close > 0 and variance > 0):
        return math.nan
    return abs(math.log(spot_close / spot_open)) / math.sqrt(variance)


def shapes_by_day(market: Market) -> dict:
    shapes = np.asarray(
        [
            shape_ratio(*values)
            for values in zip(market.spot_open, market.spot_close, market.realised_var)
        ],
        dtype=np.float64,
    )
    return {
        day: tercile(float(shapes[place]), earlier(shapes, place), SHAPES)
        for place, day in enumerate(market.dates)
    }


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


def labels_of(view: View, market: Market, held: list) -> tuple[dict, dict]:
    shapes = shapes_by_day(market)
    spreads, unread = spread_labels(view)
    found = {SHAPE: [shapes.get(row.entry_date) for row in held], SPREAD: spreads}
    params = {
        SHAPE: {"warm_up_sessions": market.warm_up, "reading": AT_THE_CLOSE},
        SPREAD: {"reading": AT_THE_EXIT, "unknown": unread},
    }
    return found, params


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
        said = {"reason": NONE_PLACED[key]} if held and not placed else {}
        items[key] = item(
            placed, len(held), "positions", METHODS[key], params[key] | said
        )
        title, axis = TITLES[key]
        figures[f"{NAME}_{breakdown}"] = mean_bars(
            {None: found}, title, axis, breakdown=breakdown
        )
    return Output(
        items=items, tables={NAME: table(rows, GROUP_KEYS)}, figures=drawn(figures)
    )


ANALYSIS = Analysis(
    NAME,
    tuple(METHODS),
    (NAME,),
    tuple(f"{NAME}_{breakdown}" for breakdown in BREAKDOWNS.values()),
    compute,
)
