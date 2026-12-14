from dataclasses import replace
from pathlib import Path

import pyarrow as pa
import pyarrow.parquet as pq

from ssp_worker.inputs import (
    SCHEMA_KEY,
    SSP_SCHEMA,
    InputRefused,
    View,
    read_hashed,
    refuse_version,
)

FILLS_FILE = "fills.parquet"
FILLS = (
    ("fill_id", pa.uint32()),
    ("lots", pa.int32()),
)


def chosen_columns(path: Path, data: bytes, columns) -> pa.Table:
    try:
        file = pq.ParquetFile(pa.BufferReader(data))
    except pa.ArrowException as error:
        raise InputRefused(f"{path} is not Parquet: {error}") from None
    found = (file.metadata.metadata or {}).get(SCHEMA_KEY.encode())
    if found != str(SSP_SCHEMA).encode():
        refuse_version(path, None if found is None else found.decode(errors="replace"))
    held = {field.name: field.type for field in file.schema_arrow}
    lacking = [name for name, kind in columns if held.get(name) != kind]
    if lacking:
        names = ", ".join(lacking)
        raise InputRefused(f"{path} lacks {SCHEMA_KEY} {SSP_SCHEMA}'s columns: {names}")
    return file.read(columns=[name for name, _ in columns], use_threads=False)


def read_fills(path, view: View) -> View:
    if path is None:
        return view
    if not isinstance(path, str):
        raise InputRefused(f"job.json's fills names no file: {path!r}")
    hashes = dict(view.hashes)
    data = read_hashed(Path(path), hashes, FILLS_FILE)
    fills = chosen_columns(Path(path), data, FILLS)
    return replace(view, hashes=hashes, fills=fills)
