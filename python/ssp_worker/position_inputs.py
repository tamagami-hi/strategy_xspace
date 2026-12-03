from dataclasses import replace
from pathlib import Path

import pyarrow as pa

from ssp_worker.inputs import NANO, View, parse_table, read_hashed

POSITIONS_FILE = "view/positions.parquet"
POSITIONS = (
    ("position", pa.uint32()),
    ("book", pa.uint16()),
    ("legs", pa.uint16()),
    ("entry_ts", pa.int64()),
    ("exit_ts", pa.int64()),
    ("entry_date", pa.date32()),
    ("dte", pa.int16()),
    ("gross_pnl", pa.int64()),
    ("spread_slippage", pa.int64()),
    ("charges", NANO),
    ("pct_slippage", NANO),
    ("net_pnl", NANO),
    ("mae", pa.int64()),
    ("mfe", pa.int64()),
    ("holding_seconds", pa.int32()),
)


def read_positions(folder: Path, view: View) -> View:
    path = folder / POSITIONS_FILE
    if not path.is_file():
        return view
    hashes = dict(view.hashes)
    data = read_hashed(path, hashes, POSITIONS_FILE)
    return replace(view, hashes=hashes, positions=parse_table(path, data, POSITIONS))
