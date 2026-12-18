from collections import Counter
from dataclasses import dataclass
from datetime import date, timedelta

import numpy as np

from ssp_worker.inputs import RunKept, View
from ssp_worker.series import Market, Trades, market_of, trades_of
from ssp_worker.trading_clock import (
    FEWEST_NIGHTS,
    HOURS_DIFFER,
    NO_CLOSED,
    NO_HOURS,
    Clock,
    Nights,
    bounds,
    ist_date,
    nights_of,
    share_of,
    span,
)

MS_PER_YEAR = 365 * 86_400_000
FROM_CANDLES = "candles"
MS_PER_SECOND = 1000
NO_EXIT = "it has no exit"
NO_TIME = "it was held no time"
NO_ROW = "the market table holds no row for a day it was held"
NO_IV = "the ATM IV at its entry second is unknown"
NO_ENTRY_READ = (
    "the run keeps no ATM IV at its entries: it was made before they were kept"
)
NO_ENTRY_KEPT = "the run kept no ATM IV at its entry second"
NO_TRIAL_IV = "the run kept no entry IV, since a sweep's trial keeps none"
NO_CANDLE_IV = "a candle run without candles.iv reads no ATM IV"
NO_REALISED = "the realised variance of a day it was held is unknown"
NO_GAP = "the spot's move over a night it was held is unknown"
NO_DTE = "its DTE is unknown, so its IV's expiry is"
NO_LEFT = "its IV's expiry had passed at its entry"
NO_CLOCK = "it was held outside every session and the nights between them"
NO_SHARE = (
    "the share of a session and its night's variance a session carries is "
    "unknown up to its entry: it needs the variance of at least "
    f"{FEWEST_NIGHTS} nights of the market table"
)
NO_TRADE = "the view holds no trade"
CLOCKED = (HOURS_DIFFER, NO_CLOSED, NO_HOURS)


@dataclass(frozen=True)
class Hold:
    entry_ts: float
    exit_ts: float
    iv: float
    implied: float
    realised: float
    reason: str | None
    years: float = np.nan


def realised_over(
    market: Market, hours, entry: float, exit: float
) -> tuple[float, str | None]:
    first, last = ist_date(entry), ist_date(exit)
    for day in (first, last):
        if day not in market.dates:
            return np.nan, NO_ROW
    days = [day for day in market.dates if first <= day <= last]
    places = [market.dates.index(day) for day in days]
    total = 0.0
    for at, (day, place) in enumerate(zip(days, places)):
        session = bounds(hours, day)
        if isinstance(session, str):
            return np.nan, session
        opened, closed = session
        overlap = min(exit, closed) - max(entry, opened)
        if overlap > 0:
            variance = market.realised_var[place]
            if np.isnan(variance):
                return np.nan, NO_REALISED
            total += variance * overlap / (closed - opened)
        if at + 1 == len(days):
            continue
        after = bounds(hours, days[at + 1])
        if isinstance(after, str):
            return np.nan, after
        if exit < after[0]:
            continue
        with np.errstate(invalid="ignore", divide="ignore"):
            move = np.log(market.spot_open[places[at + 1]] / market.spot_close[place])
        if np.isnan(move):
            return np.nan, NO_GAP
        total += move**2
    return total, None


@dataclass(frozen=True)
class EntryIvs:
    by_second: dict[int, float | None] | None
    absent: str
    unread_days: frozenset


def unread_days(view: View, kept: RunKept | None) -> frozenset:
    if kept is None or not kept.candles or kept.iv is not None:
        return frozenset()
    rows = view.daily.select(["date", "data_source"]).to_pylist()
    return frozenset(row["date"] for row in rows if row["data_source"] == FROM_CANDLES)


def entry_ivs(view: View) -> EntryIvs:
    kept = view.run_kept
    absent = NO_TRIAL_IV if kept is not None and kept.trial else NO_ENTRY_READ
    days = unread_days(view, kept)
    if view.entry_iv is None:
        return EntryIvs(None, absent, days)
    rows = view.entry_iv.to_pylist()
    by_second = {row["ts"] // MS_PER_SECOND: row["atm_iv"] for row in rows}
    return EntryIvs(by_second, absent, days)


def entry_iv(ivs: EntryIvs, entry: float, day: date) -> tuple[float, str | None]:
    if ivs.by_second is None:
        return np.nan, ivs.absent
    second = int(entry) // MS_PER_SECOND
    iv = ivs.by_second.get(second)
    if iv is not None and not np.isnan(iv):
        return float(iv), None
    if day in ivs.unread_days:
        return np.nan, NO_CANDLE_IV
    return np.nan, NO_IV if second in ivs.by_second else NO_ENTRY_KEPT


def clock_years(hours, closed, nights: Nights, trades: Trades, place: int):
    entry = trades.entry_ts[place]
    exit = entry + trades.holding_seconds[place] * MS_PER_SECOND
    dte = trades.dte[place]
    if np.isnan(dte):
        return NO_DTE
    expiry_day = ist_date(entry) + timedelta(days=int(dte))
    closing = bounds(hours, expiry_day)
    if isinstance(closing, str):
        return closing
    expiry = closing[1]
    whole = span(hours, closed, entry, expiry)
    if isinstance(whole, str):
        return whole
    if whole.sessions + whole.nights <= 0:
        return NO_LEFT
    held = span(hours, closed, entry, exit)
    if isinstance(held, str):
        return held
    if held.sessions + held.nights <= 0:
        return NO_CLOCK
    clock = nights.at(ist_date(entry))
    share = share_of(held, whole, clock)
    if share is None:
        return clock.reason or NO_SHARE
    return (expiry - entry) / MS_PER_YEAR * share


def hold_of(market: Market, view: View, ivs, nights: Nights, trades, place) -> Hold:
    entry = trades.entry_ts[place]
    seconds = trades.holding_seconds[place]
    exit = entry + seconds * MS_PER_SECOND
    if np.isnan(seconds):
        return Hold(entry, np.nan, np.nan, np.nan, np.nan, NO_EXIT)
    if seconds <= 0:
        return Hold(entry, exit, np.nan, np.nan, np.nan, NO_TIME)
    day = trades.dates[place]
    if day not in market.dates:
        return Hold(entry, exit, np.nan, np.nan, np.nan, NO_ROW)
    iv, unread = entry_iv(ivs, entry, day)
    if unread is not None:
        return Hold(entry, exit, iv, np.nan, np.nan, unread)
    realised, reason = realised_over(market, view.hours, entry, exit)
    years = clock_years(view.hours, view.closed, nights, trades, place)
    if isinstance(years, str):
        return Hold(entry, exit, iv, np.nan, realised, reason or years)
    return Hold(entry, exit, iv, iv**2 * years, realised, reason, years)


def clock_of(view: View) -> Clock:
    market, trades = market_of(view), trades_of(view)
    if market is None:
        return Clock(None, 0)
    if len(trades.entry_ts) == 0:
        return Clock(None, 0, NO_TRADE)
    last = ist_date(max(trades.entry_ts))
    return nights_of(market, view.closed).at(last)


def holds_of(view: View) -> list[Hold]:
    market, trades, ivs = market_of(view), trades_of(view), entry_ivs(view)
    nights = nights_of(market, view.closed)
    return [
        hold_of(market, view, ivs, nights, trades, place)
        for place in range(len(trades.net))
    ]


def spread_of(hold: Hold) -> float:
    if hold.reason is not None:
        return np.nan
    return float(hold.iv - np.sqrt(hold.realised / hold.years))


def known(holds: list[Hold]) -> list[Hold]:
    return [hold for hold in holds if hold.reason is None]


def premium(holds: list[Hold]) -> float | None:
    found = known(holds)
    if not found:
        return None
    years = sum(hold.years for hold in found)
    return sum(hold.implied - hold.realised for hold in found) / years


def iv_less_realised(holds: list[Hold]) -> float | None:
    found = known(holds)
    if not found:
        return None
    years = sum(hold.years for hold in found)
    gaps = (hold.years * spread_of(hold) for hold in found)
    return float(sum(gaps) / years)


def causes(holds: list[Hold]) -> dict[str, int]:
    return dict(Counter(hold.reason for hold in holds if hold.reason is not None))


def cause_days(holds: list[Hold]) -> dict[str, int]:
    days: dict[str, set] = {}
    for hold in holds:
        if hold.reason is not None:
            days.setdefault(hold.reason, set()).add(ist_date(hold.entry_ts))
    return {reason: len(found) for reason, found in days.items()}
