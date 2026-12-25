import numpy as np
import plotly.graph_objects as go
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.charts_breakdowns import (
    TITLES,
    breakdown_figures,
    breakdowns,
)
from ssp_worker.excursions import (
    credits_of,
    excursion_figure,
    excursion_table,
    unknown_counts,
)
from ssp_worker.figures.calendar import WEEKDAYS, heatmap
from ssp_worker.figures.diagnostics import plain_layout
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import (
    GAPS,
    PAISE_PER_RUPEE,
    Trades,
    days_of,
    legs_of,
    trades_of,
)

NAME = "charts"
DAYS = f"{NAME}.days"
EXCURSIONS = f"{NAME}.mae_mfe"
BREAKDOWNS = f"{NAME}_breakdowns"
MAE_MFE = f"{NAME}_mae_mfe"
MAE_MFE_CREDIT = f"{NAME}_mae_mfe_credit"
COSTS = f"{NAME}_costs"
DTE_WEEKDAY = f"{NAME}_dte_weekday"
LAST_DTE = 7
UNKNOWN_DTE = "unknown"
DTE_LABELS = (*(str(value) for value in range(LAST_DTE)), f"{LAST_DTE}+")
METHOD = "the session days the figures are drawn from"
EXCURSION_METHOD = (
    "each position's MAE and MFE, its legs' open P&L together, over the credit its "
    "legs took in at entry (premium sold less premium bought), in percent"
)


def dte_bucket(dte: float) -> str:
    if np.isnan(dte):
        return UNKNOWN_DTE
    return DTE_LABELS[-1] if dte >= LAST_DTE else str(int(dte))


def weekday_of(day) -> str:
    return WEEKDAYS[day.weekday()]


def legs_text(count: int) -> str:
    return f"{count} leg" if count == 1 else f"{count} legs"


def dte_weekday(trades: Trades, session: bool = False) -> go.Figure:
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
        f"Net profit by {'trading ' if session else ''}days to expiry and weekday",
        "weekday",
        "trading days to expiry" if session else "days to expiry",
        [[legs_text(count) for count in row] for row in counts],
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
    spreads = [row["spread_slippage"] for row in kept]
    unknown = spreads.count(None)
    return {
        "gross": sum(row["gross_pnl"] for row in kept),
        "spread": None if unknown else sum(spreads),
        "slippage": sum(row["pct_slippage"] or 0 for row in kept),
        "charges": sum(row["charges"] for row in kept),
        "net": sum(row["net_pnl"] for row in kept),
    } | ({"spread_unknown": (unknown, len(kept))} if unknown else {})


def costs_figure(found: dict) -> go.Figure:
    falls = [-found["slippage"], -found["charges"], found["net"]]
    steps = ["slippage charged", "charges", "net profit"]
    title = "From before costs to the net profit"
    if found["spread"] is None:
        unknown, days = found["spread_unknown"]
        paise = [found["gross"], *falls]
        names = ["at the prices filled", *steps]
        title = (
            "From the prices filled to the net profit: the slippage met is unknown on "
            f"{unknown} of {days} days"
        )
    else:
        paise = [found["gross"] + found["spread"], -found["spread"], *falls]
        names = ["before costs", "slippage met", *steps]
    measure = ["absolute", *["relative"] * (len(paise) - 2), "total"]
    return go.Figure(
        go.Waterfall(
            x=names,
            y=[value / PAISE_PER_RUPEE for value in paise],
            measure=measure,
        ),
        layout=plain_layout(title, "", "₹"),
    )


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    days, trades = days_of(view), legs_of(view)
    size = len(days.net)
    if size == 0 or not days.known:
        reason = "no session day" if size == 0 else "a day of unknown P&L"
        return Output(
            items={DAYS: item(None, size, "days", METHOD, {"reason": reason})}
            | unread(reason, trades_of(view).counted)
        )
    figures, tables = {}, {}
    found = cost_lines(view)
    if found is not None:
        figures[COSTS] = costs_figure(found)
    rows = breakdowns(view, trades)
    if rows:
        tables[BREAKDOWNS] = pa.Table.from_pylist(
            [row for group in rows.values() for row in group]
        )
        figures |= breakdown_figures(rows)
    if len(trades.net) and trades.known:
        figures[DTE_WEEKDAY] = dte_weekday(trades, view.session_dte is not None)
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
        COSTS,
        MAE_MFE_CREDIT,
        DTE_WEEKDAY,
        *(f"{NAME}_{name}_mean" for name in TITLES),
    ),
    compute,
)
