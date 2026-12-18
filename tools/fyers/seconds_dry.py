import math
from collections import Counter
from datetime import date

from tools.fyers.greeks import GREEKS, REFUSED
from tools.fyers.ist import day_start
from tools.fyers.masters import Master
from tools.fyers.rawstore import Raw
from tools.fyers.seconds_plan import (
    EXPIRED,
    LIVE,
    ONE_DAY,
    SECONDS,
    by_expiry,
    expiries_key,
    list_span,
    spot_key,
)
from tools.fyers.universe import FIRST_UNDERLYINGS, active_contracts

TRADING_WINDOW = 30
WEEKEND = 5
CONTRACT_ENDPOINTS = frozenset({LIVE, EXPIRED, GREEKS})


def refused_edge(edges: list[dict], spot: str) -> date | None:
    found = None
    for entry in edges:
        if entry.get("spot") != spot or entry.get("how") != "refused":
            continue
        try:
            found = date.fromisoformat(str(entry.get("day")))
        except ValueError:
            continue
    return found


def reached(found: list[date], day: date, edge: date | None) -> bool:
    if edge is not None:
        return day <= edge
    return sum(d.weekday() < WEEKEND for d in found) >= TRADING_WINDOW


def span(today: date, edge: date | None) -> list[date]:
    found: list[date] = []
    day = today - ONE_DAY
    while not reached(found, day, edge):
        found.append(day)
        day -= ONE_DAY
    return found


def kept_contracts(raw: Raw) -> Counter:
    counts: Counter = Counter()
    for entry in raw.entries():
        parts = entry["key"].split("/")
        if (
            len(parts) == 6
            and parts[0] == SECONDS
            and parts[1] in CONTRACT_ENDPOINTS
            and entry.get("s") != REFUSED
        ):
            counts[(parts[2], parts[5].split("-")[0])] += 1
    return counts


def trades(raw: Raw, spot: str, day: date) -> bool:
    kept = raw.done.get(spot_key(spot, day))
    if kept is None:
        return day.weekday() < WEEKEND
    return bool(kept.get("candles"))


def underlying_count(
    raw: Raw,
    masters: dict[str, Master],
    today: date,
    edge: date | None,
    kept: Counter,
    underlying: str,
) -> tuple[int, str]:
    days = span(today, edge)
    if not days:
        return 0, f"{underlying}: no past day inside the window to ask"
    unkept = [d for d in days if spot_key(underlying, d) not in raw.done]
    trading = [d for d in days if trades(raw, underlying, d)]
    live = active_contracts(masters, underlying, today)
    options, futures = by_expiry(live, "option"), by_expiry(live, "future")
    first = min(options, default=None)
    chain = len(options[first]) if first is not None else 0
    futures_count = sum(map(len, futures.values()))
    a_day = chain + futures_count
    contracts = sum(
        max(0, a_day - kept[(underlying, str(day_start(d)))]) for d in trading
    )
    listed = bool(trading) and (
        expiries_key(underlying, *list_span(min(trading), today)) not in raw.done
    )
    lists = int(listed)
    line = (
        f"{underlying}: {len(unkept)} spot days to ask, {days[-1]} to {days[0]}; "
        f"{len(trading)} trading days assumed; {a_day} contracts a day by the "
        f"{today} masters ({chain} options of {first or 'no expiry'}, "
        f"{futures_count} futures): {contracts} contract requests, "
        f"{lists} list request{'' if lists == 1 else 's'}"
    )
    return len(unkept) + contracts + lists, line


def total_line(total: int, per_minute: int) -> str:
    return (
        f"Total: ~{total} requests, ~{math.ceil(total / per_minute)} min at "
        f"{per_minute} a minute. FYERS alone lists an expired expiry's contracts: "
        "each such list is one more request, and the masters' nearest expiry stands "
        "in for its count. Nothing was called."
    )


def dry_run_lines(
    raw: Raw,
    masters: dict[str, Master],
    today: date,
    edges: list[dict],
    per_minute: int,
) -> list[str]:
    kept = kept_contracts(raw)
    counted = [
        underlying_count(raw, masters, today, refused_edge(edges, u), kept, u)
        for u in FIRST_UNDERLYINGS
    ]
    total = sum(n for n, _ in counted)
    return [
        f"5-second dry run for the days before {today}: FYERS is asked nothing.",
        *(line for _, line in counted),
        total_line(total, per_minute),
    ]
