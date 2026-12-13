"""Q204's seam: a NIFTY candle day just before the archive's first example day.

generate.py imports this module and passes it days.py and run_days.py, whose
writers and price model it uses, so every file is written by tools/fyers'
own writers. HYBRID/ holds one quiet NIFTY day, Friday 2026-10-16, the
trading day before 2026-10-19, the first day of tests/fixtures/examples'
archive. Its chain names that day's expiry, 2026-10-20, and its eleven
strikes, 24,750 to 25,250 fifty points apart around 25,000, so a position
opened on the candle day holds the same instrument the archive quotes on
Monday. A seconds-first hybrid run over 2026-10-16 to 2026-10-20 walks the
Friday on candles and the Monday and Tuesday per second, as a run moves from
minutes to seconds at beonedge's real seam (2026-07-22 to 2026-07-23).

The day is run_days' quiet day: 375 minutes from 09:15, each closing at
B = 2,500,000 paise, plus 100 on odd minutes, and the ATM put worth its
8,000 paise of time value.
"""

from __future__ import annotations

from datetime import date
from pathlib import Path

DAY = date(2026, 10, 16)
EXPIRY = "2026-10-20"


def write_all(out: Path, codec, days, runs) -> list[Path]:
    return runs.write_on(out, codec, days, runs.quiet, (DAY, EXPIRY))
