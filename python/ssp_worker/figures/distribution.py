import numpy as np
import plotly.graph_objects as go

from ssp_worker.figures.diagnostics import settled, with_note

BINS = 40
OBSERVED = "#d62728"
INTERVAL = "#1f77b4"


def vertical(where: float, color: str, dash: str = "solid") -> dict:
    marker = {"type": "line", "x0": where, "x1": where, "yref": "paper"}
    return marker | {
        "y0": 0,
        "y1": 1,
        "line": {"color": color, "width": 2, "dash": dash},
    }


def histogram(values, title, axis, counted, shapes, annotations, bins=BINS, note=None):
    counts, edges = np.histogram(settled(values), bins=bins)
    centres = (edges[:-1] + edges[1:]) / 2
    return go.Figure(
        go.Bar(
            x=centres.tolist(),
            y=counts.tolist(),
            width=float(edges[1] - edges[0]),
            name=counted,
        ),
        layout=with_note(
            {
                "template": "none",
                "title": {"text": title},
                "xaxis": {"title": {"text": axis}},
                "yaxis": {"title": {"text": counted}},
                "bargap": 0,
                "showlegend": False,
                "shapes": shapes,
                "annotations": annotations,
            },
            note,
        ),
    )


def line_label(where: float, text: str) -> dict:
    label = {"x": where, "y": 1, "yref": "paper", "yanchor": "bottom"}
    return label | {"text": text, "showarrow": False}


def observed_label(observed: float) -> dict:
    return line_label(observed, "observed")


def null_distribution(null: np.ndarray, observed: float, title: str, axis: str):
    shapes = [vertical(observed, OBSERVED)]
    annotations = [observed_label(observed)]
    return histogram(null, title, axis, "permutations", shapes, annotations)


def interval_distribution(
    values: np.ndarray,
    observed: float,
    ci: list[float],
    title: str,
    axis: str,
    note: str | None = None,
):
    shapes = [vertical(observed, OBSERVED)]
    shapes += [vertical(bound, INTERVAL, "dash") for bound in ci]
    annotations = [observed_label(observed)]
    return histogram(values, title, axis, "resamples", shapes, annotations, note=note)


def split_at_zero(
    values: np.ndarray,
    title: str,
    axis: str,
    counted: str,
    label: str,
    note: str | None = None,
):
    shapes = [vertical(0.0, OBSERVED)]
    annotations = [line_label(0.0, label)]
    return histogram(
        values, title, axis, counted, shapes, annotations, bins="auto", note=note
    )
