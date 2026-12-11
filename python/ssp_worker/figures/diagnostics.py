import numpy as np
import plotly.graph_objects as go

NOTE_MARGIN = 130
ROUNDING = 1e-12
LABELS = {"type": "category"}
ONE_STEP = {"dtick": 1}
FEWEST_AUTO_STEPS = 10


def settled(values: np.ndarray) -> np.ndarray:
    if len(values) == 0:
        return values
    if not np.isclose(values.min(), values.max(), rtol=ROUNDING, atol=ROUNDING):
        return values
    return np.full(len(values), float(np.median(values)))


def plain_layout(title: str, x: str, y: str) -> dict:
    return {
        "template": "none",
        "title": {"text": title},
        "xaxis": {"title": {"text": x}},
        "yaxis": {"title": {"text": y}},
    }


def labelled(layout: dict, *axes: str) -> dict:
    return layout | {
        f"{axis}axis": layout.get(f"{axis}axis", {}) | LABELS for axis in axes
    }


def whole_steps(values) -> dict:
    found = list(values)
    if found and max(found) - min(found) < FEWEST_AUTO_STEPS:
        return ONE_STEP
    return {}


def with_note(layout: dict, note: str | None) -> dict:
    if note is None:
        return layout
    title = layout["title"] | {"subtitle": {"text": note}}
    return layout | {"title": title, "margin": {"t": NOTE_MARGIN}}


def day_histogram(values: np.ndarray, title: str, axis: str) -> go.Figure:
    counts, edges = np.histogram(settled(values), bins="auto")
    return go.Figure(
        go.Bar(
            x=((edges[:-1] + edges[1:]) / 2).tolist(),
            y=counts.tolist(),
            width=float(edges[1] - edges[0]),
            name="days",
        ),
        layout=plain_layout(title, axis, "days") | {"bargap": 0, "showlegend": False},
    )
