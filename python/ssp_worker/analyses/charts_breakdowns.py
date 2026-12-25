from datetime import datetime

import numpy as np

from ssp_worker.analyses.decisions.held import Book, Held, book_of
from ssp_worker.figures.bars import mean_bars
from ssp_worker.figures.calendar import WEEKDAYS
from ssp_worker.inputs import View
from ssp_worker.market_hours import IST
from ssp_worker.mean_interval import day_interval
from ssp_worker.plain_words import counted_words, days_words, noun_of
from ssp_worker.series import Trades, rupees
from ssp_worker.split_half import halves, split_day, verdict

NAME = "charts"
TITLES = {
    "leg": "leg",
    "book": "side of a per-side strategy",
    "direction": "sold or bought",
    "holding": "time held",
    "weekday": "weekday of entry",
}
HELD_FOR = (
    (5 * 60, "under 5 min"),
    (15 * 60, "5 to 15 min"),
    (60 * 60, "15 to 60 min"),
    (2 * 60 * 60, "1 to 2 h"),
    (4 * 60 * 60, "2 to 4 h"),
)
LONGEST = "4 h or more"
OVERNIGHT = "overnight"
SOLD, BOUGHT, BOTH = "sold", "bought", "sold and bought"
ORDERS = {
    "direction": (SOLD, BOUGHT, BOTH),
    "holding": tuple(label for _, label in HELD_FOR) + (LONGEST, OVERNIGHT),
    "weekday": tuple(WEEKDAYS),
}


def breakdown_rows(
    name: str, buckets: list, nets: np.ndarray, dates, counted: str, order=None
) -> list[dict]:
    found = {bucket for bucket in buckets if bucket is not None}
    placed = [bucket for bucket in order if bucket in found] if order else sorted(found)
    split = split_day(dates)
    rows = []
    for bucket in placed:
        chosen = [place for place, label in enumerate(buckets) if label == bucket]
        on = [dates[place] for place in chosen]
        mean, low, high = day_interval(nets[chosen], on)
        rows.append(
            {
                "breakdown": name,
                "bucket": bucket,
                "counted": counted,
                "count": len(chosen),
                "days": len({dates[place] for place in chosen}),
                "net_pnl": float(nets[chosen].sum()),
                "mean_net_pnl": mean,
                "ci_low": low,
                "ci_high": high,
            }
            | halves(nets[chosen], on, split)
        )
    return rows


def holding_label(row: Held) -> str | None:
    if row.exit_ts is None:
        return None
    if datetime.fromtimestamp(row.exit_ts / 1000, IST).date() != row.entry_date:
        return OVERNIGHT
    seconds = (row.exit_ts - row.entry_ts) / 1000
    return next((label for limit, label in HELD_FOR if seconds < limit), LONGEST)


def direction_label(row: Held) -> str | None:
    sides = {leg["side"] for leg in row.legs or ()}
    if not sides or None in sides:
        return None
    if sides == {-1}:
        return SOLD
    return BOUGHT if sides == {1} else BOTH


def held_breakdowns(book: Book) -> dict[str, list[dict]]:
    nets = np.asarray(book.nets, dtype=np.float64)
    dates = [row.entry_date for row in book.held]
    labels = {
        "direction": [direction_label(row) for row in book.held],
        "holding": [holding_label(row) for row in book.held],
        "weekday": [WEEKDAYS[row.entry_date.weekday()] for row in book.held],
    }
    books = [row.book for row in book.held]
    if None not in books and len(set(books)) > 1:
        labels = {"book": [f"side {number + 1}" for number in books]} | labels
    return {
        name: breakdown_rows(name, found, nets, dates, book.counted, ORDERS.get(name))
        for name, found in labels.items()
    }


def breakdowns(view: View, legs: Trades) -> dict[str, list[dict]]:
    found = {}
    if len(legs.net) and legs.known:
        numbers = [str(int(value) + 1) for value in legs.leg]
        found["leg"] = breakdown_rows(
            "leg", numbers, legs.net, legs.dates, legs.counted
        )
    book = book_of(view)
    if book.held and not book.unknown:
        found |= held_breakdowns(book)
    return found


def breakdown_figures(found: dict[str, list[dict]]) -> dict:
    return {
        f"{NAME}_{name}_mean": mean_bars(
            [row["bucket"] for row in rows],
            [rupees(row["mean_net_pnl"]) for row in rows],
            [rupees(row["ci_low"]) for row in rows],
            [rupees(row["ci_high"]) for row in rows],
            f"The average {noun_of(rows[0]['counted'])} by {TITLES[name]}",
            TITLES[name],
            f"₹ for an average {noun_of(rows[0]['counted'])}",
            [
                f"{counted_words(row['count'], row['counted'])} "
                f"on {days_words(row['days'])}<br>"
                + verdict(row["sign_holds_in_halves"])
                for row in rows
            ],
        )
        for name, rows in found.items()
        if rows
    }
