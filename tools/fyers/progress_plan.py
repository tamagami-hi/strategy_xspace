import math
from collections.abc import Callable
from dataclasses import dataclass
from datetime import date, timedelta
from statistics import mean, median

from tools.fyers.coverage import CONTRACT_KINDS
from tools.fyers.estimate import (
    EXPECTED_MINUTE_FROM,
    guessed_contracts,
    list_windows,
    spot_windows,
    todays,
)
from tools.fyers.masters import Master
from tools.fyers.progress_index import Index, Series, Window
from tools.fyers.universe import (
    EXPIRED_FROM,
    Stage,
    active_contracts,
    derivatives,
    exchange_of,
    listings,
    tokens,
)

SPAN = 100
EXPECTED = EXPECTED_MINUTE_FROM.toordinal()


@dataclass(frozen=True)
class Pending:
    first: int
    last: int
    cover: int
    requests: int
    estimated: bool
    refused: bool = False


def uncovered(lo: int, hi: int, kept: tuple[Window, ...]) -> list[tuple[int, int]]:
    found, at = [], lo
    for window in sorted(kept, key=lambda w: w.first):
        if window.first > at:
            found.append((at, min(window.first - 1, hi)))
        at = max(at, window.last + 1)
        if at > hi:
            return [span for span in found if span[0] <= span[1]]
    if at <= hi:
        found.append((at, hi))
    return [span for span in found if span[0] <= span[1]]


def beyond(oldest: int, spot: bool) -> int:
    if spot and oldest > EXPECTED:
        return math.ceil((oldest - EXPECTED) / SPAN) + 1
    return 1


def series_pending(
    index: Index,
    symbol: str,
    series: Series,
    failing: tuple[Window, ...],
    top: int,
    kinds: tuple[str, ...],
    spot: bool,
) -> list[Pending]:
    ended = index.has_ended(symbol, series, kinds)
    oldest = min(w.first for w in (*series.kept, *failing))
    if ended:
        lo = oldest
    elif spot and oldest > EXPECTED:
        lo = EXPECTED
    else:
        lo = oldest - SPAN
    found = []
    for first, last in uncovered(lo, top, series.kept):
        refused = [w for w in failing if w.first <= last and w.last >= first]
        open_end = not ended and first == lo
        requests = beyond(oldest, spot) if open_end else max(1, len(refused))
        found.append(Pending(first, last, 1, requests, open_end, bool(refused)))
    return found


@dataclass(frozen=True)
class Sources:
    index: Index
    minis: dict[str, dict[str, Master]]
    plan: date
    read: Callable
    by_place: dict[str, list[tuple[str, Series]]]
    fetched: dict[str, list[int]]
    windows: dict[date, list[tuple[date, date]]]


def walk_pending(
    src: Sources,
    symbol: str,
    top: int,
    kinds: tuple[str, ...],
    spot: bool,
    fresh: Pending,
) -> list[Pending]:
    series = src.index.series.get(symbol)
    failing = () if series is None else src.index.failing(symbol, series, src.plan)
    if series is None or not (series.kept or failing):
        return [fresh]
    return series_pending(src.index, symbol, series, failing, top, kinds, spot)


def spot_pending(src: Sources, symbol: str, kind: str, requests: int) -> list[Pending]:
    top = src.plan.toordinal() - 1
    fresh = Pending(EXPECTED, top, 1, requests, True)
    return walk_pending(src, symbol, top, (kind,), True, fresh)


def sources(index: Index, minis, plan: date, read: Callable) -> Sources:
    by_place = {
        place: [(s, index.series[s]) for s in sorted(symbols) if s in index.series]
        for place, symbols in index.places.items()
    }
    fetched: dict[str, list[int]] = {}
    for (underlying, _), count in index.contract_counts.items():
        fetched.setdefault(underlying, []).append(count)
    windows = {floor: list_windows(floor, plan) for floor in EXPIRED_FROM.values()}
    return Sources(index, minis, plan, read, by_place, fetched, windows)


def split(masters: dict[str, Master]) -> dict[str, dict[str, Master]]:
    by_token = tokens(masters)
    spots = {item.symbol: item for item in listings(masters, "NSE_CM", "BSE_CM")}
    grouped: dict[str, list] = {}
    for item in derivatives(masters):
        underlying = by_token.get(item.underlying_token)
        if underlying is not None:
            grouped.setdefault(underlying, []).append(item)
    return {
        underlying: {
            "NSE_CM": Master((spots[underlying],), 0),
            "NSE_FO": Master(tuple(items), 0),
        }
        for underlying, items in grouped.items()
    }


def per_expiry(fetched: list[int], listed: dict[date, int]) -> int:
    if fetched:
        return round(mean(fetched))
    return int(median(listed.values())) if listed else 0


def contracts_pending(
    src: Sources, underlying: str, expiry: date, guess: int
) -> list[Pending]:
    first, last = expiry.toordinal() - SPAN + 1, expiry.toordinal()
    key = f"lists/contracts/{underlying}/{expiry}"
    count = src.index.contract_counts.get((underlying, expiry.isoformat()))
    if count is None:
        refused = key in src.index.refused_lists
        return [Pending(first, last, 1, 1 + guess, True, refused)]
    started = src.by_place.get(f"{underlying}/{expiry}", [])
    found = []
    if count > len(started):
        listed = src.index.distinct_contracts(underlying, expiry.isoformat(), src.read)
        left = listed - len(started)
        if left > 0:
            found.append(Pending(first, last, left, left, True))
    fresh = Pending(first, last, 1, 1, True)
    for symbol, _ in started:
        found += walk_pending(src, symbol, last, CONTRACT_KINDS, False, fresh)
    return found


def expiries_pending(
    src: Sources, underlying: str, floor: date
) -> tuple[list[Pending], set[date]]:
    found, expiries = [], set()
    for first, last in src.windows[floor]:
        key = f"lists/expiries/{underlying}/{first}_{last}"
        listed = (
            src.index.expiries_in(key, src.read)
            if key in src.index.kept_lists
            else None
        )
        if listed is not None:
            expiries |= {d for d in listed if d < src.plan}
            continue
        mini = src.minis.get(underlying, {})
        guess = guessed_contracts(mini, underlying, first, last + timedelta(1))
        per = per_expiry(src.fetched.get(underlying, []), todays(mini, underlying))
        requests = 1 + (guess[0] * (1 + per) if guess else 0)
        refused = key in src.index.refused_lists
        span = (first.toordinal() - SPAN + 1, last.toordinal())
        found.append(Pending(*span, 1, requests, True, refused))
    return found, expiries


def underlying_pending(src: Sources, underlying: str) -> list[Pending]:
    found: list[Pending] = []
    floor = EXPIRED_FROM.get(exchange_of(underlying))
    if floor is not None:
        found, expiries = expiries_pending(src, underlying, floor)
        listed_today = todays(src.minis.get(underlying, {}), underlying)
        guess = per_expiry(src.fetched.get(underlying, []), listed_today)
        for expiry in sorted(expiries):
            found += contracts_pending(src, underlying, expiry, guess)
    for contract in active_contracts(
        src.minis.get(underlying, {}), underlying, src.plan
    ):
        top = last_day(contract.expiry, src.plan)
        fresh = Pending(top - SPAN + 1, top, 1, 1, True)
        kinds = (contract.kind,)
        found += walk_pending(src, contract.symbol, top, kinds, False, fresh)
    return found


def last_day(expiry: date, plan: date) -> int:
    return expiry.toordinal() if expiry <= plan else plan.toordinal() - 1


def stage_pending(src: Sources, stage: Stage) -> list[Pending]:
    found = []
    requests = spot_windows(src.plan)
    for symbol in stage.spots:
        found += spot_pending(src, symbol, stage.spot_kind, requests)
    for underlying in stage.underlyings:
        found += underlying_pending(src, underlying)
    return found


def expiry_counts(src: Sources, stage: Stage) -> tuple[int, int]:
    listed = fetched = 0
    for underlying in stage.underlyings:
        floor = EXPIRED_FROM.get(exchange_of(underlying))
        found: set[date] = set()
        for first, last in src.windows.get(floor, []) if floor else []:
            key = f"lists/expiries/{underlying}/{first}_{last}"
            found |= {d for d in src.index.expiries.get(key) or () if d < src.plan}
        listed += len(found)
        fetched += sum(
            (underlying, d.isoformat()) in src.index.contract_counts for d in found
        )
    return listed, fetched


def stage_done(index: Index, stage: Stage) -> int:
    spots = sum(index.spot_done[s] for s in stage.spots)
    return spots + sum(index.underlying_done[u] for u in stage.underlyings)
