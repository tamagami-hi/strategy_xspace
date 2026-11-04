"""The metric statistics' fixed series, and what their reference implementations say of it.

Run from this folder, every version pinned:

    uv run --no-project --python 3.13 --with numpy==2.5.4 --with scipy==1.18.1 \
        --with statsmodels==0.15.0 --with pandas==3.1.0 --with skfolio==1.12.5 \
        --with empyrical-reloaded==0.7.2 --with quantstats==0.0.86 --with mpmath==1.4.1 \
        python generate.py

series.json holds the inputs, expected.json and sweep.json the reference values, each
statistic with its reference and its relative tolerance. reference_stats.py and
sweep_cases.py compute them; nothing here reads the Rust code.
"""

import importlib.metadata
import json
from datetime import date, timedelta
from pathlib import Path

import numpy as np

from reference_stats import (
    distribution_values,
    inference_values,
    monte_carlo_values,
    ratio_values,
    series_of_days,
    tail_values,
    trade_values,
)
from sweep_cases import (
    cpcv_values,
    expansions,
    grid_values,
    stream_values,
    walk_forward_values,
)

PINNED = {
    "numpy": "2.5.4",
    "scipy": "1.18.1",
    "statsmodels": "0.15.0",
    "pandas": "3.1.0",
    "skfolio": "1.12.5",
    "empyrical-reloaded": "0.7.2",
    "quantstats": "0.0.86",
    "mpmath": "1.4.1",
}
HERE = Path(__file__).parent
SERIES_SEED = 20261176
FIRST_SESSION = date(2026, 7, 23)
SESSIONS = 68
HOLIDAYS = {date(2026, 9, 14), date(2026, 10, 2), date(2026, 10, 20)}
RATE_CHANGE = date(2026, 8, 7)
RATES = (0.0525, 0.05)
CAPITAL_PAISE = 100_000_000
TRADES = 97


def sessions():
    days, day = [], FIRST_SESSION
    while len(days) < SESSIONS:
        if day.weekday() < 5 and day not in HOLIDAYS:
            days.append(day)
        day += timedelta(days=1)
    return days


def make_series():
    rng = np.random.Generator(np.random.PCG64(SERIES_SEED))
    days = sessions()
    net = []
    for _ in days:
        roll = rng.random()
        if roll < 0.3:
            net.append(0)
        elif roll < 0.48:
            net.append(-int(rng.exponential(240_000)) - 20_000)
        else:
            net.append(int(rng.normal(190_000, 110_000)))
    benchmark = [round(float(x), 6) for x in rng.normal(0.0004, 0.008, len(days))]
    vix_change = [round(float(x), 4) for x in rng.normal(0.0, 0.6, len(days))]
    trades = []
    for _ in range(TRADES):
        roll = rng.random()
        if roll < 0.06:
            value = 0
        elif roll < 0.42:
            value = -int(rng.exponential(240_000)) - 5_000
        else:
            value = int(abs(rng.normal(150_000, 90_000))) + 1
        trades.append(
            {
                "net": value,
                "mae": -int(abs(rng.normal(120_000, 70_000))) + min(value, 0),
                "mfe": int(abs(rng.normal(160_000, 80_000))) + max(value, 0),
                "scale": round(float(rng.uniform(80_000, 420_000)), 2),
            }
        )
    return {
        "capital_paise": CAPITAL_PAISE,
        "days": [
            {
                "date": day.isoformat(),
                "net": value,
                "rate": RATES[0] if day < RATE_CHANGE else RATES[1],
            }
            for day, value in zip(days, net)
        ],
        "benchmark": benchmark,
        "vix_change": vix_change,
        "trades": trades,
    }


def plain(value):
    if isinstance(value, dict):
        return {key: plain(item) for key, item in value.items()}
    if isinstance(value, (list, tuple)):
        return [plain(item) for item in value]
    if isinstance(value, (np.floating, np.integer)):
        return value.item()
    return value


def write(name, value):
    text = json.dumps(plain(value), indent=1, sort_keys=True) + "\n"
    (HERE / name).write_text(text)


def main():
    for package, version in PINNED.items():
        found = importlib.metadata.version(package)
        assert found == version, f"{package} is {found}, pinned at {version}"
    data = make_series()
    write("series.json", data)
    write(
        "expected.json",
        {
            "versions": PINNED,
            "ratios": ratio_values(data),
            "inference": inference_values(data),
            "tail": tail_values(data),
            "trades": trade_values(data),
            "days": series_of_days(data),
            "distribution": distribution_values(),
            "monte_carlo": monte_carlo_values(data),
        },
    )
    write(
        "sweep.json",
        {
            "versions": PINNED,
            "stream": stream_values(),
            "expansions": expansions(),
            "grid": grid_values(),
            "walk_forward": walk_forward_values(SESSIONS),
            "cpcv": cpcv_values(SESSIONS),
        },
    )
    write(
        "manifest.json",
        {
            "generator": "generate.py",
            "files": ["series.json", "expected.json", "sweep.json"],
            "versions": PINNED,
            "series_seed": SERIES_SEED,
            "sessions": SESSIONS,
            "trades": TRADES,
        },
    )


if __name__ == "__main__":
    main()
