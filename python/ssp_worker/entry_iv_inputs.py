from dataclasses import replace
from pathlib import Path

import pyarrow as pa

from ssp_worker.inputs import InputRefused, RunKept, View, parse_table, read_hashed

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


def run_kept_of(found) -> RunKept | None:
    if not isinstance(found, dict) or type(found.get("trial")) is not bool:
        return None
    candles = found.get("candles")
    if candles is None:
        return RunKept(found["trial"], False, None)
    if not isinstance(candles, dict):
        return None
    read, kept = candles.get("iv"), candles.get("entry_iv")
    if not isinstance(read, str | None) or not isinstance(kept, str | None):
        return None
    return RunKept(found["trial"], True, kept or read)


def read_run_kept(found, view: View) -> View:
    if found is None:
        return view
    kept = run_kept_of(found)
    if kept is None:
        raise InputRefused(f"job.json's run_kept is not a trial and candles: {found!r}")
    return replace(view, run_kept=kept)
