from bisect import bisect_left
from dataclasses import dataclass
from datetime import date
from decimal import Decimal

from tools.fyers.answers import candle_closes, candle_times
from tools.fyers.ist import day_start, ist_day, session_minutes


@dataclass(frozen=True)
class Spot:
    times: tuple[int, ...]
    closes: tuple[float, ...]
    days: frozenset[date]

    def close_before(self, day: date) -> Decimal | None:
        at = bisect_left(self.times, day_start(day))
        return Decimal(str(self.closes[at - 1])) if at else None

    def days_within(self, first: date, last: date) -> frozenset[date]:
        return frozenset(d for d in self.days if first <= d <= last)


def in_session(epoch: int) -> bool:
    minutes = session_minutes(ist_day(epoch))
    return minutes[0] <= epoch <= minutes[-1]


def spot_from(bodies: list[dict]) -> Spot:
    pairs = sorted({t: c for body in bodies for t, c in candle_closes(body)}.items())
    traded = {
        ist_day(t) for body in bodies for t in candle_times(body) if in_session(t)
    }
    return Spot(
        tuple(t for t, _ in pairs),
        tuple(c for _, c in pairs),
        frozenset(traded),
    )
