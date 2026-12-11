import plotly.graph_objects as go

from ssp_worker.figures.diagnostics import plain_layout
from ssp_worker.series import rupees

PERCENT = 100


def sweep_figure(rows: list[dict], title: str) -> go.Figure | None:
    if not rows:
        return None
    levels = [row["level"] * PERCENT for row in rows]
    own = rows[0]["total_net_pnl"] - rows[0]["change"]
    traces = [
        go.Scatter(
            x=levels,
            y=[rupees(row["total_net_pnl"]) for row in rows],
            mode="lines+markers",
            name="with the added exit",
            text=[f"{row['stopped']} of {row['positions']} positions" for row in rows],
        ),
        go.Scatter(
            x=[levels[0], levels[-1]],
            y=[rupees(own)] * 2,
            mode="lines",
            name="the run as it was",
            line={"dash": "dot"},
        ),
    ]
    layout = plain_layout(title, "% of the credit", "₹ net P&L of the positions")
    return go.Figure(traces, layout=layout)


def histogram(values, title: str, axis: str) -> go.Figure | None:
    if len(values) == 0:
        return None
    return go.Figure(
        go.Histogram(x=[value * PERCENT for value in values]),
        layout=plain_layout(title, f"{axis}, % of the credit", "positions")
        | {"showlegend": False},
    )
