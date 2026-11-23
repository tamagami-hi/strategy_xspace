import numpy as np
import plotly.graph_objects as go
from scipy import stats

CURVE_POINTS = 200
LINE = "#d62728"
BAND = "#7f7f7f"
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


def normal_histogram(values: np.ndarray, title: str, axis: str) -> go.Figure:
    counts, edges = np.histogram(settled(values), bins="auto")
    width = float(edges[1] - edges[0])
    grid = np.linspace(edges[0], edges[-1], CURVE_POINTS)
    curve = stats.norm.pdf(grid, values.mean(), values.std(ddof=1))
    return go.Figure(
        [
            go.Bar(
                x=((edges[:-1] + edges[1:]) / 2).tolist(),
                y=counts.tolist(),
                width=width,
                name="days",
            ),
            go.Scatter(
                x=grid.tolist(),
                y=(curve * len(values) * width).tolist(),
                line={"color": LINE},
                name="normal",
            ),
        ],
        layout=plain_layout(title, axis, "days") | {"bargap": 0},
    )


def qq_plot(theoretical, ordered, slope, intercept, title, axis) -> go.Figure:
    line = slope * theoretical + intercept
    return go.Figure(
        [
            go.Scatter(
                x=theoretical.tolist(),
                y=ordered.tolist(),
                mode="markers",
                name="days",
            ),
            go.Scatter(
                x=theoretical.tolist(),
                y=line.tolist(),
                line={"color": LINE},
                name="normal",
            ),
        ],
        layout=plain_layout(title, "normal quantile", axis),
    )


def correlogram(lags, values, band: float, title: str) -> go.Figure:
    edge = {"type": "line", "xref": "paper", "x0": 0, "x1": 1}
    edge |= {"line": {"color": BAND, "dash": "dash"}}
    shapes = [edge | {"y0": level, "y1": level} for level in (band, -band)]
    return go.Figure(
        go.Bar(x=list(lags), y=list(values), name="correlation"),
        layout=labelled(plain_layout(title, "lag, sessions", "correlation"), "x")
        | {"shapes": shapes, "showlegend": False},
    )
