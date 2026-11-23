from datetime import date, timedelta

import plotly.graph_objects as go

from ssp_worker.figures.diagnostics import labelled, plain_layout

MONTHS = [
    "Jan",
    "Feb",
    "Mar",
    "Apr",
    "May",
    "Jun",
    "Jul",
    "Aug",
    "Sep",
    "Oct",
    "Nov",
    "Dec",
]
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


def week_start(day: date) -> date:
    return day - timedelta(days=day.weekday())


def calendar_heatmap(days: list[date], rupees: list[float]) -> go.Figure:
    weeks = sorted({week_start(day) for day in days})
    place = {week: column for column, week in enumerate(weeks)}
    cells = [[None] * len(weeks) for _ in WEEKDAYS]
    for day, value in zip(days, rupees):
        cells[day.weekday()][place[week_start(day)]] = value
    used = sorted({day.weekday() for day in days})
    return heatmap(
        [week.isoformat() for week in weeks],
        [WEEKDAYS[row] for row in used],
        [cells[row] for row in used],
        "Daily net P&L",
        "week of",
        "weekday",
        labels=("y",),
    )


def monthly_totals(days: list[date], rupees: list[float]) -> dict:
    totals: dict = {}
    for day, value in zip(days, rupees):
        key = (day.year, day.month)
        totals[key] = totals.get(key, 0.0) + value
    return totals


def monthly_heatmap(days: list[date], rupees: list[float]) -> go.Figure:
    totals = monthly_totals(days, rupees)
    years = sorted({year for year, _ in totals})
    cells = [[totals.get((year, month)) for month in range(1, 13)] for year in years]
    return heatmap(MONTHS, years, cells, "Monthly net P&L", "month", "year")
