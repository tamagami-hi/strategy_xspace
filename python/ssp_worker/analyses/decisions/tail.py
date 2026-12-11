import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.conditional import regime_name
from ssp_worker.analyses.decisions.stats import (
    SMALL_SAMPLE,
    SMALL_TEXT,
    known,
    mean_interval,
)
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import GAPS

NAME = "tail"
WORST_DAY = f"{NAME}.worst_day"
ON_MARGIN = f"{NAME}.worst_intraday_on_margin"
RETURN_ON_MARGIN = f"{NAME}.return_on_margin"
WORST = f"{NAME}_worst_days"
SHOWN = 5
WORST_METHOD = "the kept day of the lowest net P&L, with its stored regime labels"
ON_MARGIN_METHOD = (
    "the lowest of each held day's worst intraday mark-to-market over that day's "
    "exchange margin at its peak"
)
RETURN_METHOD = (
    "mean of each held day's net P&L over that day's exchange margin at its peak, "
    "Student 95% interval"
)
UNREAD = "days of unknown P&L: {} of {}; any of them could be worse"
MARGIN_ELSEWHERE = (
    "the full analysis reads no margin: ask for the margin analysis of this view, "
    "which works these out beside the exchange margin"
)
NO_HELD = "no held day has a known margin and a known net P&L"
COLUMNS = (
    ("date", pa.date32()),
    ("net_pnl", pa.int64()),
    ("max_open_loss", pa.int64()),
    ("dte_nearest", pa.int16()),
    ("regime", pa.string()),
    ("margin", pa.int64()),
    ("mtm_share_of_margin", pa.float64()),
)


def kept_days(view: View) -> list[dict]:
    rows = view.daily.to_pylist()
    kept = [row for row in rows if row["kept"] and row["status"] not in GAPS]
    return sorted(kept, key=lambda row: row["date"])


def margins_of(view: View) -> dict | None:
    if view.margin is None:
        return None
    return {row["date"]: row["m_t"] for row in view.margin.rows.to_pylist()}


def regime_text(labels) -> str | None:
    found = list(labels or ())
    if not found:
        return None
    return ", ".join(f"{regime_name(name)} {label}" for name, label in found)


def share(value, margin) -> float | None:
    return None if value is None or not margin else value / margin


def worst_rows(days: list[dict], margins: dict | None) -> list[dict]:
    known_days = [row for row in days if row["net_pnl"] is not None]
    rows = []
    for row in sorted(known_days, key=lambda row: (row["net_pnl"], row["date"]))[
        :SHOWN
    ]:
        margin = None if margins is None else margins.get(row["date"])
        rows.append(
            {
                "date": row["date"],
                "net_pnl": row["net_pnl"],
                "max_open_loss": row["max_open_loss"],
                "dte_nearest": row["dte_nearest"],
                "regime": regime_text(row["regime_labels"]),
                "margin": margin,
                "mtm_share_of_margin": share(row["max_open_loss"], margin),
            }
        )
    return rows


def worst_item(days: list[dict], rows: list[dict]) -> dict:
    unknown = sum(1 for row in days if row["net_pnl"] is None)
    if unknown:
        params = {"reason": UNREAD.format(unknown, len(days))}
        return item(None, len(days), "paise", WORST_METHOD, params)
    if not rows:
        return item(None, 0, "paise", WORST_METHOD, {"reason": "no kept day"})
    worst = rows[0]
    labels = dict(
        next(r["regime_labels"] for r in days if r["date"] == worst["date"]) or ()
    )
    params = {"date": worst["date"].isoformat(), "regime_labels": labels}
    return item(worst["net_pnl"], len(days), "paise", WORST_METHOD, params)


def margin_items(days: list[dict], margins: dict | None) -> dict:
    if margins is None:
        return {
            ON_MARGIN: item(
                None, 0, "fraction", ON_MARGIN_METHOD, {"reason": MARGIN_ELSEWHERE}
            ),
            RETURN_ON_MARGIN: item(
                None, 0, "fraction", RETURN_METHOD, {"reason": MARGIN_ELSEWHERE}
            ),
        }
    held = [row for row in days if row["date"] in margins]
    unknown = sum(1 for row in held if not margins[row["date"]])
    params = {"days_of_unknown_margin": unknown}
    falls = [
        row["max_open_loss"] / margins[row["date"]]
        for row in held
        if margins[row["date"]] and row["max_open_loss"] is not None
    ]
    returns = [
        row["net_pnl"] / margins[row["date"]]
        for row in held
        if margins[row["date"]] and row["net_pnl"] is not None
    ]
    if not falls:
        on = item(None, 0, "fraction", ON_MARGIN_METHOD, params | {"reason": NO_HELD})
    else:
        on = item(min(falls), len(falls), "fraction", ON_MARGIN_METHOD, params)
    mean, low, high = mean_interval(known(returns))
    if mean is None:
        back = item(None, 0, "fraction", RETURN_METHOD, params | {"reason": NO_HELD})
    else:
        noted = params | (
            {"reading": SMALL_TEXT} if len(returns) < SMALL_SAMPLE else {}
        )
        ci = None if low is None else [low, high]
        back = item(mean, len(returns), "fraction", RETURN_METHOD, noted, ci)
    return {ON_MARGIN: on, RETURN_ON_MARGIN: back}


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    days = kept_days(view)
    margins = margins_of(view)
    rows = worst_rows(days, margins)
    return Output(
        items={WORST_DAY: worst_item(days, rows)} | margin_items(days, margins),
        tables={WORST: pa.Table.from_pylist(rows, schema=pa.schema(list(COLUMNS)))},
    )


ANALYSIS = Analysis(
    NAME, (WORST_DAY, ON_MARGIN, RETURN_ON_MARGIN), (WORST,), (), compute
)
