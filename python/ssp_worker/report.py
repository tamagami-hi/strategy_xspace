import json
import math
from pathlib import Path

import plotly.graph_objects as go
import plotly.io as pio
import pyarrow as pa
import pyarrow.parquet as pq

from ssp_worker.inputs import SCHEMA_KEY, SSP_SCHEMA


def known(value):
    if isinstance(value, float) and not math.isfinite(value):
        return None
    return value


def item(value, n, unit, method, params=None, ci=None, seed=None) -> dict:
    return {
        "value": known(value),
        "n": n,
        "ci": ci,
        "method": method,
        "params": params or {},
        "seed": seed,
        "unit": unit,
    }


def failed(error: BaseException) -> dict:
    return {"value": None, "error": f"{type(error).__name__}: {error}"}


def canonical(document: dict) -> bytes:
    text = json.dumps(
        document, sort_keys=True, indent=2, ensure_ascii=False, allow_nan=False
    )
    return (text + "\n").encode()


def write_json(path: Path, document: dict) -> None:
    path.write_bytes(canonical({**document, SCHEMA_KEY: SSP_SCHEMA}))


def write_table(path: Path, table: pa.Table) -> None:
    marked = table.replace_schema_metadata({SCHEMA_KEY: str(SSP_SCHEMA)})
    pq.write_table(marked, path, compression="zstd")


def figure_spec(figure: go.Figure) -> dict:
    return json.loads(pio.to_json(figure, validate=True, engine="json"))


def write_figure(path: Path, figure: go.Figure) -> None:
    write_json(path, figure_spec(figure))
