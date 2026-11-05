import hashlib
from dataclasses import replace
from pathlib import Path

import pyarrow as pa

from ssp_worker.inputs import (
    SCHEMA_KEY,
    InputRefused,
    Smile,
    View,
    parse_json,
    parse_table,
    read_bytes,
)

SMILE_ROWS = (
    ("date", pa.date32()),
    ("moment", pa.string()),
    ("ts", pa.int64()),
    ("forward_paise", pa.float64()),
    ("years", pa.float64()),
    ("iv_atm", pa.float64()),
    ("iv_call_25", pa.float64()),
    ("iv_put_25", pa.float64()),
    ("risk_reversal", pa.float64()),
    ("butterfly", pa.float64()),
    ("slope", pa.float64()),
    ("slope_strikes", pa.uint32()),
    ("risk_free_rate_id", pa.int64()),
    ("unknown", pa.string()),
)
ROWS_FILE = "view/smile.parquet"
RECORD_FILE = "view/smile.json"
RECORD = ("view", "has_chain", "days_kept", "risk_free_rates", "ssp_core_version")


def read_smile(folder: Path, view: View) -> View:
    if not (folder / ROWS_FILE).is_file():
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
    rows = parse_table(*read(ROWS_FILE), SMILE_ROWS)
    return replace(view, hashes=hashes, smile=Smile(rows, record))
