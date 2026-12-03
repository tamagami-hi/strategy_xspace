from datetime import datetime

import numpy as np
import plotly.graph_objects as go
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.bars import bars
from ssp_worker.figures.calendar import (
    WEEKDAYS,
    calendar_heatmap,
    heatmap,
    monthly_heatmap,
)
from ssp_worker.figures.diagnostics import plain_layout
from ssp_worker.figures.lines import lines
from ssp_worker.inputs import View
from ssp_worker.market_hours import IST
from ssp_worker.report import item
from ssp_worker.series import GAPS, Days, Trades, days_of, legs_of

NAME = "charts"
DAYS = f"{NAME}.days"
BREAKDOWNS = f"{NAME}_breakdowns"
EQUITY = f"{NAME}_equity"
PERCENT = f"{NAME}_equity_percent"
UNDERWATER = f"{NAME}_underwater"
CALENDAR = f"{NAME}_calendar"
MONTHLY = f"{NAME}_monthly"
MAE_MFE = f"{NAME}_mae_mfe"
COSTS = f"{NAME}_costs"
DTE_WEEKDAY = f"{NAME}_dte_weekday"
PAISE_PER_RUPEE = 100.0
LAST_DTE = 7
UNKNOWN_DTE = "unknown"
DTE_LABELS = (*(str(value) for value in range(LAST_DTE)), f"{LAST_DTE}+")
BUCKET_MINUTES = 15
METHOD = "the session days the figures are drawn from"


def dte_bucket(dte: float) -> str:
    if np.isnan(dte):
        return UNKNOWN_DTE
    return DTE_LABELS[-1] if dte >= LAST_DTE else str(int(dte))


def time_bucket(entry_ts: float) -> str:
    moment = datetime.fromtimestamp(entry_ts / 1000, IST)
    minute = moment.minute - moment.minute % BUCKET_MINUTES
    return f"{moment.hour:02d}:{minute:02d}"


def weekday_of(day) -> str:
    return WEEKDAYS[day.weekday()]


def breakdown_rows(name: str, buckets: list, trades: Trades) -> list[dict]:
    rows = []
    for bucket in sorted(set(buckets)):
        chosen = [place for place, found in enumerate(buckets) if found == bucket]
        rows.append(
            {
                "breakdown": name,
                "bucket": bucket,
                "trades": len(chosen),
                "days": len({trades.dates[place] for place in chosen}),
                "net_pnl": float(trades.net[chosen].sum()),
            }
        )
    return rows


def breakdowns(trades: Trades) -> dict[str, list[dict]]:
    buckets = {
        "dte": [dte_bucket(value) for value in trades.dte],
        "weekday": [weekday_of(day) for day in trades.dates],
        "time_of_day": [time_bucket(value) for value in trades.entry_ts],
        "leg": [str(int(value) + 1) for value in trades.leg],
    }
    return {
        name: breakdown_rows(name, found, trades) for name, found in buckets.items()
    }


def breakdown_figures(found: dict[str, list[dict]]) -> dict:
    titles = {
        "dte": "days to expiry at entry",
        "weekday": "weekday (weekday and DTE are confounded)",
        "time_of_day": "time of entry, 15 minutes",
        "leg": "leg",
    }
    return {
        f"{NAME}_{name}": bars(
            [row["bucket"] for row in rows],
            [row["net_pnl"] / PAISE_PER_RUPEE for row in rows],
            f"Net P&L by {titles[name]}",
            titles[name],
            "₹",
            [f"{row['trades']} trades, {row['days']} days" for row in rows],
        )
        for name, rows in found.items()
    }


def dte_weekday(trades: Trades) -> go.Figure:
    unknown = [UNKNOWN_DTE] if np.isnan(trades.dte).any() else []
    labels = [*DTE_LABELS, *unknown]
    used = [day for day in WEEKDAYS if day in {weekday_of(d) for d in trades.dates}]
    cells = [[None] * len(used) for _ in labels]
    counts = [[0] * len(used) for _ in labels]
    for day, dte, net in zip(trades.dates, trades.dte, trades.net):
        row, column = labels.index(dte_bucket(dte)), used.index(weekday_of(day))
        cells[row][column] = (cells[row][column] or 0.0) + net / PAISE_PER_RUPEE
        counts[row][column] += 1
    return heatmap(
        used,
        labels,
        cells,
        "Net P&L by days to expiry and weekday",
        "weekday",
        "days to expiry",
        [[f"{count} trades" for count in row] for row in counts],
    )


def mae_mfe(trades: Trades) -> go.Figure:
    traces = []
    for name, chosen in (("winners", trades.net > 0), ("losers", trades.net <= 0)):
        traces.append(
            go.Scatter(
                x=(trades.mae[chosen] / PAISE_PER_RUPEE).tolist(),
                y=(trades.mfe[chosen] / PAISE_PER_RUPEE).tolist(),
                mode="markers",
                name=name,
            )
        )
    layout = plain_layout("MAE against MFE of each trade", "MAE, ₹", "MFE, ₹")
    return go.Figure(traces, layout=layout)


def cost_lines(view: View) -> dict | None:
    rows = view.daily.to_pylist()
    kept = [row for row in rows if row["kept"] and row["status"] not in GAPS]
    names = ("gross_pnl", "charges", "net_pnl")
    if any(row[name] is None for row in kept for name in names):
        return None
    return {
        "gross": sum(row["gross_pnl"] for row in kept),
        "slippage": sum(row["pct_slippage"] or 0 for row in kept),
        "charges": sum(row["charges"] for row in kept),
        "net": sum(row["net_pnl"] for row in kept),
    }


def costs_figure(found: dict) -> go.Figure:
    rupees = [
        found["gross"] / PAISE_PER_RUPEE,
        -found["slippage"] / PAISE_PER_RUPEE,
        -found["charges"] / PAISE_PER_RUPEE,
        found["net"] / PAISE_PER_RUPEE,
    ]
    return go.Figure(
        go.Waterfall(
            x=["gross", "slippage %", "charges", "net"],
            y=rupees,
            measure=["absolute", "relative", "relative", "total"],
        ),
        layout=plain_layout("From gross to net", "", "₹"),
    )


def day_figures(days: Days, capital: float | None) -> dict:
    dates = [day.isoformat() for day in days.dates]
    equity = np.cumsum(days.net) / PAISE_PER_RUPEE
    peak = np.maximum.accumulate(np.maximum(equity, 0.0))
    rupees = (days.net / PAISE_PER_RUPEE).tolist()
    figures = {
        EQUITY: lines(dates, {"net": equity.tolist()}, "Equity", "session", "₹"),
        UNDERWATER: lines(
            dates,
            {"drawdown": (equity - peak).tolist()},
            "Underwater curve",
            "session",
            "₹",
        ),
        CALENDAR: calendar_heatmap(list(days.dates), rupees),
        MONTHLY: monthly_heatmap(list(days.dates), rupees),
    }
    if capital is not None:
        percent = 100 * equity * PAISE_PER_RUPEE / capital
        figures[PERCENT] = lines(
            dates,
            {"net": percent.tolist()},
            "Equity, percent of the capital entered",
            "session",
            "%",
        )
    return figures


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    days, trades = days_of(view), legs_of(view)
    size = len(days.net)
    if size == 0 or not days.known:
        reason = "no session day" if size == 0 else "a day of unknown P&L"
        return Output(
            items={DAYS: item(None, size, "days", METHOD, {"reason": reason})}
        )
    figures = day_figures(days, view.record["capital_paise"])
    tables = {}
    found = cost_lines(view)
    if found is not None:
        figures[COSTS] = costs_figure(found)
    if len(trades.net) and trades.known:
        rows = breakdowns(trades)
        tables[BREAKDOWNS] = pa.Table.from_pylist(
            [row for group in rows.values() for row in group]
        )
        figures |= breakdown_figures(rows)
        figures[MAE_MFE] = mae_mfe(trades)
        figures[DTE_WEEKDAY] = dte_weekday(trades)
    return Output(
        items={DAYS: item(size, size, "days", METHOD)}, tables=tables, figures=figures
    )


ANALYSIS = Analysis(
    NAME,
    (DAYS,),
    (BREAKDOWNS,),
    (
        EQUITY,
        UNDERWATER,
        CALENDAR,
        MONTHLY,
        COSTS,
        MAE_MFE,
        DTE_WEEKDAY,
    ),
    compute,
)
