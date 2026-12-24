from collections import Counter
from datetime import datetime

import numpy as np
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.bars import bars
from ssp_worker.inputs import View
from ssp_worker.market_hours import IST
from ssp_worker.mean_interval import mean_interval
from ssp_worker.report import item
from ssp_worker.series import GAPS, rupees

NAME = "cost_sensitivity"
LEVELS = (0, 5_000_000, 10_000_000, 20_000_000)
NANO = 10**9
KEYS = {
    0: f"{NAME}.net_pnl_at_0pct",
    5_000_000: f"{NAME}.net_pnl_at_0_5pct",
    10_000_000: f"{NAME}.net_pnl_at_1pct",
    20_000_000: f"{NAME}.net_pnl_at_2pct",
}
EVERY_FILL, ENTRY_ONLY, EXIT_ONLY = "every_fill", "entry_only", "exit_only"
SETTLEMENT = "expiry"
METHOD = (
    "the view's kept days' gross P&L less a slippage percentage of each fill's price "
    "and quantity, the moved price on the fill's tick where the view names one, "
    "summed and rounded up by the day as ssp-core's adjustment does, "
    "less the charges as run"
)
AS_RUN = "charges as run"
CHARGES = (
    f"{AS_RUN}: the view's own charges, at its prices; the dashboard's adjustment "
    "charges each fill again at its moved price, so a turnover charge (STT, "
    "exchange, stamp, GST) differs from these by the change in turnover"
)
UNREAD = "days of unknown gross P&L or charges: {} of {}"
NO_PRICE = "days with a fill of unknown price: {} of {}"
DISAGREES = (
    "this view's own percentage, worked from its trades, differs from its stored "
    "line on {} day{}, so the levels cannot be mirrored from the files"
)
LEFT_OUT = (
    "a position left out with a lost day has fills on {} kept day{}, which are not "
    "among this view's trades, so the levels cannot be worked from them"
)
COLUMNS = (
    ("slippage_pct", pa.float64()),
    ("slippage_paise", pa.int64()),
    ("net_pnl", pa.float64()),
    ("mean_daily_net_pnl", pa.float64()),
    ("low", pa.float64()),
    ("high", pa.float64()),
    ("days", pa.int64()),
    ("share_of_zero", pa.float64()),
)


def ist_date(ts: int):
    return datetime.fromtimestamp(ts / 1000, IST).date()


def fills_of(trade: dict) -> list[tuple]:
    short = trade["side"] < 0
    entry = trade["entry_fill_id"]
    found = [
        (trade["entry_date"], trade["entry_price"], trade["quantity"], True, False)
        + (entry, short)
    ]
    if trade["exit_fill_id"] is not None:
        day = None if trade["exit_ts"] is None else ist_date(trade["exit_ts"])
        settled = trade["exit_reason"] == SETTLEMENT
        exit_fill = (trade["exit_fill_id"], not short)
        found.append(
            (day, trade["exit_price"], trade["quantity"], False, settled) + exit_fill
        )
    return found


def moved_nano(price: int, ppb: int, sold: bool, tick: int | None, option: bool) -> int:
    if tick is None or ppb == 0:
        return price * ppb
    step = tick * NANO
    if sold:
        moved = price * (NANO - ppb)
        ticked = moved // step * step
        floor = min(tick, price) * NANO if option else ticked
        return price * NANO - max(ticked, floor)
    moved = price * (NANO + ppb)
    return -(-moved // step) * step - price * NANO


def in_scope(scope: str, opens: bool, settled: bool) -> bool:
    if settled:
        return False
    if scope == ENTRY_ONLY:
        return opens
    return not opens if scope == EXIT_ONLY else True


def kept_days(view: View) -> list[dict]:
    rows = view.daily.to_pylist()
    return sorted(
        (row for row in rows if row["kept"] and row["status"] not in GAPS),
        key=lambda row: row["date"],
    )


def day_lines(view: View, ppb: int, scope: str) -> dict:
    kept = {row["date"] for row in kept_days(view)}
    nano = dict.fromkeys(sorted(kept), 0)
    ticks = view.fill_ticks or {}
    for trade in view.trades.to_pylist():
        option = trade["option_type"] is not None
        for day, price, quantity, opens, settled, fill, sold in fills_of(trade):
            if day not in kept or not in_scope(scope, opens, settled):
                continue
            if price is None or nano[day] is None:
                nano[day] = None
                continue
            moved = moved_nano(price, ppb, sold, ticks.get(fill), option)
            nano[day] += moved * quantity
    return {
        day: None if total is None else -(-total // NANO) for day, total in nano.items()
    }


def scope_of(view: View) -> str:
    return view.record["settings"].get("slippage_scope") or EVERY_FILL


def disagreements(view: View, scope: str) -> int:
    own = view.record["settings"].get("slippage_pct_ppb")
    if own is None:
        return 0
    lines = day_lines(view, own, scope)
    return sum(
        1
        for row in kept_days(view)
        if row["pct_slippage"] is not None and lines[row["date"]] != row["pct_slippage"]
    )


def level_of(view: View, ppb: int, scope: str) -> dict:
    lines = day_lines(view, ppb, scope)
    nets = []
    for row in kept_days(view):
        line, gross, charges = lines[row["date"]], row["gross_pnl"], row["charges"]
        known = None not in (line, gross, charges)
        nets.append(gross - line - charges if known else None)
    return {"nets": nets, "line": lines}


def days_of_left_out_fills(view: View) -> int:
    lost = [
        row["date"]
        for row in view.daily.to_pylist()
        if row["status"] in GAPS
        and row["data_source"] is not None
        and row["gross_pnl"] is None
    ]
    if not lost:
        return 0
    trades = view.trades.to_pylist()
    opened = {trade["entry_date"] for trade in trades}
    closed = Counter(ist_date(row["exit_ts"]) for row in trades if row["exit_ts"])

    def lacks_a_fill(row: dict) -> bool:
        entered = row["first_entry_ts"] is not None and row["charges"]
        unopened = entered and row["date"] not in opened and row["date"] < max(lost)
        return bool(unopened) or row["trades"] > closed[row["date"]]

    return sum(1 for row in kept_days(view) if lacks_a_fill(row))


def why_unknown(view: View, levels: dict, scope: str) -> str | None:
    days = kept_days(view)
    unread = sum(
        1 for row in days if row["gross_pnl"] is None or row["charges"] is None
    )
    if unread:
        return UNREAD.format(unread, len(days))
    priceless = sum(1 for line in levels[LEVELS[-1]]["line"].values() if line is None)
    if priceless:
        return NO_PRICE.format(priceless, len(days))
    left_out = days_of_left_out_fills(view)
    if left_out:
        return LEFT_OUT.format(left_out, "" if left_out == 1 else "s")
    wrong = disagreements(view, scope)
    if wrong:
        return DISAGREES.format(wrong, "" if wrong == 1 else "s")
    return None


def row_of(ppb: int, found: dict, zero: float | None) -> dict:
    nets = np.array(found["nets"], dtype=np.float64)
    mean, low, high = mean_interval(nets)
    total = float(nets.sum())
    return {
        "slippage_pct": ppb / NANO,
        "slippage_paise": sum(found["line"].values()),
        "net_pnl": total,
        "mean_daily_net_pnl": mean,
        "low": low,
        "high": high,
        "days": len(nets),
        "share_of_zero": total / zero if zero else None,
    }


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    scope = scope_of(view)
    levels = {ppb: level_of(view, ppb, scope) for ppb in LEVELS}
    reason = why_unknown(view, levels, scope)
    n = len(kept_days(view))
    params = {"scope": scope, "charges": CHARGES}
    if view.record["settings"].get("slippage_pct_ppb") is not None:
        params |= {"agrees_with_view": reason is None}
    if reason is not None:
        params |= {"reason": reason}
        items = {KEYS[ppb]: item(None, n, "paise", METHOD, params) for ppb in LEVELS}
        return Output(
            items=items,
            tables={NAME: pa.Table.from_pylist([], schema=pa.schema(list(COLUMNS)))},
        )
    zero = float(sum(levels[0]["nets"]))
    rows = [row_of(ppb, levels[ppb], zero) for ppb in LEVELS]
    items = {
        KEYS[ppb]: item(row["net_pnl"], n, "paise", METHOD, params)
        for ppb, row in zip(LEVELS, rows)
    }
    figure = bars(
        [f"{row['slippage_pct'] * 100:g}%" for row in rows],
        [rupees(row["net_pnl"]) for row in rows],
        f"Net P&L at each slippage percentage, {AS_RUN}",
        "slippage, % of each fill's price",
        "₹ net P&L",
        [f"{row['days']} days" for row in rows],
    )
    return Output(
        items=items,
        tables={NAME: pa.Table.from_pylist(rows, schema=pa.schema(list(COLUMNS)))},
        figures={NAME: figure},
    )


ANALYSIS = Analysis(NAME, tuple(KEYS.values()), (NAME,), (NAME,), compute)
