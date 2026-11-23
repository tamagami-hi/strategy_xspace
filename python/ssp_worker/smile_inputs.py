from dataclasses import replace
from pathlib import Path

import pyarrow as pa

from ssp_worker.inputs import Smile, View
from ssp_worker.market_part import read_part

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
    record, (rows,), hashes = read_part(
        folder, view, (RECORD_FILE, RECORD), {ROWS_FILE: SMILE_ROWS}
    )
    return replace(view, hashes=hashes, smile=Smile(rows, record))
