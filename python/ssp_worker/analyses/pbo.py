import plotly.graph_objects as go
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.scoped import Drawing, computed, ending, in_window
from ssp_worker.figures.diagnostics import plain_layout, with_note
from ssp_worker.figures.distribution import split_at_zero
from ssp_worker.inputs import PBO, SweepView

NAME = "pbo"
PROBABILITY = f"{NAME}.probability"
HISTOGRAM = f"{NAME}_logit_histogram"
SCATTER = f"{NAME}_scatter"
METHOD = "PBO by CSCV as Rust computed it, drawn from each combination's stored values"
POINT = {"size": 5, "opacity": 0.3}


def scatter_figure(table: pa.Table, window: int | None, note: str | None) -> go.Figure:
    return go.Figure(
        go.Scattergl(
            x=table.column("in_sample").to_numpy(),
            y=table.column("out_of_sample").to_numpy(),
            mode="markers",
            marker=POINT,
        ),
        layout=with_note(
            plain_layout(
                f"The chosen trial in and out of sample, each combination{in_window(window)}",
                "daily Sharpe ratio, in sample",
                "daily Sharpe ratio, out of sample",
            ),
            note,
        ),
    )


def figures_of(
    table: pa.Table, window: int | None, note: str | None
) -> dict[str, go.Figure]:
    end = ending(window)
    return {
        f"{HISTOGRAM}{end}": split_at_zero(
            table.column("logit").to_numpy(),
            f"The logit of the chosen trial's rank{in_window(window)}",
            "logit of the out-of-sample rank",
            "combinations",
            "overfit at or below zero",
            note,
        ),
        f"{SCATTER}{end}": scatter_figure(table, window, note),
    }


DRAWING = Drawing(
    stored=PBO,
    item=PROBABILITY,
    unit="probability",
    method=METHOD,
    unknown="PBO is unknown",
    headline="pbo",
    kept=("threshold", "groups"),
    figures=figures_of,
)


def compute(sweep: SweepView, seeded: Seeded, parameters: dict) -> Output:
    return computed(sweep, DRAWING)


ANALYSIS = Analysis(NAME, (PROBABILITY,), (), (), compute)
