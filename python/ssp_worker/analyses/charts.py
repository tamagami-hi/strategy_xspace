from datetime import datetime

import numpy as np
import plotly.graph_objects as go
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.excursions import (
    credits_of,
    excursion_figure,
    excursion_table,
    unknown_counts,
)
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
from ssp_worker.series import (
    GAPS,
    PAISE_PER_RUPEE,
    Days,
    Trades,
    days_of,
    legs_of,
    trades_of,
)

NAME = "charts"
DAYS = f"{NAME}.days"
EXCURSIONS = f"{NAME}.mae_mfe"
BREAKDOWNS = f"{NAME}_breakdowns"
EQUITY = f"{NAME}_equity"
PERCENT = f"{NAME}_equity_percent"
UNDERWATER = f"{NAME}_underwater"
CALENDAR = f"{NAME}_calendar"
MONTHLY = f"{NAME}_monthly"
MAE_MFE = f"{NAME}_mae_mfe"
MAE_MFE_CREDIT = f"{NAME}_mae_mfe_credit"
COSTS = f"{NAME}_costs"
DTE_WEEKDAY = f"{NAME}_dte_weekday"
LAST_DTE = 7
UNKNOWN_DTE = "unknown"
DTE_LABELS = (*(str(value) for value in range(LAST_DTE)), f"{LAST_DTE}+")
BUCKET_MINUTES = 15
METHOD = "the session days the figures are drawn from"
EXCURSION_METHOD = (
    "each position's MAE and MFE, its legs' open P&L together, over the credit its "
    "legs took in at entry (premium sold less premium bought), in percent"
)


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
        "time_of_day": [time_bucket(value) for value in trades.entry_ts],
        "leg": [str(int(value) + 1) for value in trades.leg],
    }
    return {
        name: breakdown_rows(name, found, trades) for name, found in buckets.items()
    }


def breakdown_figures(found: dict[str, list[dict]]) -> dict:
    titles = {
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


def excursion_item(trades: Trades, credits) -> dict:
    unknown = unknown_counts(trades, credits)
    size = len(trades.net)
    drawn = size - sum(unknown.values())
    params = {"counted": trades.counted, "unknown": unknown}
    if drawn == 0:
        said = "; ".join(
            f"{reason}: {count} of {size} {trades.counted}"
            for reason, count in unknown.items()
        )
        return item(
            None, size, trades.counted, EXCURSION_METHOD, params | {"reason": said}
        )
    return item(drawn, size, trades.counted, EXCURSION_METHOD, params)


def unread(reason: str, counted: str) -> dict:
    params = {"reason": reason, "counted": counted}
    return {EXCURSIONS: item(None, 0, counted, EXCURSION_METHOD, params)}


def excursions(view: View) -> tuple[dict, dict, dict]:
    trades = trades_of(view)
    if len(trades.net) == 0:
        return unread("the view holds no trade", trades.counted), {}, {}
    credits = credits_of(view)
    figure = excursion_figure(trades, credits)
    return (
        {EXCURSIONS: excursion_item(trades, credits)},
        {MAE_MFE: excursion_table(trades, credits)},
        {} if figure is None else {MAE_MFE_CREDIT: figure},
    )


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
            | unread(reason, trades_of(view).counted)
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
        figures[DTE_WEEKDAY] = dte_weekday(trades)
    items, found_tables, found_figures = excursions(view)
    return Output(
        items={DAYS: item(size, size, "days", METHOD)} | items,
        tables=tables | found_tables,
        figures=figures | found_figures,
    )


ANALYSIS = Analysis(
    NAME,
    (DAYS, EXCURSIONS),
    (BREAKDOWNS, MAE_MFE),
    (
        EQUITY,
        UNDERWATER,
        CALENDAR,
        MONTHLY,
        COSTS,
        MAE_MFE_CREDIT,
        DTE_WEEKDAY,
    ),
    compute,
)
