import plotly.graph_objects as go

from ssp_worker.figures.diagnostics import plain_layout


def lines(x, series: dict, title: str, x_title: str, y_title: str, shapes=()):
    traces = [
        go.Scatter(x=list(x), y=list(values), mode="lines", name=name)
        for name, values in series.items()
    ]
    layout = plain_layout(title, x_title, y_title) | {"shapes": list(shapes)}
    return go.Figure(traces, layout=layout)


def level(value: float, color: str = "#7f7f7f") -> dict:
    line = {"type": "line", "xref": "paper", "x0": 0, "x1": 1}
    return line | {"y0": value, "y1": value, "line": {"color": color, "dash": "dash"}}
