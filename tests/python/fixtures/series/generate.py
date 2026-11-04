import json
from datetime import date, timedelta
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
SEED = 20261104
START = date(2025, 11, 3)
SESSIONS = 200
SAMPLED = 68


def sessions(count):
    days, current = [], START
    while len(days) < count:
        if current.weekday() < 5:
            days.append(current)
        current += timedelta(days=1)
    return days


def daily_pnl(rng):
    values, last = [], 0.0
    for _ in range(SAMPLED):
        if rng.random() < 0.18:
            values.append(0)
            continue
        shock = 90_000 * rng.standard_t(4) + 30_000
        if rng.random() < 0.06:
            shock -= 650_000
        last = 0.15 * last + shock
        values.append(int(round(last)))
    return values


def market(rng):
    rows, level, variance, regime = [], 24_000.0, 1.0e-4, 0
    for day in sessions(SESSIONS):
        regime = regime if rng.random() < 0.97 else 1 - regime
        drift, scale = (0.0006, 1.0) if regime == 0 else (-0.0008, 2.1)
        innovation = rng.standard_t(6) / np.sqrt(1.5)
        shock = np.sqrt(variance) * innovation * scale
        variance = 4.0e-6 + (0.09 * innovation**2 + 0.87) * variance
        open_level = level * np.exp(0.2 * shock)
        level = level * np.exp(drift + shock)
        vix = 100 * np.sqrt(252 * variance) * (1.05 + 0.1 * rng.random())
        rows.append(
            {
                "date": day.isoformat(),
                "spot_open": int(round(open_level * 100)),
                "spot_close": int(round(level * 100)),
                "vix_open": int(round(vix * 98)),
                "vix_close": int(round(vix * 100)),
                "realised_var_1s": float(variance * (0.7 + 0.6 * rng.random())),
                "atm_iv_open": float(vix / 100 * (1.02 + 0.08 * rng.random())),
                "atm_iv_close": float(vix / 100 * (1.0 + 0.08 * rng.random())),
            }
        )
    return rows


def main():
    rng = np.random.default_rng(SEED)
    document = {"daily_pnl": daily_pnl(rng), "market": market(rng)}
    text = json.dumps(document, indent=0, sort_keys=True)
    (HERE / "series.json").write_text(text + "\n")


if __name__ == "__main__":
    main()
