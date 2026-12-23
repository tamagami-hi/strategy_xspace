"""E29 T3's memory day: a made-up EQUITY day of 3,000 stocks, every minute.

Run from the repository root with Python 3.14, whose compression.zstd the
writers need:

    python3.14 tests/fixtures/candles/memory_days.py

It writes MEMORY/1MIN/EQUITY/NSE/2024/2024-03-28.bin.zst beside itself through
tools/fyers' own writer, as days.py writes the OHLC/ equity days, and nothing
else. tests/integration/feed_memory reads it with OHLC/'s NIFTY chain day.
"""

from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CHECKOUT = HERE.parents[2]
for place in (str(CHECKOUT), str(HERE)):
    if place not in sys.path:
        sys.path.insert(0, place)

from days import SESSION, SPOT, WIDE, priced, stamp, write_candles  # noqa: E402
from tools.fyers.candles import Instrument, ZstdChecked  # noqa: E402
from tools.fyers.groups import Group  # noqa: E402

STOCKS = 3_000


def symbols() -> tuple[str, ...]:
    return tuple(f"NSE:M{row:04d}-EQ" for row in range(STOCKS))


def write_memory(out: Path) -> Path:
    listed = symbols()
    group = Group("EQUITY", "NSE", "", frozenset(listed), "", "equity", "")
    items = tuple(Instrument(s, "equity", "", 0, "") for s in listed)
    table = {
        symbol: {
            stamp(WIDE, m): priced(SPOT, 100_000 + 10 * row + m, 1_000 + m)
            for m in SESSION
        }
        for row, symbol in enumerate(listed)
    }
    return write_candles(out, ZstdChecked(), group, "EQUITY", WIDE, table, items)


if __name__ == "__main__":
    print(write_memory(HERE / "MEMORY"))
