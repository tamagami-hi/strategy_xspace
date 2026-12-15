from dataclasses import replace
from pathlib import Path

import pyarrow as pa

from ssp_worker.inputs import View, parse_table, read_hashed

HELD_ON_FILE = "view/held_on.parquet"
HELD_ON = (
    ("date", pa.date32()),
    ("stop_ts", pa.int64()),
    ("by", pa.string()),
    ("on", pa.string()),
    ("trade_id", pa.uint32()),
    ("held_to_ts", pa.int64()),
    ("held_to_price", pa.int64()),
    ("price_basis", pa.string()),
    ("unknown", pa.string()),
)


def read_held_on(folder: Path, view: View) -> View:
    path = folder / HELD_ON_FILE
    if not path.is_file():
        return view
    hashes = dict(view.hashes)
    rows = parse_table(path, read_hashed(path, hashes, HELD_ON_FILE), HELD_ON)
    return replace(view, hashes=hashes, held_on=rows)
