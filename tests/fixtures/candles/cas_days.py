"""C1's closing-auction week: NIFTY candle days whose spot ends first (T8).

generate.py imports this module and passes it days.py and run_days.py, whose
writers and helpers it uses, so every file is written by tools/fyers' own
writers. The week is 2026-08-10 to 2026-08-14, after the F&O close moved to
15:40 on 2026-08-03, laid out as FYERS wrote such days (2026-08-04 and
2026-11-20 on beonedge, read on 2026-12-08): each CHAIN file holds the 385
minutes 09:15 to 15:39, but the spot, in the chain frames and in the INDEX
file, ends at 15:29, 375 minutes. India VIX is written as the spot is. From
15:30 a frame holds the options alone, its spot and VIX candles flagged off.

Every day is run_days.py's quiet day: each minute's close is B = 2,500,000
paise plus 100 on odd minutes, and the eleven strikes are worth as there,
FYERS' IV at strike k and minute m being 12 + 0.25 |k - 5| + m / 1000. From
15:30 the options are priced at that quiet spot, which no file holds.
Wednesday's spot candle at 12:35 (minute 200) is missing, in its chain frame
and in the INDEX file; its options are kept.
"""

from __future__ import annotations

from datetime import date
from pathlib import Path

WEEK = (
    date(2026, 8, 10),
    date(2026, 8, 11),
    date(2026, 8, 12),
    date(2026, 8, 13),
    date(2026, 8, 14),
)
EXPIRIES = ("2026-08-11", "2026-08-11", "2026-08-18", "2026-08-18", "2026-08-18")
CHAIN_MINUTES = 385
SPOT_MINUTES = 375
GAP = {date(2026, 8, 12): 200}


def spot_minutes(day: date) -> list[int]:
    return [m for m in range(SPOT_MINUTES) if GAP.get(day) != m]


def write_day(out: Path, codec, days, runs, index: int) -> list[Path]:
    day = WEEK[index]
    candles = {m: runs.spot_candle(runs.quiet, m) for m in range(CHAIN_MINUTES)}
    spot = {
        days.stamp(day, m): days.masked(
            days.SPOT, [*candles[m], 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0]
        )
        for m in spot_minutes(day)
    }
    vix = {
        days.stamp(day, m): days.masked(
            days.SPOT, [1_300, 1_310, 1_290, 1_300, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0]
        )
        for m in spot_minutes(day)
    }
    strikes = tuple(runs.BASE + runs.STEP * (k - runs.ATM) for k in range(runs.STRIKES))
    header = days.ChainHeader(
        days.MINUTE.name,
        day.isoformat(),
        "NSE",
        "NIFTY",
        EXPIRIES[index],
        days.SOURCE,
        days.NIFTY,
        days.VIX,
        runs.BASE,
    )
    frames = days.chain_frames(
        day,
        range(CHAIN_MINUTES),
        strikes,
        spot,
        vix,
        lambda m, k: runs.option(days, candles[m], strikes[k], k, m, put=False),
        lambda m, k: runs.option(days, candles[m], strikes[k], k, m, put=True),
    )
    chain = days.chain_group("NSE", "NIFTY", days.NIFTY)
    path = chain.path(out, days.MINUTE, day, codec.suffix)
    days.write_bytes(path, days.encode_chain(header, frames, codec))
    nifty = days.index_group("NSE", "NIFTY", days.NIFTY)
    return [path, days.write_index(out, codec, nifty, days.NIFTY, day, spot)]


def write_all(out: Path, codec, days, runs) -> list[Path]:
    written = []
    for index in range(len(WEEK)):
        written.extend(write_day(out, codec, days, runs, index))
    return written
