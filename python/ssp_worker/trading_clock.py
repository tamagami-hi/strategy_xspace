from bisect import bisect_right
from dataclasses import dataclass
from datetime import date, datetime, time

import numpy as np

from ssp_worker.market_hours import EXCHANGES, IST, Session, in_force
from ssp_worker.series import Market
from ssp_worker.sessions import sessions_between

MS_PER_SECOND = 1000
FEWEST_NIGHTS = 20
NO_HOURS = "the job lists no session hours"
HOURS_DIFFER = (
    "no one session is in force on a day the hold reads: the exchanges' sessions differ"
)
NO_CLOSED = (
    "the job lists no closed days, so the sessions to its expiry cannot be counted"
)
NO_CLOSED_NIGHTS = (
    "the job lists no closed days, so a night of the market table cannot be told "
    "from a session missing from it"
)
PER_ENTRY = (
    "trading time: the IV's variance to its expiry is split between the sessions "
    "and the nights before it, a session carrying the share of a session and its "
    "night's variance measured for each position over the market table's "
    "sessions and nights up to its entry's open, warm-up included, at least "
    "{fewest} nights, and a night, weekend or holiday as one, the rest; "
)
MEASURED = PER_ENTRY + "up to the last entry, {nights} nights gave {share:.3f}"
THIN = (
    PER_ENTRY + "up to the last entry, only {nights} nights were measured, so "
    "the share is unknown there: a position whose IV runs past its entry "
    "session is unknown, one whose IV expires that session keeps its share of "
    "the session"
)
UNMEASURED = (
    "trading time: the share of a session and its night's variance a session "
    "carries is unknown: {}"
)


@dataclass(frozen=True)
class Clock:
    share: float | None
    nights: int
    reason: str | None = None

    @property
    def text(self) -> str:
        if self.reason is not None:
            return UNMEASURED.format(self.reason)
        if self.share is None:
            return THIN.format(nights=self.nights, fewest=FEWEST_NIGHTS)
        return MEASURED.format(
            share=self.share, nights=self.nights, fewest=FEWEST_NIGHTS
        )


@dataclass(frozen=True)
class Nights:
    ends: tuple[date, ...]
    sessions: np.ndarray
    nights: np.ndarray
    reason: str | None = None

    def at(self, day: date) -> Clock:
        if self.reason is not None:
            return Clock(None, 0, self.reason)
        count = bisect_right(self.ends, day)
        if count < FEWEST_NIGHTS:
            return Clock(None, count)
        sessions, nights = self.sessions[count - 1], self.nights[count - 1]
        if sessions + nights <= 0:
            return Clock(None, count)
        return Clock(float(sessions / (sessions + nights)), count)


@dataclass(frozen=True)
class Span:
    sessions: float
    nights: int


def instant(day: date, moment: time) -> int:
    return int(datetime.combine(day, moment, IST).timestamp() * MS_PER_SECOND)


def ist_date(ts: float) -> date:
    return datetime.fromtimestamp(ts / MS_PER_SECOND, IST).date()


def bounds(hours: tuple[Session, ...] | None, day: date) -> tuple[int, int] | str:
    if hours is None:
        return NO_HOURS
    found = {
        (row.open, row.close)
        for row in (in_force(list(hours), exchange, day) for exchange in EXCHANGES)
        if row is not None
    }
    if len(found) != 1:
        return HOURS_DIFFER
    opened, closed = found.pop()
    return instant(day, opened), instant(day, closed)


def nights_of(market: Market, closed: frozenset | None) -> Nights:
    if closed is None:
        empty = np.zeros(0)
        return Nights((), empty, empty, NO_CLOSED_NIGHTS)
    with np.errstate(invalid="ignore", divide="ignore"):
        moves = np.log(market.spot_open[1:] / market.spot_close[:-1])
    variances = market.realised_var[:-1]
    known = ~(np.isnan(variances) | np.isnan(moves))
    ends = tuple(market.dates[place + 1] for place in np.flatnonzero(known))
    return Nights(ends, np.cumsum(variances[known]), np.cumsum(moves[known] ** 2))


def span(hours, closed: frozenset | None, entry: float, end: float) -> Span | str:
    first, last = ist_date(entry), ist_date(end)
    if first == last:
        days = [first]
    elif closed is None:
        return NO_CLOSED
    else:
        days = sessions_between(first, last, closed)
    sessions, nights = 0.0, 0
    for at, day in enumerate(days):
        session = bounds(hours, day)
        if isinstance(session, str):
            return session
        opened, closing = session
        overlap = min(end, closing) - max(entry, opened)
        if overlap > 0:
            sessions += overlap / (closing - opened)
        if at + 1 == len(days):
            continue
        after = bounds(hours, days[at + 1])
        if isinstance(after, str):
            return after
        if end >= after[0]:
            nights += 1
    return Span(sessions, nights)


def share_of(held: Span, whole: Span, clock: Clock) -> float | None:
    if held.nights == 0 and whole.nights == 0:
        return held.sessions / whole.sessions
    if clock.share is None:
        return None
    weight = clock.share
    held_units = weight * held.sessions + (1 - weight) * held.nights
    whole_units = weight * whole.sessions + (1 - weight) * whole.nights
    return held_units / whole_units
