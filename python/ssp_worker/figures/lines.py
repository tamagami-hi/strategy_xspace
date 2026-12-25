import math

import plotly.graph_objects as go

from ssp_worker.figures.diagnostics import labelled, plain_layout


def any_known(values) -> bool:
    return any(
        value is not None and not (isinstance(value, float) and math.isnan(value))
        for value in values
    )


def lines(
    x,
    series: dict,
    title: str,
    x_title: str,
    y_title: str,
    shapes=(),
    labels: tuple[str, ...] = (),
):
    traces = [
        go.Scatter(x=list(x), y=list(values), mode="lines", name=name)
        for name, values in series.items()
        if any_known(values)
    ]
    layout = labelled(plain_layout(title, x_title, y_title), *labels) | {
        "shapes": list(shapes)
    }
    return go.Figure(traces, layout=layout)


def moment_line(moments, values, title: str, unit: str) -> go.Figure:
    figure = lines(moments, {title: values}, title, "time in India", unit)
    return figure.update_layout(showlegend=False)


def drawn(figures: dict[str, go.Figure]) -> dict[str, go.Figure]:
    return {name: figure for name, figure in figures.items() if figure.data}


def level(value: float, color: str = "#7f7f7f") -> dict:
    line = {"type": "line", "xref": "paper", "x0": 0, "x1": 1}
    return line | {"y0": value, "y1": value, "line": {"color": color, "dash": "dash"}}
