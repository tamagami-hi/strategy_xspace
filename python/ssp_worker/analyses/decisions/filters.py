import math
from collections import Counter

import numpy as np
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.decisions.drawn import drawn, mean_bars
from ssp_worker.analyses.decisions.held import Book, Held, book_of
from ssp_worker.analyses.decisions.stats import grouped, table
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import (
    NEEDS_MARKET,
    VIX_SCALE,
    WARM_UP_SESSIONS,
    Market,
    market_of,
)

NAME = "filters"
VIX = f"{NAME}.vix_percentile"
GAP = f"{NAME}.gap_size"
MIN_SESSIONS = 20
QUARTERS = ("0-25", "25-50", "50-75", "75-100")
GAPS = ("small", "mid", "large")
METHODS = {
    VIX: (
        "positions by the quarter of the percentile of India VIX at each one's entry "
        "second among India VIX's closes of up to 120 earlier sessions, at least 20; "
        "VIX is a 30-day constant-maturity index, so a day's quarter carries no "
        "expiry-day pattern"
    ),
    GAP: (
        "positions by the third of the day's opening gap, open against the previous "
        "close in either direction, among up to 120 earlier sessions' gaps, at least 20"
    ),
}
BREAKDOWNS = {VIX: "vix_percentile", GAP: "gap_size"}
ORDERS = {VIX: QUARTERS, GAP: GAPS}
GROUP_KEYS = (("breakdown", pa.string()), ("bucket", pa.string()))
TITLES = {
    VIX: (
        "The average trade by how high India VIX was at its entry",
        "India VIX against the days before",
    ),
    GAP: ("The average trade by the size of the opening gap", "opening gap"),
}
NO_DAY = "the market table lacks the entry day"
NO_VIX = "India VIX unknown at the entry second"
SHORT = f"fewer than {MIN_SESSIONS} earlier sessions with India VIX's close known"
NO_GAP = "the day's opening gap is unknown"
SHORT_GAP = f"fewer than {MIN_SESSIONS} earlier sessions with a known opening gap"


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


def vix_at_entry(row: Held) -> float:
    if not row.legs:
        return math.nan
    first = min(row.legs, key=lambda leg: leg["entry_ts"])
    found = first.get("vix_entry")
    return math.nan if found is None else found / VIX_SCALE


def vix_label(market: Market, places: dict, row: Held) -> tuple[str | None, str | None]:
    place = places.get(row.entry_date)
    if place is None:
        return None, NO_DAY
    value = vix_at_entry(row)
    if math.isnan(value):
        return None, NO_VIX
    history = earlier(market.vix_close, place)
    if len(history) < MIN_SESSIONS:
        return None, SHORT
    return quarter(value, history), None


def unknown_text(causes: list, n: int) -> str | None:
    counted = Counter(cause for cause in causes if cause is not None)
    if not counted:
        return None
    said = ", ".join(f"{cause} ({count})" for cause, count in counted.items())
    return f"{counted.total()} of {n} trades could not be placed: {said}"


def gaps_of(market: Market) -> np.ndarray:
    closes = np.concatenate([[np.nan], market.spot_close[:-1]])
    return np.abs(market.spot_open / closes - 1)


def gap_label(gap: float, history: list) -> tuple[str | None, str | None]:
    label = tercile(gap, history, GAPS)
    if label is not None:
        return label, None
    return None, NO_GAP if math.isnan(gap) else SHORT_GAP


def gaps_by_day(market: Market) -> dict:
    gaps = gaps_of(market)
    return {
        day: gap_label(float(gaps[place]), earlier(gaps, place))
        for place, day in enumerate(market.dates)
    }


def unplaced(causes: list, n: int) -> dict:
    said = unknown_text(causes, n)
    if said is None:
        return {}
    return {"unknown": said} | ({"reason": said} if None not in causes else {})


def unknown(book: Book) -> Output:
    n = len(book.held)
    return Output(
        items={
            key: item(None, n, "positions", METHODS[key], needs=NEEDS_MARKET)
            for key in METHODS
        }
    )


def labels_of(market: Market, held: list) -> tuple[dict, dict]:
    places = {day: place for place, day in enumerate(market.dates)}
    vix = [vix_label(market, places, row) for row in held]
    gaps = gaps_by_day(market)
    found = {
        VIX: vix,
        GAP: [gaps.get(row.entry_date, (None, NO_DAY)) for row in held],
    }
    labelled = {key: [label for label, _ in rows] for key, rows in found.items()}
    params = {
        key: {"warm_up_sessions": market.warm_up}
        | unplaced([cause for _, cause in rows], len(held))
        for key, rows in found.items()
    }
    return labelled, params


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    book = book_of(view)
    market = market_of(view)
    if market is None:
        return unknown(book)
    held, nets = list(book.held), book.nets
    labelled, params = labels_of(market, held)
    rows, items, figures = [], {}, {}
    for key, breakdown in BREAKDOWNS.items():
        labels = labelled[key]
        found = grouped({"breakdown": breakdown}, labels, held, nets, ORDERS[key])
        rows += found
        placed = sum(1 for label in labels if label is not None)
        items[key] = item(placed, len(held), "positions", METHODS[key], params[key])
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
