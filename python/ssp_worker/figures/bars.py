import plotly.graph_objects as go

from ssp_worker.figures.diagnostics import plain_layout


def bars(x, y, title: str, x_title: str, y_title: str, text=None) -> go.Figure:
    return go.Figure(
        go.Bar(x=list(x), y=list(y), text=None if text is None else list(text)),
        layout=plain_layout(title, x_title, y_title) | {"showlegend": False},
    )
