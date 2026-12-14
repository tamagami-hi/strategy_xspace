from dataclasses import replace
from datetime import date, datetime

from builders import NANO, day_row, table_of, trade_row, view_of

from ssp_worker.market_hours import IST
from ssp_worker.position_inputs import POSITIONS


def at(day: date, hour: int, minute: int) -> int:
    return int(
        datetime(day.year, day.month, day.day, hour, minute, tzinfo=IST).timestamp()
        * 1000
    )


def leg(day, trade_id, net, entry, exit_, **changed):
    return trade_row(
        day,
        net,
        trade_id=trade_id,
        entry_ts=entry,
        exit_ts=exit_,
        **changed,
    )


def position(number, legs, net, **changed):
    entry = min(row["entry_ts"] for row in legs)
    exits = [row["exit_ts"] for row in legs]
    row = {
        "position": number,
        "book": 0,
        "legs": len(legs),
        "entry_ts": entry,
        "exit_ts": None if None in exits else max(exits),
        "entry_date": legs[0]["entry_date"],
        "dte": legs[0]["dte"],
        "gross_pnl": sum(row["gross_pnl"] for row in legs),
        "spread_slippage": 0,
        "charges": 0,
        "pct_slippage": None,
        "net_pnl": int(net * NANO),
        "mae": -1_000,
        "mfe": 1_000,
        "holding_seconds": 3600,
    }
    return row | changed


def straddle(
    day, number, net, hour=9, minute=20, dte=1, underlying="NIFTY", vix=None, **changed
):
    entry, exit_ = at(day, hour, minute), at(day, 15, 0)
    shared = {"dte": dte, "underlying": underlying, "vix_entry": vix}
    call = leg(day, 2 * number - 1, net / 2, entry, exit_, option_type="CE", **shared)
    put = leg(day, 2 * number, net / 2, entry, exit_, option_type="PE", leg=2, **shared)
    return (call, put), position(number, (call, put), net, **changed)


def positions_view(held, nets_by_day=None, market=None, **record):
    trades = [row for legs, _ in held for row in legs]
    rows = [entry for _, entry in held]
    days = nets_by_day or {}
    if not days:
        for legs, entry in held:
            net = entry["net_pnl"]
            day = entry["entry_date"]
            if net is None or days.get(day, 0) is None:
                days[day] = None
            else:
                days[day] = days.get(day, 0) + net / NANO
    daily = [day_row(day, net) for day, net in sorted(days.items())]
    view = view_of(daily, trades, market, **record)
    return replace(view, positions=table_of(rows, POSITIONS))
