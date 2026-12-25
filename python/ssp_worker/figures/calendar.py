import plotly.graph_objects as go

from ssp_worker.figures.diagnostics import labelled, plain_layout

WEEKDAYS = ("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")
DIVERGING = "RdBu"


def heatmap(
    x,
    y,
    z,
    title: str,
    x_title: str,
    y_title: str,
    text=None,
    scale: str = "₹",
    labels: tuple[str, ...] = ("x", "y"),
) -> go.Figure:
    return go.Figure(
        go.Heatmap(
            x=list(x),
            y=list(y),
            z=z,
            text=text,
            colorscale=DIVERGING,
            zmid=0,
            colorbar={"title": {"text": scale}},
        ),
        layout=labelled(plain_layout(title, x_title, y_title), *labels),
    )
