import numpy as np
import plotly.graph_objects as go

from ssp_worker.figures.diagnostics import whole_steps

BAND = "rgba(31, 119, 180, {})"
MEDIAN = "#1f77b4"
OPACITY = (0.15, 0.3)


def band(steps: list, low: np.ndarray, high: np.ndarray, opacity: float, name: str):
    return go.Scatter(
        x=steps + steps[::-1],
        y=high.tolist() + low[::-1].tolist(),
        fill="toself",
        fillcolor=BAND.format(opacity),
        line={"width": 0},
        hoverinfo="skip",
        name=name,
    )


def fan_chart(steps, percentiles: dict, title: str, axis: str, unit: str) -> go.Figure:
    steps = list(steps)
    wide = band(
        steps, percentiles[5], percentiles[95], OPACITY[0], "9 in 10 of the draws"
    )
    narrow = band(
        steps, percentiles[25], percentiles[75], OPACITY[1], "half of the draws"
    )
    median = go.Scatter(
        x=steps,
        y=percentiles[50].tolist(),
        line={"color": MEDIAN, "width": 2},
        name="the middle draw",
    )
    return go.Figure(
        [wide, narrow, median],
        layout={
            "template": "none",
            "title": {"text": title},
            "xaxis": {"title": {"text": axis}} | whole_steps(steps),
            "yaxis": {"title": {"text": unit}},
        },
    )
