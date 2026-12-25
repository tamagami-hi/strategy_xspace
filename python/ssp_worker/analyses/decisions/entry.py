import math
from datetime import datetime

import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.decisions.drawn import drawn, mean_bars
from ssp_worker.analyses.decisions.held import Book, book_of
from ssp_worker.analyses.decisions.stats import (
    SMALL_SAMPLE,
    difference,
    grouped,
    small_text,
    table,
    unread,
)
from ssp_worker.inputs import View
from ssp_worker.market_hours import IST
from ssp_worker.report import item
from ssp_worker.split_half import split_day

NAME = "entry"
POSITIONS = f"{NAME}.positions"
DTE0_LESS_DTE1 = f"{NAME}.dte0_less_dte1"
TIMES = f"{NAME}_time"
DTE = f"{NAME}_dte"
DIFFERENCE = f"{NAME}_dte_difference"
TIME_FIGURE = f"{NAME}_time"
DTE_FIGURE = f"{NAME}_dte"
BUCKET_MINUTES = 5
LAST_DTE = 7
UNKNOWN = "unknown"
POSITIONS_METHOD = "the view's positions, each matched to its legs for its credit"
DIFFERENCE_METHOD = (
    "mean net P&L per position entered at DTE 0 less that at DTE 1, one underlying, "
    "Welch's 95% interval with each side's positions clustered by entry day"
)
UNMATCHED = (
    "positions whose legs could not be told apart in the trade list: their credit and "
    "underlying are unknown"
)
DIFFERENCE_COLUMNS = (
    ("underlying", pa.string()),
    ("dte0_positions", pa.int64()),
    ("dte1_positions", pa.int64()),
    ("difference", pa.float64()),
    ("low", pa.float64()),
    ("high", pa.float64()),
)


def time_bucket(entry_ts: int) -> str:
    moment = datetime.fromtimestamp(entry_ts / 1000, IST)
    minute = moment.minute - moment.minute % BUCKET_MINUTES
    return f"{moment.hour:02d}:{minute:02d}"


def dte_label(dte: float) -> str:
    if math.isnan(dte):
        return UNKNOWN
    return f"{LAST_DTE}+" if dte >= LAST_DTE else str(int(dte))


def dte_rows(book: Book) -> list[dict]:
    rows = []
    split = split_day([row.entry_date for row in book.held])
    names = sorted({row.underlying or UNKNOWN for row in book.held})
    for name in names:
        held = [row for row in book.held if (row.underlying or UNKNOWN) == name]
        labels = [dte_label(row.dte) for row in held]
        nets = [row.net for row in held]
        rows += grouped({"underlying": name}, labels, held, nets, split=split)
    return rows


def difference_rows(book: Book) -> list[dict]:
    rows = []
    for name in sorted({row.underlying for row in book.held if row.underlying}):
        chosen = {
            dte: [r for r in book.held if r.underlying == name and r.dte == dte]
            for dte in (0, 1)
        }
        nets = {dte: [r.net for r in rows] for dte, rows in chosen.items()}
        days = {dte: [r.entry_date for r in rows] for dte, rows in chosen.items()}
        value, low, high = difference(nets[0], days[0], nets[1], days[1])
        rows.append(
            {
                "underlying": name,
                "dte0_positions": len(nets[0]),
                "dte1_positions": len(nets[1]),
                "difference": value,
                "low": low,
                "high": high,
            }
        )
    return rows


def why_not(book: Book, rows: list[dict]) -> str | None:
    missing = unread(book.nets)
    if missing:
        return missing
    if len(rows) > 1:
        return f"{len(rows)} underlyings: each one's difference is in the table"
    if not rows:
        return "no position has a known underlying"
    for dte in (0, 1):
        if rows[0][f"dte{dte}_positions"] == 0:
            return f"no position entered at DTE {dte}"
    return None


def difference_item(book: Book, rows: list[dict]) -> dict:
    reason = why_not(book, rows)
    n = len([row for row in book.held if row.dte in (0, 1)])
    if reason is not None:
        params = {"reason": reason}
        return item(None, n, "paise", DIFFERENCE_METHOD, params)
    row = rows[0]
    ci = None if row["low"] is None else [row["low"], row["high"]]
    params = {"underlying": row["underlying"]}
    if min(row["dte0_positions"], row["dte1_positions"]) < SMALL_SAMPLE:
        params |= {"reading": small_text("positions at DTE 0 or at DTE 1")}
    return item(row["difference"], n, "paise", DIFFERENCE_METHOD, params, ci)


def positions_item(book: Book) -> dict:
    params = {"counted": book.counted, "legs_unmatched": book.unmatched}
    if book.unmatched:
        params |= {"reading": UNMATCHED}
    n = len(book.held)
    return item(n, n, "positions", POSITIONS_METHOD, params)


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    book = book_of(view)
    labels = [time_bucket(row.entry_ts) for row in book.held]
    times = grouped({}, labels, list(book.held), book.nets)
    dtes = dte_rows(book)
    differences = difference_rows(book)
    by_name = {}
    for row in dtes:
        by_name.setdefault(row["underlying"], []).append(row)
    figures = {
        TIME_FIGURE: mean_bars(
            {None: times}, "The average trade by time of entry", "time of entry"
        ),
        DTE_FIGURE: mean_bars(
            by_name,
            "The average trade by days to expiry",
            "days to expiry",
            breakdown="dte",
        ),
    }
    return Output(
        items={
            POSITIONS: positions_item(book),
            DTE0_LESS_DTE1: difference_item(book, differences),
        },
        tables={
            TIMES: table(times, (("bucket", pa.string()),)),
            DTE: table(dtes, (("underlying", pa.string()), ("bucket", pa.string()))),
            DIFFERENCE: pa.Table.from_pylist(
                differences, schema=pa.schema(list(DIFFERENCE_COLUMNS))
            ),
        },
        figures=drawn(figures),
    )


ANALYSIS = Analysis(
    NAME,
    (POSITIONS, DTE0_LESS_DTE1),
    (TIMES, DTE, DIFFERENCE),
    (TIME_FIGURE, DTE_FIGURE),
    compute,
)
