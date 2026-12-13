from collections import Counter
from dataclasses import dataclass
from datetime import date, datetime, time

import numpy as np

from ssp_worker.inputs import View
from ssp_worker.market_hours import EXCHANGES, IST, Session, in_force
from ssp_worker.series import Market, Trades, market_of, trades_of

MS_PER_YEAR = 365 * 86_400_000
MS_PER_SECOND = 1000
ENTRY = "entry"
NO_EXIT = "it has no exit"
NO_TIME = "it was held no time"
NO_ROW = "the market table holds no row for {}"
NO_HOURS = "the job lists no session hours"
HOURS_DIFFER = "no one session is in force on {}: the exchanges' sessions differ"
NO_IV = "the ATM IV at its entry second on {} is unknown"
NO_ENTRY_READ = "no smile was read: the ATM IV at its entry second is unknown"
NOT_FIRST_ENTRY = (
    "the smile reads the ATM IV at the day's first entry only, and {}'s was another"
)
NO_REALISED = "the realised variance of {} is unknown"
NO_GAP = "the spot's move over the night after {} is unknown"


@dataclass(frozen=True)
class Hold:
    entry_ts: float
    exit_ts: float
    iv: float
    implied: float
    realised: float
    reason: str | None

    @property
    def years(self) -> float:
        return (self.exit_ts - self.entry_ts) / MS_PER_YEAR


def instant(day: date, moment: time) -> int:
    return int(datetime.combine(day, moment, IST).timestamp() * MS_PER_SECOND)


def bounds(hours: tuple[Session, ...] | None, day: date) -> tuple[int, int] | str:
    if hours is None:
        return NO_HOURS
    found = {
        (row.open, row.close)
        for row in (in_force(list(hours), exchange, day) for exchange in EXCHANGES)
        if row is not None
    }
    if len(found) != 1:
        return HOURS_DIFFER.format(day.isoformat())
    opened, closed = found.pop()
    return instant(day, opened), instant(day, closed)


def ist_date(ts: float) -> date:
    return datetime.fromtimestamp(ts / MS_PER_SECOND, IST).date()


def realised_over(
    market: Market, hours, entry: float, exit: float
) -> tuple[float, str | None]:
    first, last = ist_date(entry), ist_date(exit)
    for day in (first, last):
        if day not in market.dates:
            return np.nan, NO_ROW.format(day.isoformat())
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
                return np.nan, NO_REALISED.format(day.isoformat())
            total += variance * overlap / (closed - opened)
        if at + 1 == len(days) or entry > closed:
            continue
        after = bounds(hours, days[at + 1])
        if isinstance(after, str):
            return np.nan, after
        if exit < after[0]:
            continue
        with np.errstate(invalid="ignore", divide="ignore"):
            move = np.log(market.spot_open[places[at + 1]] / market.spot_close[place])
        if np.isnan(move):
            return np.nan, NO_GAP.format(day.isoformat())
        total += move**2
    return total, None


def entry_ivs(view: View) -> dict[int, float | None] | None:
    if view.smile is None:
        return None
    rows = view.smile.rows.to_pylist()
    return {
        row["ts"] // MS_PER_SECOND: row["iv_atm"]
        for row in rows
        if row["moment"] == ENTRY and row["ts"] is not None
    }


def entry_iv(ivs: dict | None, entry: float, day: date) -> tuple[float, str | None]:
    if ivs is None:
        return np.nan, NO_ENTRY_READ
    second = int(entry) // MS_PER_SECOND
    if second not in ivs:
        return np.nan, NOT_FIRST_ENTRY.format(day.isoformat())
    iv = ivs[second]
    if iv is None or np.isnan(iv):
        return np.nan, NO_IV.format(day.isoformat())
    return float(iv), None


def hold_of(market: Market, hours, ivs, trades: Trades, place: int) -> Hold:
    entry = trades.entry_ts[place]
    seconds = trades.holding_seconds[place]
    exit = entry + seconds * MS_PER_SECOND
    if np.isnan(seconds):
        return Hold(entry, np.nan, np.nan, np.nan, np.nan, NO_EXIT)
    if seconds <= 0:
        return Hold(entry, exit, np.nan, np.nan, np.nan, NO_TIME)
    day = trades.dates[place]
    if day not in market.dates:
        unread = NO_ROW.format(day.isoformat())
        return Hold(entry, exit, np.nan, np.nan, np.nan, unread)
    iv, unread = entry_iv(ivs, entry, day)
    if unread is not None:
        return Hold(entry, exit, iv, np.nan, np.nan, unread)
    realised, reason = realised_over(market, hours, entry, exit)
    implied = iv**2 * (exit - entry) / MS_PER_YEAR
    return Hold(entry, exit, iv, implied, realised, reason)


def holds_of(view: View) -> list[Hold]:
    market, trades, ivs = market_of(view), trades_of(view), entry_ivs(view)
    return [
        hold_of(market, view.hours, ivs, trades, place)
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
