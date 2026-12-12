"""E1 T2's days: a 5-minute NIFTY candle day beside a 1-minute one.

generate.py imports this module and passes it days.py and run_days.py, whose
writers and price model it uses, so every file is written by tools/fyers'
own writers. RUN_5M/ holds:

- 2026-07-24 under 5MIN/ only: 75 bars from 09:15 to 15:25, each a quiet
  run_days minute stretched over five minutes (bar b closes at B + 100 on odd
  b and opens at the bar before's close), with run_days' eleven strikes and
  option prices. The FYERS ladder keeps a coarser timeframe only where the
  finer one is missing, as here.
- 2026-07-27 under 1MIN/ only: run_days' quiet Monday, written again.
"""

from __future__ import annotations

from datetime import date
from pathlib import Path

from tools.fyers.ladder import STEPS

FIVE = STEPS[2]
FIVE_DAY = date(2026, 7, 24)
BARS = 75
BAR_MINUTES = 5
EXPIRY = "2026-07-28"


def write_five(out: Path, codec, days, runs) -> list[Path]:
    starts = range(0, BARS * BAR_MINUTES, BAR_MINUTES)
    candles = {m: runs.spot_candle(runs.quiet, m // BAR_MINUTES) for m in starts}
    spot = {
        days.stamp(FIVE_DAY, m): days.masked(
            days.SPOT, [*c, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0]
        )
        for m, c in candles.items()
    }
    vix = {
        days.stamp(FIVE_DAY, m): days.masked(
            days.SPOT, [1_300, 1_310, 1_290, 1_300, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0]
        )
        for m in starts
    }
    strikes = tuple(runs.BASE + runs.STEP * (k - runs.ATM) for k in range(runs.STRIKES))
    header = days.ChainHeader(
        FIVE.name,
        FIVE_DAY.isoformat(),
        "NSE",
        "NIFTY",
        EXPIRY,
        days.SOURCE,
        days.NIFTY,
        days.VIX,
        runs.BASE,
    )

    def leg(put: bool):
        return lambda m, k: runs.option(
            days, candles[m], strikes[k], k, m // BAR_MINUTES, put=put
        )

    frames = days.chain_frames(
        FIVE_DAY, starts, strikes, spot, vix, leg(False), leg(True)
    )
    chain = days.chain_group("NSE", "NIFTY", days.NIFTY)
    path = chain.path(out, FIVE, FIVE_DAY, codec.suffix)
    days.write_bytes(path, days.encode_chain(header, frames, codec))
    nifty = days.index_group("NSE", "NIFTY", days.NIFTY)
    items = (days.Instrument(days.NIFTY, "index", "", 0, ""),)
    index_header = days.CandleHeader(
        FIVE.name,
        FIVE_DAY.isoformat(),
        "INDEX",
        nifty.exchange,
        nifty.name,
        days.SOURCE,
        items,
        2,
    )
    index = days.replace(nifty, segment="INDEX").path(out, FIVE, FIVE_DAY, codec.suffix)
    days.write_day(index, index_header, {days.NIFTY: spot}, codec)
    return [path, index]


def write_all(out: Path, codec, days, runs) -> list[Path]:
    five = write_five(out, codec, days, runs)
    return [*five, *runs.write_day(out, codec, days, runs.CLOSES["RUN"], 0)]
