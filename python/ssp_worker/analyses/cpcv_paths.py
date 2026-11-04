import plotly.graph_objects as go
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.scoped import Drawing, computed, ending, in_window
from ssp_worker.figures.distribution import split_at_zero
from ssp_worker.inputs import PATHS, SweepView

NAME = "cpcv_paths"
MEDIAN = f"{NAME}.median"
HISTOGRAM = f"{NAME}_histogram"
METHOD = "the median of CPCV's paths as Rust computed it, drawn from each path's Sharpe"


def figures_of(
    table: pa.Table, window: int | None, note: str | None
) -> dict[str, go.Figure]:
    return {
        f"{HISTOGRAM}{ending(window)}": split_at_zero(
            table.column("sharpe").to_numpy(),
            f"The daily Sharpe ratio of each out-of-sample path{in_window(window)}",
            "daily Sharpe ratio of a path",
            "paths",
            "below zero to the left",
            note,
        )
    }


DRAWING = Drawing(
    stored=PATHS,
    item=MEDIAN,
    unit="daily Sharpe ratio",
    method=METHOD,
    unknown="The CPCV paths are unknown",
    headline="median",
    kept=("groups", "spread", "below_zero"),
    figures=figures_of,
)


def compute(sweep: SweepView, seeded: Seeded, parameters: dict) -> Output:
    return computed(sweep, DRAWING)


ANALYSIS = Analysis(NAME, (MEDIAN,), (), (), compute)
