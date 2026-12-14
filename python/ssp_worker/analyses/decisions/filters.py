import math

import numpy as np
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.decisions.drawn import drawn, mean_bars
from ssp_worker.analyses.decisions.held import Book, book_of
from ssp_worker.analyses.decisions.stats import grouped, table
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import NEEDS_MARKET, WARM_UP_SESSIONS, Market, market_of

NAME = "filters"
IV = f"{NAME}.iv_percentile"
GAP = f"{NAME}.gap_size"
MIN_SESSIONS = 20
QUARTERS = ("0-25", "25-50", "50-75", "75-100")
GAPS = ("small", "mid", "large")
METHODS = {
    IV: (
        "positions by the percentile of the day's opening ATM IV among the closing "
        "ATM IVs of up to 120 earlier sessions, at least 20"
    ),
    GAP: (
        "positions by the third of the day's opening gap, open against the previous "
        "close in either direction, among up to 120 earlier sessions' gaps, at least 20"
    ),
}
BREAKDOWNS = {IV: "iv_percentile", GAP: "gap_size"}
ORDERS = {IV: QUARTERS, GAP: GAPS}
GROUP_KEYS = (("breakdown", pa.string()), ("bucket", pa.string()))
TITLES = {
    IV: ("Net P&L per position by IV percentile at the open", "ATM IV percentile"),
    GAP: ("Net P&L per position by the size of the opening gap", "opening gap"),
}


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


def gaps_of(market: Market) -> np.ndarray:
    closes = np.concatenate([[np.nan], market.spot_close[:-1]])
    return np.abs(market.spot_open / closes - 1)


def labels_by_day(market: Market) -> dict:
    gaps = gaps_of(market)
    labelled = {}
    for place, day in enumerate(market.dates):
        labelled[day] = {
            IV: iv_label(market, place),
            GAP: tercile(float(gaps[place]), earlier(gaps, place), GAPS),
        }
    return labelled


def unknown(book: Book) -> Output:
    n = len(book.held)
    return Output(
        items={
            key: item(None, n, "positions", METHODS[key], needs=NEEDS_MARKET)
            for key in METHODS
        }
    )


def labels_of(market: Market, held: list) -> dict:
    labelled = labels_by_day(market)
    return {
        key: [labelled.get(row.entry_date, {}).get(key) for row in held]
        for key in BREAKDOWNS
    }


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    book = book_of(view)
    market = market_of(view)
    if market is None:
        return unknown(book)
    held, nets = list(book.held), book.nets
    labelled = labels_of(market, held)
    params = {"warm_up_sessions": market.warm_up}
    rows, items, figures = [], {}, {}
    for key, breakdown in BREAKDOWNS.items():
        labels = labelled[key]
        found = grouped({"breakdown": breakdown}, labels, held, nets, ORDERS[key])
        rows += found
        placed = sum(1 for label in labels if label is not None)
        items[key] = item(placed, len(held), "positions", METHODS[key], params)
        title, axis = TITLES[key]
        figures[f"{NAME}_{breakdown}"] = mean_bars({None: found}, title, axis)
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
