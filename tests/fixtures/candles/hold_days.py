"""E1 T4's days: a NIFTY Monday and its Tuesday expiry for a held position.

generate.py imports this module and passes it days.py and run_days.py, whose
writers and price model it uses, so every file is written by tools/fyers'
own writers. RUN_HOLD/ holds run_days' quiet Monday 2026-07-27 and its
Tuesday 2026-07-28, the weekly expiry, quiet but for the 15:15 minute, which
closes NUDGE paise above the base. Over the frames from 15:00 to 15:30 that
nudge adds 4 x NUDGE to the spot's sum, so with NUDGE = 15 the mean is half
a paisa past a whole paisa and the settlement proxy rounds away from zero.
"""

from __future__ import annotations

from pathlib import Path

NUDGED = 360
NUDGE = 15


def write_all(out: Path, codec, days, runs) -> list[Path]:
    def tuesday(m: int) -> int:
        return runs.quiet(m) + (NUDGE if m == NUDGED else 0)

    closes = (runs.quiet, tuesday)
    written = []
    for index in range(len(closes)):
        written.extend(runs.write_day(out, codec, days, closes, index))
    return written
