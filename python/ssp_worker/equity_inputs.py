from dataclasses import replace
from pathlib import Path

import pyarrow as pa

from ssp_worker.inputs import InputRefused, View, parse_table, read_hashed

EQUITY_FILE = "equity.parquet"
EQUITY = (
    ("ts", pa.int64()),
    ("date", pa.date32()),
    ("realised", pa.int64()),
    ("unrealised", pa.int64()),
    ("equity", pa.int64()),
    ("open_positions", pa.int16()),
)


def read_equity(path, view: View) -> View:
    if path is None:
        return view
    if not isinstance(path, str):
        raise InputRefused(f"job.json's equity names no file: {path!r}")
    hashes = dict(view.hashes)
    data = read_hashed(Path(path), hashes, EQUITY_FILE)
    equity = parse_table(Path(path), data, EQUITY)
    return replace(view, hashes=hashes, equity=equity)
