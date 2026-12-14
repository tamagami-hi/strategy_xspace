from dataclasses import dataclass
from datetime import date, datetime, time

import numpy as np

from ssp_worker.market_hours import EXCHANGES, IST, Session, in_force
from ssp_worker.series import Market
from ssp_worker.sessions import sessions_between

MS_PER_SECOND = 1000
FEWEST_NIGHTS = 20
NO_HOURS = "the job lists no session hours"
HOURS_DIFFER = "no one session is in force on {}: the exchanges' sessions differ"
NO_CLOSED = (
    "the job lists no closed days, so the sessions to its expiry cannot be counted"
)
MEASURED = (
    "trading time: the IV's variance to its expiry is split between the sessions "
    "and the nights before it, a session carrying {share:.3f} of a session and "
    "its night's variance and a night, weekend or holiday as one, the rest, "
    "measured over {nights} nights of the market table, warm-up included (ex post)"
)
THIN = (
    "trading time: the share of a session and its night's variance a session "
    "carries is unknown, measured over only {nights} nights of the market table "
    "where {fewest} are needed, so a position whose IV runs past its entry "
    "session is unknown; one whose IV expires that session keeps its share of "
    "the session"
)


@dataclass(frozen=True)
class Clock:
    share: float | None
    nights: int

    @property
    def text(self) -> str:
        if self.share is None:
            return THIN.format(nights=self.nights, fewest=FEWEST_NIGHTS)
        return MEASURED.format(share=self.share, nights=self.nights)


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
        return HOURS_DIFFER.format(day.isoformat())
    opened, closed = found.pop()
    return instant(day, opened), instant(day, closed)


def measured(market: Market, closed: frozenset | None) -> Clock:
    if closed is None:
        return Clock(None, 0)
    sessions = nights = 0.0
    count = 0
    for place in range(len(market.dates) - 1):
        variance = market.realised_var[place]
        with np.errstate(invalid="ignore", divide="ignore"):
            move = np.log(market.spot_open[place + 1] / market.spot_close[place])
        if np.isnan(variance) or np.isnan(move):
            continue
        sessions += variance
        nights += move**2
        count += 1
    if count < FEWEST_NIGHTS or sessions + nights <= 0:
        return Clock(None, count)
    return Clock(float(sessions / (sessions + nights)), count)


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
        if at + 1 == len(days) or entry > closing:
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
