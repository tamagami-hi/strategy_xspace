import math
from collections import Counter

import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.decisions.adjusted import adjusted
from ssp_worker.analyses.decisions.exits_sweep import NANO, Fill, fill_of
from ssp_worker.analyses.decisions.held import held_of
from ssp_worker.analyses.decisions.stats import SMALL_SAMPLE, small_text
from ssp_worker.analyses.decisions.triggers import NO_ADJUSTMENT
from ssp_worker.inputs import View
from ssp_worker.mean_interval import day_interval
from ssp_worker.report import item

NAME = "holding"
OVER = f"{NAME}.over_holding_on"
METHOD = (
    "per adjustment, a stop or a target that opened lazy legs (a target is scored as "
    "a stop is): the net P&L as run of the stopped leg and the legs it opened, less "
    "the stopped leg's net P&L had it been held to the position's own exit: the last "
    "exit of the other legs held at the stop, as run, or when it was the position's "
    "only leg, the strategy's time exit plus the run's fill delay; priced from the "
    "market read at that second by the run's fill model (the touch shown on a "
    "per-second day, the close moved by the run's candle slippage on a candle day), "
    "or at an expiry settlement the run's own settlement value; its charges as run, "
    "and the view's slippage percentage moved to the price held to where the view "
    "slips its exits, none on a settlement; the base view only; mean with a Student "
    "95% interval clustered by day. What the added legs moved in an overall rule "
    "stays as run"
)
SETTLED = "settlement"
NO_READ = (
    "the market read gave no held-on prices: ask for the attribution again to "
    "read the stopped legs' prices after their stops"
)
NO_STOP_READ = "the market read names no price for its stop"
NOT_IN_VIEW = "the stopped leg is not in this view"
UNKNOWN_NET = "the stopped leg's net P&L is unknown"
UNKNOWN_ADDED = "a leg it opened has an unknown net P&L"
CAUSES = {
    "no_document": "the run's strategy document cannot be read to name the stopped leg",
    "no_stopped_trade": "the stopped leg's trade is not in the run",
    "no_time_exit": (
        "it was the position's only leg and the strategy has no intraday time exit to "
        "hold it to"
    ),
    "other_leg_not_ended": "a leg held at the stop has no exit",
    "not_expiring": (
        "the position's other legs settled at expiry, and the stopped leg expires on "
        "another day"
    ),
    "no_settlement_spot": (
        "the run's log gives no settlement spot for the day the position settled"
    ),
    "no_market_data": "the day of the position's exit will not open",
    "no_minute_file": "no 1-minute file holds the day of the position's exit",
    "minute_day_not_opened": "the 1-minute file of the position's exit will not open",
    "no_candle_folder": "the candle folder is not configured",
    "axis_untrusted": "the day's strike axis is not trusted (a schema-1 day)",
    "no_frame": "no frame at the second the position's other legs exited",
    "no_price": "no price on the side the stopped leg would have closed at",
    "no_candle_slippage": "the run names no candle slippage for a candle day",
}
COLUMNS = (
    ("date", pa.date32()),
    ("stop_ts", pa.int64()),
    ("stopped_leg", pa.string()),
    ("rule", pa.string()),
    ("legs_added", pa.int64()),
    ("added_net_pnl", pa.float64()),
    ("stopped_net_pnl", pa.float64()),
    ("held_net_pnl", pa.float64()),
    ("over_holding_on", pa.float64()),
    ("held_to_ts", pa.int64()),
    ("held_to_price", pa.int64()),
    ("price_basis", pa.string()),
    ("unknown", pa.string()),
)


def known(value: float) -> float | None:
    return None if math.isnan(value) else value


def held_net(leg: dict, net: float, read: dict, fill: Fill) -> float:
    price, own = read["held_to_price"], leg["exit_price"]
    if price is None or own is None:
        return math.nan
    held = net + leg["side"] * leg["quantity"] * (price - own)
    if fill.exits:
        slipped = 0 if read["price_basis"] == SETTLED else price
        held -= fill.ppb * leg["quantity"] * (slipped - own) / NANO
    return held


def why(read: dict | None, place: int | None, net: float, added: float) -> str | None:
    if read is None:
        return NO_STOP_READ
    if read["unknown"] is not None:
        return CAUSES.get(read["unknown"], read["unknown"])
    if place is None:
        return NOT_IN_VIEW
    if math.isnan(net):
        return UNKNOWN_NET
    return UNKNOWN_ADDED if math.isnan(added) else None


def scored_row(stop: tuple, group: list, found: dict) -> dict:
    legs, nets, reads, places = (
        found[key] for key in ("legs", "nets", "reads", "places")
    )
    read = reads.get(stop)
    place = None if read is None else places.get(read["trade_id"])
    added = float(sum(nets[at] for at in group))
    net = math.nan if place is None else nets[place]
    cause = why(read, place, net, added)
    held = math.nan if cause else held_net(legs[place], net, read, found["fill"])
    if cause is None and math.isnan(held):
        cause = CAUSES["no_price"]
    over = math.nan if cause else added + net - held
    read = read or {}
    return {
        "date": stop[0],
        "stop_ts": stop[1],
        "stopped_leg": stop[2],
        "rule": stop[3],
        "legs_added": len(group),
        "added_net_pnl": known(added),
        "stopped_net_pnl": known(net),
        "held_net_pnl": None if cause else held,
        "over_holding_on": None if cause else over,
        "held_to_ts": read.get("held_to_ts"),
        "held_to_price": read.get("held_to_price"),
        "price_basis": read.get("price_basis"),
        "unknown": cause,
    }


def unknown_text(rows: list) -> str:
    causes = Counter(row["unknown"] for row in rows if row["unknown"])
    named = "; ".join(f"{cause} ({count})" for cause, count in sorted(causes.items()))
    return f"{sum(causes.values())} of {len(rows)} adjustments unknown: {named}"


def over_item(rows: list) -> dict:
    count = len(rows)
    if not rows:
        return item(None, 0, "paise", METHOD, {"reason": NO_ADJUSTMENT})
    if any(row["unknown"] for row in rows):
        return item(None, count, "paise", METHOD, {"reason": unknown_text(rows)})
    values = [row["over_holding_on"] for row in rows]
    mean, low, high = day_interval(values, [row["date"] for row in rows])
    params = {"reading": small_text("adjustments")} if count < SMALL_SAMPLE else {}
    ci = None if low is None else [low, high]
    return item(mean, count, "paise", METHOD, params, ci)


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    legs = sorted(
        view.trades.to_pylist(), key=lambda row: (row["entry_ts"], row["trade_id"])
    )
    found = adjusted(view, legs)
    reason = found.reason or (NO_READ if view.held_on is None else None)
    if reason is not None:
        params = {"reason": reason}
        return Output(
            items={OVER: item(None, len(found.groups), "paise", METHOD, params)}
        )
    reads = {
        (row["date"], row["stop_ts"], row["by"], row["on"]): row
        for row in view.held_on.to_pylist()
    }
    given = {
        "legs": legs,
        "nets": [held_of(leg, (leg,)).net for leg in legs],
        "reads": reads,
        "places": {leg["trade_id"]: place for place, leg in enumerate(legs)},
        "fill": fill_of(view),
    }
    rows = [
        scored_row(stop, group, given) for stop, group in zip(found.stops, found.groups)
    ]
    return Output(
        items={OVER: over_item(rows)},
        tables={NAME: pa.Table.from_pylist(rows, schema=pa.schema(list(COLUMNS)))},
    )


ANALYSIS = Analysis(NAME, (OVER,), (NAME,), (), compute)
