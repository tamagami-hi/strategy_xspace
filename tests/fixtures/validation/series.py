"""Write series.json: a fixed trials x sessions matrix of daily net P&L.

Run from the repository root, with the worker's environment:

    python/.venv/bin/python tests/fixtures/validation/series.py

Twelve trials of one search over 68 sessions, in paise: a shared market factor
with fat tails, each trial's own noise, a rare large loss as a short-premium
strategy has, and an edge that differs by trial. The other generators here read
this file, so one series backs every statistic.
"""

from __future__ import annotations

import json
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
SEED = 20261104
SESSIONS = 68
TRIALS = 12
FIRST_DAY = "2026-07-23"
RUPEE = 100.0


def sessions() -> list[str]:
    days = np.busday_offset(FIRST_DAY, np.arange(SESSIONS), roll="forward")
    return [str(day) for day in days]


def matrix() -> np.ndarray:
    rng = np.random.default_rng(SEED)
    shared = rng.standard_t(4, SESSIONS) * 2400.0
    shocks = (rng.uniform(size=SESSIONS) < 0.06) * rng.uniform(4000, 9000, SESSIONS)
    loads = rng.uniform(0.5, 1.2, TRIALS)
    drifts = rng.normal(250.0, 260.0, TRIALS)
    noise = rng.normal(0.0, 1500.0, (TRIALS, SESSIONS))
    rupees = drifts[:, None] + loads[:, None] * (shared - shocks)[None, :] + noise
    return np.rint(rupees * RUPEE)


def main() -> None:
    fixture = {
        "dates": sessions(),
        "trials": [[int(day) for day in trial] for trial in matrix()],
    }
    path = HERE / "series.json"
    path.write_text(json.dumps(fixture) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
