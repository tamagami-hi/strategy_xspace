import hashlib
from pathlib import Path

import pyarrow as pa

from ssp_worker.inputs import (
    SCHEMA_KEY,
    InputRefused,
    View,
    parse_json,
    parse_table,
    read_bytes,
)


def read_part(
    folder: Path, view: View, record: tuple[str, tuple], tables: dict[str, tuple]
) -> tuple[dict, list[pa.Table], dict]:
    hashes = dict(view.hashes)

    def read(name: str) -> tuple[Path, bytes]:
        path = folder / name
        data = read_bytes(path)
        hashes[name] = hashlib.sha256(data).hexdigest()
        return path, data

    name, keys = record
    found = parse_json(*read(name))
    if sorted(found) != sorted(keys):
        names = ", ".join(sorted(set(found) ^ set(keys)))
        raise InputRefused(f"{folder / name} differs from {SCHEMA_KEY} 1 in: {names}")
    rows = [parse_table(*read(name), columns) for name, columns in tables.items()]
    return found, rows, hashes
