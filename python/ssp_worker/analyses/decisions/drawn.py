import plotly.graph_objects as go

from ssp_worker.figures.diagnostics import labelled, plain_layout
from ssp_worker.plain_words import bucket_words, counted_words
from ssp_worker.series import PAISE_PER_RUPEE, rupees
from ssp_worker.split_half import verdict

UNIT = "₹ for an average trade"


def gap(row: dict, end: str):
    if row["mean_net_pnl"] is None or row[end] is None:
        return None
    return abs(row[end] - row["mean_net_pnl"]) / PAISE_PER_RUPEE


def bar_text(row: dict, counted: str) -> str:
    said = counted_words(row[counted], counted)
    if "sign_holds_in_halves" not in row:
        return said
    return f"{said}<br>{verdict(row['sign_holds_in_halves'])}"


def mean_trace(
    rows: list[dict], name: str | None, counted: str, breakdown: str | None
) -> go.Bar:
    return go.Bar(
        x=[bucket_words(breakdown, row["bucket"]) for row in rows],
        y=[rupees(row["mean_net_pnl"]) for row in rows],
        name=name,
        text=[bar_text(row, counted) for row in rows],
        error_y={
            "type": "data",
            "symmetric": False,
            "array": [gap(row, "high") for row in rows],
            "arrayminus": [gap(row, "low") for row in rows],
        },
    )


def mean_bars(
    groups: dict,
    title: str,
    x_title: str,
    y_title=UNIT,
    counted="positions",
    breakdown: str | None = None,
):
    shown = {name: rows for name, rows in groups.items() if rows}
    if not shown:
        return None
    traces = [
        mean_trace(rows, name, counted, breakdown) for name, rows in shown.items()
    ]
    layout = labelled(plain_layout(title, x_title, y_title), "x")
    return go.Figure(traces, layout=layout | {"showlegend": len(traces) > 1})


def drawn(figures: dict) -> dict:
    return {name: figure for name, figure in figures.items() if figure is not None}
