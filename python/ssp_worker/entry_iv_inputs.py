from dataclasses import replace
from pathlib import Path

import pyarrow as pa

from ssp_worker.inputs import InputRefused, View, parse_table, read_hashed

ENTRY_IV_FILE = "entry_iv.parquet"
ENTRY_IV = (
    ("fill_id", pa.uint32()),
    ("ts", pa.int64()),
    ("atm_iv", pa.float64()),
)


def read_entry_iv(path, view: View) -> View:
    if path is None:
        return view
    if not isinstance(path, str):
        raise InputRefused(f"job.json's entry_iv names no file: {path!r}")
    hashes = dict(view.hashes)
    data = read_hashed(Path(path), hashes, ENTRY_IV_FILE)
    entry_iv = parse_table(Path(path), data, ENTRY_IV)
    return replace(view, hashes=hashes, entry_iv=entry_iv)
