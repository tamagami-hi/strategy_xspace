"""E29 T9's index days: indices the classifier does not know, by their headers.

Run from the repository root with Python 3.14, whose compression.zstd the
writers need:

    python3.14 tests/fixtures/candles/index_list_days.py

It writes INDICES/ beside itself through tools/fyers' own writer and nothing
else: NIFTY 200's minutes on two days, the older day's header naming it
NIFTY_200 and the newer NIFTY 200, so a listing must take the newest
header's name; and NIFTY MIDSMALLCAP 400's on one day, a name of 21
characters that no key can hold.
"""

from __future__ import annotations

import sys
from datetime import date
from pathlib import Path

HERE = Path(__file__).resolve().parent
CHECKOUT = HERE.parents[2]
for place in (str(CHECKOUT), str(HERE)):
    if place not in sys.path:
        sys.path.insert(0, place)

from days import index_group, spot_cells, write_index  # noqa: E402
from tools.fyers.candles import ZstdChecked  # noqa: E402

DAYS = (
    ("NIFTY_200", "NSE:NIFTY200-INDEX", date(2024, 3, 27), 2_100_000),
    ("NIFTY 200", "NSE:NIFTY200-INDEX", date(2024, 3, 28), 2_110_000),
    ("NIFTY MIDSMALLCAP 400", "NSE:NIFTYMIDSML400-INDEX", date(2024, 3, 28), 1_800_000),
)


def write_indices(out: Path) -> list[Path]:
    codec = ZstdChecked()
    written = []
    for name, symbol, day, base in DAYS:
        group = index_group("NSE", name, symbol)
        cells = spot_cells(day, range(5), base, 100)
        written.append(write_index(out, codec, group, symbol, day, cells))
    return written


if __name__ == "__main__":
    for path in write_indices(HERE / "INDICES"):
        print(path)
