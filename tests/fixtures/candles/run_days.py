"""C1's run week: NIFTY candle days for an ohlc run's fills (plan T5).

generate.py imports this module and passes it days.py, whose writers and
helpers it uses, so every file is written by tools/fyers' own writers. The
week is 2026-07-27 to 2026-07-31, before the close moved to 15:40, so a
session is the 375 minutes 09:15 to 15:29, every one of them written.

Each minute's close is the base B = 2,500,000 paise plus a level, plus 100
on odd minutes; a candle opens at the previous close, and its high and low
are 50 beyond its open and close, but where a day says otherwise:

- Monday and Tuesday are quiet: the level is 0 all day.
- Wednesday: the level is 5,000 from 09:45 (a jump in one minute) and
  -25,000 from 10:00, a red minute whose low is 50 under its close.
- Thursday is quiet.
- Friday: the level rises 200 a minute from 09:35 to 10:29, then 10:30 is
  red: open at the last close, high 4,000 above it, low 10,000 under the
  high, close 8,000 under the high; the level stays at that close after.
- RUN_B/ is the same week but Friday, quiet to 09:40 and from 09:41 on
  alternating 6,000 apart, so a profile learned from it is busier late.

Eleven strikes 50 points apart centre on B. An option at strike K is worth
its intrinsic value at the spot plus max(T - (out of the money) / 5, 1,000),
T = 8,000 - 600 per strike from the centre, taken at the spot's open, high,
low and close: a call's high at the spot's high, a put's high at its low.
"""

from __future__ import annotations

from datetime import date
from pathlib import Path

WEEK = (
    date(2026, 7, 27),
    date(2026, 7, 28),
    date(2026, 7, 29),
    date(2026, 7, 30),
    date(2026, 7, 31),
)
EXPIRIES = ("2026-07-28", "2026-07-28", "2026-08-04", "2026-08-04", "2026-08-04")
MINUTES = 375
STRIKES = 11
ATM = 5
STEP = 5_000
BASE = 2_500_000
WICK = 50
TIME_VALUE = 8_000
TIME_DECAY = 600
FLOOR = 1_000
OUT_OF_MONEY_SHARE = 5
JUMP, CRASH = 30, 45
RISE_FROM, TRAIL = 20, 75
RISE = 200
WILD_FROM = 26


def quiet(m: int) -> int:
    return BASE + 100 * (m % 2)


def wednesday(m: int) -> int:
    if m >= CRASH:
        return quiet(m) - 25_000
    return quiet(m) + (5_000 if m >= JUMP else 0)


def friday(m: int) -> int:
    if m < RISE_FROM:
        return quiet(m)
    if m < TRAIL:
        return BASE + RISE * (m - RISE_FROM + 1)
    return BASE + 7_000 + 100 * ((m - TRAIL) % 2)


def wild(m: int) -> int:
    return quiet(m) if m < WILD_FROM else BASE + 6_000 * (m % 2)


CLOSES = {"RUN": (quiet, quiet, wednesday, quiet, friday)}
CLOSES["RUN_B"] = (*CLOSES["RUN"][:4], wild)


def spot_candle(close_of, m: int) -> tuple[int, int, int, int]:
    opening = close_of(m - 1) if m else BASE
    close = close_of(m)
    if close_of is friday and m == TRAIL:
        high = opening + 4_000
        return opening, high, high - 10_000, close
    return opening, max(opening, close) + WICK, min(opening, close) - WICK, close


def worth(strike: int, spot: int, k: int, put: bool) -> int:
    inside = strike - spot if put else spot - strike
    time_value = TIME_VALUE - TIME_DECAY * abs(k - ATM)
    return max(inside, 0) + max(
        time_value - max(-inside, 0) // OUT_OF_MONEY_SHARE, FLOOR
    )


def option(days, candle, strike: int, k: int, m: int, put: bool) -> list:
    opening, high, low, close = candle
    at = [opening, low if put else high, high if put else low, close]
    prices = [worth(strike, spot, k, put) for spot in at]
    iv = 12.0 + 0.25 * abs(k - ATM) + m / 1000
    greeks = [iv, 0.5 - (k - ATM) * 0.08 - (1 if put else 0), 1 / 1024, -5.0, 7.0]
    return days.masked(days.EVERY, [*prices, 75, 100_000 + 1_000 * k, *greeks])


def write_day(out: Path, codec, days, closes, index: int) -> list[Path]:
    return write_on(out, codec, days, closes[index], (WEEK[index], EXPIRIES[index]))


def write_on(out: Path, codec, days, close_of, on: tuple[date, str]) -> list[Path]:
    day, expiry = on
    candles = {m: spot_candle(close_of, m) for m in range(MINUTES)}
    spot = {
        days.stamp(day, m): days.masked(days.SPOT, [*c, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0])
        for m, c in candles.items()
    }
    vix = {
        days.stamp(day, m): days.masked(
            days.SPOT, [1_300, 1_310, 1_290, 1_300, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0]
        )
        for m in range(MINUTES)
    }
    strikes = tuple(BASE + STEP * (k - ATM) for k in range(STRIKES))
    header = days.ChainHeader(
        days.MINUTE.name,
        day.isoformat(),
        "NSE",
        "NIFTY",
        expiry,
        days.SOURCE,
        days.NIFTY,
        days.VIX,
        BASE,
    )
    frames = days.chain_frames(
        day,
        range(MINUTES),
        strikes,
        spot,
        vix,
        lambda m, k: option(days, candles[m], strikes[k], k, m, put=False),
        lambda m, k: option(days, candles[m], strikes[k], k, m, put=True),
    )
    chain = days.chain_group("NSE", "NIFTY", days.NIFTY)
    path = chain.path(out, days.MINUTE, day, codec.suffix)
    days.write_bytes(path, days.encode_chain(header, frames, codec))
    nifty = days.index_group("NSE", "NIFTY", days.NIFTY)
    return [path, days.write_index(out, codec, nifty, days.NIFTY, day, spot)]


def write_all(out: Path, codec, days, root: str) -> list[Path]:
    written = []
    for index in range(len(WEEK)):
        written.extend(write_day(out, codec, days, CLOSES[root], index))
    return written
