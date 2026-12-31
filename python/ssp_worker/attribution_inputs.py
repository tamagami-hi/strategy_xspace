from dataclasses import replace
from datetime import date
from pathlib import Path

import pyarrow as pa
import pyarrow.parquet as pq

from ssp_worker.inputs import Attribution, View, read_view
from ssp_worker.market_part import read_part
from ssp_worker.sessions import closed_days, session_hours

ATTRIBUTION = (
    ("date", pa.date32()),
    ("gross_pnl", pa.int64()),
    ("delta", pa.int64()),
    ("gamma", pa.int64()),
    ("theta", pa.int64()),
    ("vega", pa.int64()),
    ("execution", pa.int64()),
    ("residual", pa.int64()),
    ("unread", pa.int64()),
    ("pct_slippage", pa.int64()),
    ("charges", pa.int64()),
    ("net_pnl", pa.int64()),
    ("reads", pa.int32()),
    ("reads_unknown", pa.int32()),
    ("longest_step_seconds", pa.int32()),
    ("risk_free_rate_id", pa.int64()),
    ("unknown", pa.string()),
)
BOOK_ROW = (
    ("ts", pa.int64()),
    ("date", pa.date32()),
    ("kind", pa.string()),
    ("fill_id", pa.uint32()),
    ("open_legs", pa.int32()),
    ("unknown_legs", pa.int32()),
    ("delta", pa.float64()),
    ("gamma", pa.float64()),
    ("theta", pa.float64()),
    ("vega", pa.float64()),
    ("forward_paise", pa.float64()),
)
DAYS_FILE = "view/attribution.parquet"
BOOK_FILE = "view/book.parquet"
RECORD_FILE = "view/attribution.json"
MINUTES_IV = "minutes_iv"
TIME_BY = "time_by"
CALENDAR_DAYS = "calendar_days"
RECORD = (
    "view",
    "step_seconds",
    "convention",
    "time_basis",
    "days_held",
    "days_read",
    "days_unknown",
    "risk_free_rates",
    "ssp_core_version",
)


def notes_of(path: Path) -> dict:
    noted = pq.read_metadata(path).metadata or {}
    return {
        key: noted[key.encode()].decode()
        for key in (MINUTES_IV, TIME_BY, CALENDAR_DAYS)
        if key.encode() in noted
    }


def days_in(noted: str | None) -> frozenset[date]:
    return frozenset(date.fromisoformat(day) for day in (noted or "").split(",") if day)


def read_attributed(folder: Path, market: dict | None = None) -> View:
    view = read_view(folder, market)
    if market is not None:
        view = replace(view, closed=closed_days(market), hours=session_hours(market))
    if not (folder / DAYS_FILE).is_file():
        return view
    record, (days, book), hashes = read_part(
        folder,
        view,
        (RECORD_FILE, RECORD),
        {DAYS_FILE: ATTRIBUTION, BOOK_FILE: BOOK_ROW},
    )
    notes = notes_of(folder / DAYS_FILE)
    found = Attribution(
        days,
        book,
        record,
        minutes_iv=notes.get(MINUTES_IV),
        time_by=notes.get(TIME_BY),
        calendar_days=days_in(notes.get(CALENDAR_DAYS)),
    )
    return replace(view, attribution=found, hashes=hashes)
