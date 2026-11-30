import hashlib
from dataclasses import replace
from datetime import date
from pathlib import Path

import pyarrow as pa

from ssp_worker.inputs import InputRefused, Margin, View, parse_json, read_bytes
from ssp_worker.market_part import read_part

MARGIN_ROWS = (
    ("date", pa.date32()),
    ("span", pa.int64()),
    ("elm", pa.int64()),
    ("premium", pa.int64()),
    ("m_t", pa.int64()),
    ("peak_ts", pa.int64()),
    ("files", pa.string()),
    ("prior_eod", pa.bool_()),
    ("partial", pa.bool_()),
    ("carries_long_option", pa.bool_()),
    ("excludes", pa.string()),
    ("unknown_reason", pa.string()),
    ("unknown_detail", pa.string()),
)
ROWS_FILE = "view/margin.parquet"
RECORD_FILE = "view/margin.json"
STORED_FILE = "view/span_days.json"
STORED = ("stored_from", "stored_to")
RECORD = (
    "view",
    "underlying",
    "exchange",
    "days_held",
    "days_unknown",
    "days_lost",
    "files",
    "decisions",
    "not_modelled",
    "ssp_core_version",
)


def stored_day(path: Path, name: str, found) -> None:
    if found is None:
        return
    try:
        date.fromisoformat(found)
    except (TypeError, ValueError):
        raise InputRefused(f"{path}: {name} is not a date or null: {found!r}") from None


def read_stored(folder: Path, hashes: dict) -> dict | None:
    path = folder / STORED_FILE
    if not path.is_file():
        return None
    data = read_bytes(path)
    hashes[STORED_FILE] = hashlib.sha256(data).hexdigest()
    found = parse_json(path, data)
    if sorted(found) != sorted(STORED):
        names = ", ".join(sorted(set(found) ^ set(STORED)))
        raise InputRefused(f"{path} differs from its shape in: {names}")
    for name in STORED:
        stored_day(path, name, found[name])
    return found


def read_margin(folder: Path, view: View) -> View:
    if not (folder / ROWS_FILE).is_file():
        return view
    record, (rows,), hashes = read_part(
        folder, view, (RECORD_FILE, RECORD), {ROWS_FILE: MARGIN_ROWS}
    )
    stored = read_stored(folder, hashes)
    return replace(view, hashes=hashes, margin=Margin(rows, record, stored))
