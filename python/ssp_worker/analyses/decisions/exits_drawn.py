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
            text=[
                f"it closes {row['stopped']} of {row['positions']} trades"
                for row in rows
            ],
        ),
        go.Scatter(
            x=[levels[0], levels[-1]],
            y=[rupees(own)] * 2,
            mode="lines",
            name="the run as it was",
            line={"dash": "dot"},
        ),
    ]
    marked = [row for row in rows if row.get("best_in_sample")]
    if marked:
        traces.append(
            go.Scatter(
                x=[marked[0]["level"] * PERCENT],
                y=[rupees(marked[0]["total_net_pnl"])],
                mode="markers",
                name="best on these same trades",
                marker={"size": 12, "symbol": "diamond"},
                text=["picked and scored on the same trades"],
            )
        )
    layout = plain_layout(title, "% of the premium taken in", "₹ net profit")
    return go.Figure(traces, layout=layout)


def histogram(values, title: str, axis: str) -> go.Figure | None:
    if len(values) == 0:
        return None
    return go.Figure(
        go.Histogram(x=[value * PERCENT for value in values]),
        layout=plain_layout(title, f"{axis}, % of the premium taken in", "trades")
        | {"showlegend": False},
    )
