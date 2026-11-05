import hashlib
from dataclasses import replace
from pathlib import Path

import pyarrow as pa

from ssp_worker.inputs import (
    SCHEMA_KEY,
    Attribution,
    InputRefused,
    View,
    parse_json,
    parse_table,
    read_bytes,
    read_view,
)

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


def read_attributed(folder: Path, market: dict | None = None) -> View:
    view = read_view(folder, market)
    if not (folder / DAYS_FILE).is_file():
        return view
    hashes = dict(view.hashes)

    def read(name: str) -> tuple[Path, bytes]:
        path = folder / name
        data = read_bytes(path)
        hashes[name] = hashlib.sha256(data).hexdigest()
        return path, data

    record = parse_json(*read(RECORD_FILE))
    if sorted(record) != sorted(RECORD):
        names = ", ".join(sorted(set(record) ^ set(RECORD)))
        raise InputRefused(
            f"{folder / RECORD_FILE} differs from {SCHEMA_KEY} 1 in: {names}"
        )
    days = parse_table(*read(DAYS_FILE), ATTRIBUTION)
    book = parse_table(*read(BOOK_FILE), BOOK_ROW)
    return replace(view, attribution=Attribution(days, book, record), hashes=hashes)
