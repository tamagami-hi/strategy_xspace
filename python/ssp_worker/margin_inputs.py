from dataclasses import replace
from pathlib import Path

import pyarrow as pa

from ssp_worker.inputs import Margin, View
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
RECORD = (
    "view",
    "underlying",
    "exchange",
    "days_held",
    "days_unknown",
    "days_lost",
    "files",
    "decisions",
    "open_questions",
    "not_modelled",
    "ssp_core_version",
)


def read_margin(folder: Path, view: View) -> View:
    if not (folder / ROWS_FILE).is_file():
        return view
    record, (rows,), hashes = read_part(
        folder, view, (RECORD_FILE, RECORD), {ROWS_FILE: MARGIN_ROWS}
    )
    return replace(view, hashes=hashes, margin=Margin(rows, record))
