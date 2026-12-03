from collections.abc import Callable
from dataclasses import dataclass

import plotly.graph_objects as go
import pyarrow as pa

from ssp_worker.analyses.base import Output
from ssp_worker.inputs import VALIDATION, Stored, SweepView, Validation
from ssp_worker.report import item
from ssp_worker.sweep_inputs import read_stored

BINS = "numpy's auto rule"
NO_FILE = "the sweep ended before validation.json existed"
NO_SCOPE = "validation.json holds no scope"
CARRIES = "unpurged: this strategy carries positions,"
SERIES = "and the daily series can drop whole sessions but never one trade"
UNPURGED = f"{CARRIES} {SERIES}"
DRAWN_UNPURGED = f"{CARRIES}<br>{SERIES}"


@dataclass(frozen=True)
class Drawing:
    stored: Stored
    item: str
    unit: str
    method: str
    unknown: str
    headline: str
    kept: tuple[str, ...]
    figures: Callable[[pa.Table, int | None, str | None], dict[str, go.Figure]]


def in_window(window: int | None) -> str:
    return "" if window is None else f", window {window}"


def ending(window: int | None) -> str:
    return "" if window is None else f"_{window}"


def nothing(
    drawing: Drawing, reason: str, needs: str | None = None, params: dict | None = None
) -> dict:
    said = (params or {}) | {"reason": reason}
    return item(None, 0, drawing.unit, drawing.method, said, needs=needs)


def scope_output(
    validation: Validation, scope: dict, drawing: Drawing
) -> tuple[dict, dict[str, go.Figure]]:
    stored, window = drawing.stored, scope.get("window")
    figure = scope.get(stored.figure)
    if figure is None:
        reason = f"the sweep ended before {stored.figure} existed"
        return nothing(drawing, reason, stored.figure, {"window": window}), {}
    counts = {
        "window": window,
        "trials": figure["trials_total"],
        "left_out": figure["trials_left_out"],
    }
    if figure["unknown"] is not None:
        reason = f"{drawing.unknown} ({figure['unknown']}), so nothing is drawn"
        return nothing(drawing, reason, params=counts), {}
    carries = scope.get("carries_positions") is True
    note = DRAWN_UNPURGED if carries else None
    drawn = drawing.figures(read_stored(validation, scope, stored), window, note)
    value = figure["value"]
    params = counts | {name: value[name] for name in drawing.kept}
    params |= {
        "sharpe_basis": validation.sharpe_basis,
        "bins": BINS,
        "figures": sorted(drawn),
    }
    if carries:
        params["reading"] = UNPURGED
    found = item(
        value[drawing.headline],
        value[stored.rows],
        drawing.unit,
        drawing.method,
        params,
    )
    return found, drawn


def computed(sweep: SweepView, drawing: Drawing) -> Output:
    validation = sweep.validation
    if validation is None:
        return Output(items={drawing.item: nothing(drawing, NO_FILE, VALIDATION)})
    if not validation.scopes:
        return Output(items={drawing.item: nothing(drawing, NO_SCOPE)})
    items, figures = {}, {}
    for scope in validation.scopes:
        found, drawn = scope_output(validation, scope, drawing)
        window = scope.get("window")
        name = drawing.item if window is None else f"{drawing.item}.{window}"
        items[name] = found
        figures |= drawn
    return Output(items=items, figures=figures)
