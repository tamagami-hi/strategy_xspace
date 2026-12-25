import plotly.graph_objects as go

from ssp_worker.figures.diagnostics import plain_layout, with_note
from ssp_worker.figures.lines import any_known


def stacked(dates, series: dict, title: str, note: str) -> go.Figure:
    bars = [
        go.Bar(x=list(dates), y=list(values), name=name)
        for name, values in series.items()
        if any_known(values)
    ]
    layout = with_note(plain_layout(title, "trading day", "₹"), note)
    return go.Figure(bars, layout=layout | {"barmode": "stack", "showlegend": True})
