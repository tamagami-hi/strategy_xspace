"""C1's path week: a NIFTY week of candle files for an ohlc run (plan T1).

generate.py imports this module and passes it days.py, whose writers and
helpers it uses, so every file is written by tools/fyers' own writers as
D73's fixtures are. The week is 2026-08-31 to 2026-09-04, whose dates the
archive fixtures hold in part (2026-08-31 and 2026-09-01):

- Monday to Thursday each hold a CHAIN file and the NIFTY and INDIAVIX
  INDEX files; Friday holds the INDEX files alone, so it has no chain.
- Every session minute 09:15 to 15:29 is written, but for Monday's 10:55.
- The spot's minute m is green when m % 3 is 0, red when 1, a doji when 2;
  India VIX's candle takes the other colour (a doji stays one).
- Eleven strikes, 50 points apart, centred on the day's base; each option
  is its intrinsic value at the spot's open plus a time value, and its
  close follows the spot's colour.
- Monday alone holds the missing candles: the spot at 09:21, the ATM call
  at 09:18 and the ATM put at 09:19.
"""

from __future__ import annotations

from datetime import date
from pathlib import Path

WEEK = (
    date(2026, 8, 31),
    date(2026, 9, 1),
    date(2026, 9, 2),
    date(2026, 9, 3),
    date(2026, 9, 4),
)
EXPIRIES = {
    date(2026, 8, 31): "2026-09-01",
    date(2026, 9, 1): "2026-09-01",
    date(2026, 9, 2): "2026-09-08",
    date(2026, 9, 3): "2026-09-08",
}
MINUTES = 375
STRIKES = 11
ATM = 5
STEP = 5_000
BASE = 2_500_000
DAY_STEP = 10_000
TIME_VALUE = 8_000
TIME_DECAY = 600
GAP = (WEEK[0], 100)
SPOT_MISSING = (WEEK[0], 6)
CALL_MISSING = (WEEK[0], 3, ATM)
PUT_MISSING = (WEEK[0], 4, ATM)
SPOT_SHAPES = ((800, -600, 300), (700, -500, -300), (400, -400, 0))
VIX_SHAPES = ((15, -20, 10), (20, -15, -10), (10, -10, 0))
CALL_SHAPE = (450, -350, 150)
PUT_SHAPE = (400, -300, -120)


def base_of(day: date) -> int:
    return BASE + DAY_STEP * WEEK.index(day)


def minutes_of(day: date) -> list[int]:
    return [m for m in range(MINUTES) if (day, m) != GAP]


def colour(m: int) -> int:
    return m % 3


def sign(m: int) -> int:
    return (1, -1, 0)[colour(m)]


def shaped(days, flags: int, opening: int, shape, volume=0, oi=0, greeks=()) -> list:
    high, low, close = shape
    prices = [opening, opening + high, opening + low, opening + close]
    rest = list(greeks) or [0.0] * 5
    return days.masked(flags, [*prices, volume, oi, *rest])


def spot_open(day: date, m: int) -> int:
    return base_of(day) + 500 * (m % 10)


def spot_table(days, day: date) -> dict:
    return {
        days.stamp(day, m): shaped(
            days, days.SPOT, spot_open(day, m), SPOT_SHAPES[colour(m)]
        )
        for m in minutes_of(day)
        if (day, m) != SPOT_MISSING
    }


def vix_table(days, day: date) -> dict:
    other = (1, 0, 2)
    return {
        days.stamp(day, m): shaped(
            days, days.SPOT, 1_300 + m % 5, VIX_SHAPES[other[colour(m)]]
        )
        for m in minutes_of(day)
    }


def strike(day: date, k: int) -> int:
    return base_of(day) + STEP * (k - ATM)


def option(days, day: date, m: int, k: int, put: bool) -> list:
    spot, at = spot_open(day, m), strike(day, k)
    intrinsic = max(at - spot, 0) if put else max(spot - at, 0)
    opening = intrinsic + TIME_VALUE - TIME_DECAY * abs(k - ATM)
    high, low, close = PUT_SHAPE if put else CALL_SHAPE
    delta = 0.5 - (k - ATM) * 0.08
    greeks = (12.0 + 0.25 * abs(k - ATM) + m / 1000, delta - 1 if put else delta)
    return shaped(
        days,
        days.EVERY,
        opening,
        (high, low, close * sign(m)),
        75 * (1 + (m + k) % 4),
        100_000 + 1_000 * k + 10 * m,
        (*greeks, 1 / 1024, -5.0, 7.0),
    )


def call(days, day: date):
    def at(m: int, k: int) -> list:
        if (day, m, k) == CALL_MISSING:
            return list(days.EMPTY)
        return option(days, day, m, k, put=False)

    return at


def put(days, day: date):
    def at(m: int, k: int) -> list:
        if (day, m, k) == PUT_MISSING:
            return list(days.EMPTY)
        return option(days, day, m, k, put=True)

    return at


def write_chain(out: Path, codec, days, day: date) -> Path:
    strikes = tuple(strike(day, k) for k in range(STRIKES))
    header = days.ChainHeader(
        days.MINUTE.name,
        day.isoformat(),
        "NSE",
        "NIFTY",
        EXPIRIES[day],
        days.SOURCE,
        days.NIFTY,
        days.VIX,
        base_of(day),
    )
    frames = days.chain_frames(
        day,
        minutes_of(day),
        strikes,
        spot_table(days, day),
        vix_table(days, day),
        call(days, day),
        put(days, day),
    )
    chain = days.chain_group("NSE", "NIFTY", days.NIFTY)
    path = chain.path(out, days.MINUTE, day, codec.suffix)
    days.write_bytes(path, days.encode_chain(header, frames, codec))
    return path


def write_spot(out: Path, codec, days, day: date) -> list[Path]:
    nifty = days.index_group("NSE", "NIFTY", days.NIFTY)
    vix = days.index_group("NSE", "INDIAVIX", days.VIX)
    return [
        days.write_index(out, codec, nifty, days.NIFTY, day, spot_table(days, day)),
        days.write_index(out, codec, vix, days.VIX, day, vix_table(days, day)),
    ]


def write_all(out: Path, codec, days) -> list[Path]:
    written = []
    for day in WEEK:
        if day in EXPIRIES:
            written.append(write_chain(out, codec, days, day))
        written.extend(write_spot(out, codec, days, day))
    return written
