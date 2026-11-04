import plotly.graph_objects as go

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.diagnostics import plain_layout
from ssp_worker.figures.distribution import logit_distribution
from ssp_worker.inputs import VALIDATION, SweepView, Validation, read_cscv
from ssp_worker.report import item

NAME = "pbo"
PROBABILITY = f"{NAME}.probability"
HISTOGRAM = f"{NAME}_logit_histogram"
SCATTER = f"{NAME}_scatter"
UNIT = "probability"
METHOD = "PBO by CSCV as Rust computed it, drawn from each combination's stored values"
BINS = "numpy's auto rule"
NO_FILE = "the sweep ended before validation.json existed, so it has no CSCV table"
NO_SCOPE = "validation.json holds no scope"
POINT = {"size": 5, "opacity": 0.3}


def unknown_item(reason: str, needs: str | None = None) -> dict:
    return item(None, 0, UNIT, METHOD, {"reason": reason}, needs=needs)


def in_window(window: int | None) -> str:
    return "" if window is None else f", window {window}"


def scatter_figure(table, window: int | None) -> go.Figure:
    return go.Figure(
        go.Scattergl(
            x=table.column("in_sample").to_numpy(),
            y=table.column("out_of_sample").to_numpy(),
            mode="markers",
            marker=POINT,
        ),
        layout=plain_layout(
            f"The chosen trial in and out of sample, each combination{in_window(window)}",
            "Sharpe ratio per session, in sample",
            "Sharpe ratio per session, out of sample",
        ),
    )


def figures_of(validation: Validation, scope: dict) -> dict[str, go.Figure]:
    window = scope.get("window")
    table = read_cscv(validation, scope)
    end = "" if window is None else f"_{window}"
    return {
        f"{HISTOGRAM}{end}": logit_distribution(
            table.column("logit").to_numpy(),
            f"The logit of the chosen trial's rank{in_window(window)}",
            "logit of the out-of-sample rank",
        ),
        f"{SCATTER}{end}": scatter_figure(table, window),
    }


def scope_item(validation: Validation, scope: dict, figures: dict) -> dict:
    pbo = scope["pbo"]
    counts = {
        "window": scope.get("window"),
        "trials": pbo["trials_total"],
        "left_out": pbo["trials_left_out"],
    }
    reason = pbo["unknown"]
    if reason is not None:
        said = f"PBO is unknown ({reason}), so nothing is drawn"
        return item(None, 0, UNIT, METHOD, counts | {"reason": said})
    found = pbo["value"]
    params = counts | {
        "threshold": found["threshold"],
        "groups": found["groups"],
        "sharpe_basis": validation.sharpe_basis,
        "bins": BINS,
        "figures": sorted(figures),
    }
    return item(found["pbo"], found["combinations"], UNIT, METHOD, params)


def compute(sweep: SweepView, seeded: Seeded, parameters: dict) -> Output:
    validation = sweep.validation
    if validation is None:
        return Output(items={PROBABILITY: unknown_item(NO_FILE, VALIDATION)})
    if not validation.scopes:
        return Output(items={PROBABILITY: unknown_item(NO_SCOPE)})
    items, figures = {}, {}
    for scope in validation.scopes:
        window = scope.get("window")
        drawn = {}
        if scope["pbo"]["unknown"] is None:
            drawn = figures_of(validation, scope)
        name = PROBABILITY if window is None else f"{PROBABILITY}.{window}"
        items[name] = scope_item(validation, scope, drawn)
        figures |= drawn
    return Output(items=items, figures=figures)


ANALYSIS = Analysis(NAME, (PROBABILITY,), (), (), compute)
