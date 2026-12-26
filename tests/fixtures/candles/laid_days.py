"""E34 T61's days: a few FINNIFTY days, and NIFTY's chains beside two of them.

Run from the repository root with Python 3.14, as what_if_days.py is, whose
market and writers it takes:

    python3.14 tests/fixtures/candles/laid_days.py

It writes LAID/ beside itself and nothing else: minute files of the FINNIFTY
index and of India VIX on DAYS, FINNIFTY's chain on FIN_CHAINS, NIFTY's on
NIFTY_CHAINS, and LAID/manifest.json. FINNIFTY expires on a Tuesday, NIFTY on
the Thursday after. The day of 2024 is there to stay shut. FINNIFTY's quick
hour begins 200 minutes into the day. No price in it was ever traded.
"""

from __future__ import annotations

import sys
from datetime import date
from pathlib import Path

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import what_if_days as market  # noqa: E402

OCTOBER = (10, 11, 12, 13, 14, 17, 18, 19, 20, 21, 25, 27, 28, 31)
DAYS = (
    *(date(2022, 10, day) for day in OCTOBER),
    date(2022, 11, 1),
    date(2024, 1, 1),
    date(2024, 1, 2),
)
FIN_CHAINS = {
    date(2022, 10, 17): date(2022, 10, 18),
    date(2022, 10, 18): date(2022, 10, 18),
    date(2022, 10, 31): date(2022, 11, 1),
    date(2022, 11, 1): date(2022, 11, 1),
    date(2024, 1, 2): date(2024, 1, 2),
}
NIFTY_CHAINS = {
    date(2022, 10, 31): date(2022, 11, 3),
    date(2022, 11, 1): date(2022, 11, 3),
}
FINNIFTY = "FINNIFTY"


def write_laid(out: Path) -> None:
    market.SYMBOLS[FINNIFTY] = "NSE:FINNIFTY-INDEX"
    market.QUICK_FROM[FINNIFTY] = 200
    market.INDEX_DAYS = DAYS
    market.write_markets(out, ((FINNIFTY, DAYS, FIN_CHAINS), (market.NIFTY, (), NIFTY_CHAINS)))


if __name__ == "__main__":
    write_laid(HERE / "LAID")
    print(HERE / "LAID")
