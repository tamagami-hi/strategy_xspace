import json
import math
import os
from pathlib import Path

import plotly.graph_objects as go
import plotly.io as pio
import pyarrow as pa
import pyarrow.parquet as pq

from ssp_worker.inputs import SCHEMA_KEY, SSP_SCHEMA, InputRefused, read_json

STATUSES = ("complete", "partial")
VIEW = "view"


class OutputRefused(Exception):
    pass


def known(value):
    if isinstance(value, float) and not math.isfinite(value):
        return None
    return value


def known_list(values) -> list:
    return [known(float(value)) for value in values]


def item(value, n, unit, method, params=None, ci=None, seed=None, needs=None) -> dict:
    found = {
        "value": known(value),
        "n": n,
        "ci": ci,
        "method": method,
        "params": params or {},
        "seed": seed,
        "unit": unit,
    }
    return found if needs is None else found | {"needs": needs}


def explained(params: dict, value, reason: str) -> dict:
    return params if known(value) is not None else params | {"reason": reason}


def failed(error: BaseException) -> dict:
    return {"value": None, "error": f"{type(error).__name__}: {error}"}


def canonical(document: dict) -> bytes:
    text = json.dumps(
        document, sort_keys=True, indent=2, ensure_ascii=False, allow_nan=False
    )
    return (text + "\n").encode()


def tree_bytes(folder: Path) -> int:
    total = 0
    with os.scandir(folder) as entries:
        for entry in entries:
            if entry.is_dir(follow_symlinks=False):
                total += tree_bytes(Path(entry.path))
            else:
                total += entry.stat(follow_symlinks=False).st_size
    return total


def stored_bytes(folder: Path) -> int:
    if not folder.exists():
        return 0
    view = folder / VIEW
    return tree_bytes(folder) - (tree_bytes(view) if view.exists() else 0)


def write_json(path: Path, document: dict) -> None:
    path.write_bytes(canonical({**document, SCHEMA_KEY: SSP_SCHEMA}))


def write_table(path: Path, table: pa.Table) -> None:
    marked = table.replace_schema_metadata({SCHEMA_KEY: str(SSP_SCHEMA)})
    pq.write_table(marked, path, compression="zstd")


def figure_spec(figure: go.Figure) -> dict:
    return json.loads(pio.to_json(figure, validate=True, engine="json"))


def write_figure(path: Path, figure: go.Figure) -> None:
    write_json(path, figure_spec(figure))


def output(path: Path) -> dict:
    try:
        return read_json(path)
    except InputRefused as refused:
        raise OutputRefused(str(refused)) from None


def names(report: dict, kind: str) -> list[str]:
    listed = report.get(kind)
    if not isinstance(listed, list) or not all(isinstance(n, str) for n in listed):
        raise OutputRefused(f"report.json's {kind} are not a list of names")
    return listed


def checked_figure(folder: Path, name: str) -> None:
    path = folder / "figures" / f"{name}.json"
    if not path.is_file():
        raise OutputRefused(f"figure {name} is listed but absent")
    try:
        go.Figure(output(path))
    except (TypeError, ValueError) as error:
        first = str(error).strip().splitlines()[0]
        raise OutputRefused(
            f"figure {name} fails Plotly's validation: {first}"
        ) from None


def checked_table(folder: Path, name: str) -> None:
    path = folder / "tables" / f"{name}.parquet"
    if not path.is_file():
        raise OutputRefused(f"table {name} is listed but absent")
    try:
        found = (pq.ParquetFile(path).metadata.metadata or {}).get(SCHEMA_KEY.encode())
    except pa.ArrowException as error:
        raise OutputRefused(f"table {name} is not Parquet: {error}") from None
    if found != str(SSP_SCHEMA).encode():
        raise OutputRefused(f"table {name} is not {SCHEMA_KEY} {SSP_SCHEMA}")


def checked(folder: Path) -> dict:
    report = output(folder / "report.json")
    if report.get("status") not in STATUSES:
        raise OutputRefused("report.json's status is neither complete nor partial")
    figures, tables = names(report, "figures"), names(report, "tables")
    for name in figures:
        checked_figure(folder, name)
    for name in tables:
        checked_table(folder, name)
    return {
        "status": report["status"],
        "failed": report.get("failed", []),
        "tables": tables,
        "figures": figures,
    }
