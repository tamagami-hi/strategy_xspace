import plotly.graph_objects as go

from ssp_worker.figures.diagnostics import plain_layout, with_note
from ssp_worker.figures.lines import any_known

EXPLAINED = (
    "Prices filled at is the spread paid at the fills. Not explained is what the "
    "other five leave of the day's profit before costs, with the moments no price "
    "was read."
)


def stack(dates, series: dict, net, title: str) -> go.Figure:
    bars = [
        go.Bar(x=list(dates), y=list(values), name=name)
        for name, values in series.items()
        if any_known(values)
    ]
    total = go.Scatter(
        x=list(dates),
        y=list(net),
        name="net profit",
        mode="markers",
        marker={"color": "#000000"},
    )
    layout = plain_layout(title, "trading day", "₹") | {
        "barmode": "relative",
        "showlegend": True,
    }
    return go.Figure(bars + [total], layout=with_note(layout, EXPLAINED))
