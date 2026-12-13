import plotly.graph_objects as go

from ssp_worker.figures.diagnostics import labelled, plain_layout
from ssp_worker.series import PAISE_PER_RUPEE, rupees

UNIT = "₹ per position, mean with its 95% interval clustered by day"


def gap(row: dict, end: str):
    if row["mean_net_pnl"] is None or row[end] is None:
        return None
    return abs(row[end] - row["mean_net_pnl"]) / PAISE_PER_RUPEE


def mean_trace(rows: list[dict], name: str | None, counted: str) -> go.Bar:
    return go.Bar(
        x=[row["bucket"] for row in rows],
        y=[rupees(row["mean_net_pnl"]) for row in rows],
        name=name,
        text=[f"{row[counted]} {counted}" for row in rows],
        error_y={
            "type": "data",
            "symmetric": False,
            "array": [gap(row, "high") for row in rows],
            "arrayminus": [gap(row, "low") for row in rows],
        },
    )


def mean_bars(
    groups: dict, title: str, x_title: str, y_title=UNIT, counted="positions"
):
    shown = {name: rows for name, rows in groups.items() if rows}
    if not shown:
        return None
    traces = [mean_trace(rows, name, counted) for name, rows in shown.items()]
    layout = labelled(plain_layout(title, x_title, y_title), "x")
    return go.Figure(traces, layout=layout | {"showlegend": len(traces) > 1})


def drawn(figures: dict) -> dict:
    return {name: figure for name, figure in figures.items() if figure is not None}
