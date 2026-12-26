"""E34 T9's days: a few NIFTY days the what-if measuring can read end to end.

Run from the repository root with Python 3.14, whose compression.zstd the
writers need:

    python3.14 tests/fixtures/candles/what_if_days.py

It writes WHATIF/ beside itself through tools/fyers' own writers and nothing
else: minute files of the NIFTY index and of India VIX on INDEX_DAYS, NIFTY's
chain on CHAINS, and WHATIF/manifest.json, which lists every file with its
size and checksum. The days of October and November 2026 are there for their
dates and India VIX, beside the per-second days of tests/fixtures/examples,
and the three of August 2026, listed last, for their closing auctions.
BANKNIFTY stands beside NIFTY on BANK_DAYS, with a chain on BANK_CHAINS: the
same market, but for the hour that moves most. No price in it was ever traded.

- The index opens each day at BASE. Its close after minute m is BASE times
  exp(way * (SLOW * m + QUICK * (minutes past QUICK_FROM, at most 60)) + a
  wiggle of WIGGLE on odd minutes), way -1 on the falling days and 1 on the
  others. The quick hour begins 100 minutes into NIFTY's day and 200 into
  BANKNIFTY's.
- India VIX stands still at 13 plus the day's place in INDEX_DAYS modulo 3.
- Thirteen strikes 50 points apart centre on BASE. An option is worth
  Black's formula on the index as its own forward, at 6% to 15:30 of its
  expiry, in ticks of 5 paise, at the volatility
  HEIGHT - TILT * ln(K / S) - DIAL * TILT * ln(S / BASE): the smile moves with
  the index and its height rises by DIAL times the tilt when the index falls.
- Every ninth option minute, counted over strikes and minutes, trades
  nothing: its volume is 0 and it repeats the price of the minute before.
"""

from __future__ import annotations

import hashlib
import json
import math
import sys
from datetime import date
from pathlib import Path

HERE = Path(__file__).resolve().parent
CHECKOUT = HERE.parents[2]
for place in (str(CHECKOUT), str(HERE)):
    if place not in sys.path:
        sys.path.insert(0, place)

import days as made  # noqa: E402
from tools.fyers.candles import ZstdChecked  # noqa: E402

INDEX_DAYS = (
    date(2020, 12, 21),
    date(2020, 12, 22),
    date(2020, 12, 23),
    date(2020, 12, 24),
    date(2020, 12, 28),
    date(2020, 12, 29),
    date(2020, 12, 30),
    date(2020, 12, 31),
    date(2021, 1, 1),
    date(2021, 1, 4),
    date(2021, 1, 5),
    date(2021, 1, 6),
    date(2021, 1, 7),
    date(2024, 1, 2),
    date(2024, 1, 3),
    date(2024, 1, 4),
    date(2025, 1, 1),
    date(2025, 1, 2),
    date(2026, 10, 16),
    date(2026, 10, 19),
    date(2026, 10, 20),
    date(2026, 10, 21),
    date(2026, 10, 22),
    date(2026, 10, 23),
    date(2026, 10, 26),
    date(2026, 10, 27),
    date(2026, 10, 28),
    date(2026, 10, 29),
    date(2026, 10, 30),
    date(2026, 11, 2),
    date(2026, 11, 3),
    date(2026, 8, 5),
    date(2026, 8, 6),
    date(2026, 8, 7),
)
CHAINS = {
    date(2020, 12, 29): date(2020, 12, 31),
    date(2020, 12, 30): date(2020, 12, 31),
    date(2020, 12, 31): date(2020, 12, 31),
    date(2021, 1, 5): date(2021, 1, 7),
    date(2021, 1, 6): date(2021, 1, 7),
    date(2021, 1, 7): date(2021, 1, 7),
    date(2024, 1, 3): date(2024, 1, 4),
    date(2024, 1, 4): date(2024, 1, 4),
    date(2025, 1, 2): date(2025, 1, 2),
}
BANK_DAYS = (*INDEX_DAYS[:13], date(2024, 1, 3), date(2024, 1, 4))
BANK_CHAINS = {
    day: CHAINS[day]
    for day in (
        date(2020, 12, 30),
        date(2020, 12, 31),
        date(2021, 1, 6),
        date(2021, 1, 7),
        date(2024, 1, 4),
    )
}
NIFTY, BANKNIFTY = "NIFTY", "BANKNIFTY"
SYMBOLS = {NIFTY: made.NIFTY, BANKNIFTY: "NSE:NIFTYBANK-INDEX"}
QUICK_FROM = {NIFTY: 100, BANKNIFTY: 200}
FALLING = (date(2020, 12, 29), date(2020, 12, 31), date(2021, 1, 6), date(2024, 1, 4))
MINUTES = range(375)
BASE = 1_400_000
STRIKES = tuple(BASE + 5_000 * k for k in range(-6, 7))
SLOW, QUICK, WIGGLE = 0.000_01, 0.000_17, 0.000_1
RATE, HEIGHT, TILT, DIAL = 0.06, 0.13, 0.4, 1.4
TICK = 5
LOT = 75
MINUTES_A_YEAR = 365 * 24 * 60
MINUTES_A_DAY = 24 * 60
UNTRADED_IN = 9
SPOT_FLAGS, OPTION_FLAGS = made.SPOT, made.TRADED


def level(name: str, day: date, minute: int) -> int:
    """The index in paise at the end of a minute; minute 0 ends the open."""
    way = -1 if day in FALLING else 1
    quick = QUICK * min(max(minute - QUICK_FROM[name], 0), 60)
    return round(BASE * math.exp(way * (SLOW * minute + quick) + WIGGLE * (minute % 2)))


def flat_candle(price: int, before: int) -> list:
    high, low = max(price, before), min(price, before)
    return [before, high, low, price, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0]


def index_cells(name: str, day: date) -> dict:
    def candle(m: int) -> list:
        return flat_candle(level(name, day, m + 1), level(name, day, m))

    return {made.stamp(day, m): made.masked(SPOT_FLAGS, candle(m)) for m in MINUTES}


def vix_cells(day: date) -> dict:
    paise = 1_300 + 100 * (INDEX_DAYS.index(day) % 3)
    return {
        made.stamp(day, m): made.masked(SPOT_FLAGS, flat_candle(paise, paise)) for m in MINUTES
    }


def normal(value: float) -> float:
    return 0.5 * math.erfc(-value / math.sqrt(2.0))


def worth(name: str, day: date, expiry: date, strike: int, minute: int, put: bool) -> int:
    spot = level(name, day, minute)
    left = (expiry - day).days * MINUTES_A_DAY + len(MINUTES) - minute
    sign = -1 if put else 1
    if left == 0:
        return max(sign * (spot - strike), 0)
    years = left / MINUTES_A_YEAR
    away, gone = math.log(strike / spot), math.log(spot / BASE)
    root = (HEIGHT - TILT * away - DIAL * TILT * gone) * math.sqrt(years)
    near = (root * root / 2 - away) / root
    price = spot * normal(sign * near) - strike * normal(sign * (near - root))
    return TICK * round(sign * price * math.exp(-RATE * years) / TICK)


def option(name: str, day: date, expiry: date, k: int, m: int, put: bool) -> list:
    number = m * len(STRIKES) * 2 + k * 2 + put

    def trades(minute: int) -> bool:
        return minute <= 1 or (number - (m + 1 - minute) * len(STRIKES) * 2) % UNTRADED_IN > 0

    last = next(minute for minute in range(m + 1, 0, -1) if trades(minute))
    price = worth(name, day, expiry, STRIKES[k], last, put)
    volume = LOT * 10 if last == m + 1 else 0
    return made.masked(
        OPTION_FLAGS, [price, price, price, price, volume, 100_000, 0.0, 0.0, 0.0, 0.0, 0.0]
    )


def write_chain(out: Path, codec, name: str, day: date, expiry: date) -> None:
    header = made.ChainHeader(
        made.MINUTE.name,
        day.isoformat(),
        "NSE",
        name,
        expiry.isoformat(),
        made.SOURCE,
        SYMBOLS[name],
        made.VIX,
        BASE,
    )
    frames = made.chain_frames(
        day,
        MINUTES,
        STRIKES,
        index_cells(name, day),
        vix_cells(day),
        lambda m, k: option(name, day, expiry, k, m, put=False),
        lambda m, k: option(name, day, expiry, k, m, put=True),
    )
    group = made.chain_group("NSE", name, SYMBOLS[name])
    path = group.path(out, made.MINUTE, day, codec.suffix)
    made.write_bytes(path, made.encode_chain(header, frames, codec))


def write_what_if(out: Path) -> None:
    write_markets(out, ((NIFTY, INDEX_DAYS, CHAINS), (BANKNIFTY, BANK_DAYS, BANK_CHAINS)))


def write_markets(out: Path, markets: tuple) -> None:
    codec = ZstdChecked()
    vix = made.index_group("NSE", "INDIAVIX", made.VIX)
    for day in INDEX_DAYS:
        made.write_index(out, codec, vix, made.VIX, day, vix_cells(day))
    for name, days, chains in markets:
        index = made.index_group("NSE", name, SYMBOLS[name])
        for day in days:
            made.write_index(out, codec, index, SYMBOLS[name], day, index_cells(name, day))
        for day, expiry in chains.items():
            write_chain(out, codec, name, day, expiry)
    files = [
        {
            "path": str(path.relative_to(out)),
            "bytes": path.stat().st_size,
            "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
        }
        for path in sorted(out.rglob("*.bin.zst"))
    ]
    (out / "manifest.json").write_text(json.dumps({"files": files}, indent=1) + "\n")


if __name__ == "__main__":
    write_what_if(HERE / "WHATIF")
    print(HERE / "WHATIF")
