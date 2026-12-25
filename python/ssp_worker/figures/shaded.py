import plotly.graph_objects as go

from ssp_worker.figures.diagnostics import plain_layout

SHADE = "rgba(214, 39, 40, 0.15)"
EQUITY = "profit so far"


def spans(dates: list, chosen: list[bool]) -> list[tuple]:
    found, start = [], None
    for day, inside in zip(dates, chosen):
        if inside and start is None:
            start = day
        if not inside and start is not None:
            found.append((start, day))
            start = None
    if start is not None:
        found.append((start, dates[-1]))
    return found


def shaded_equity(dates, equity, chosen, title: str, legend: str) -> go.Figure:
    shapes = [
        {
            "type": "rect",
            "xref": "x",
            "yref": "paper",
            "x0": first,
            "x1": last,
            "y0": 0,
            "y1": 1,
            "fillcolor": SHADE,
            "line": {"width": 0},
            "layer": "below",
            "name": legend,
            "legendgroup": legend,
            "showlegend": place == 0,
        }
        for place, (first, last) in enumerate(spans(list(dates), list(chosen)))
    ]
    return go.Figure(
        go.Scatter(x=list(dates), y=list(equity), mode="lines", name=EQUITY),
        layout=plain_layout(title, "trading day", "₹")
        | {"shapes": shapes, "showlegend": True},
    )
