from dataclasses import replace
from pathlib import Path

import pyarrow as pa

from ssp_worker.inputs import InputRefused, View, parse_table, read_hashed

EVENT_LOG_FILE = "events.parquet"
EVENT_LOG = (
    ("ts", pa.int64()),
    ("date", pa.date32()),
    ("kind", pa.string()),
    ("leg", pa.uint16()),
    ("security_id", pa.uint32()),
    ("detail", pa.string()),
)


def read_event_log(path, view: View) -> View:
    if path is None:
        return view
    if not isinstance(path, str):
        raise InputRefused(f"job.json's event_log names no file: {path!r}")
    hashes = dict(view.hashes)
    data = read_hashed(Path(path), hashes, EVENT_LOG_FILE)
    event_log = parse_table(Path(path), data, EVENT_LOG)
    return replace(view, hashes=hashes, event_log=event_log)
