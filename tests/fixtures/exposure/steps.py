"""Write steps.json: example A's two days attributed by hand, with scipy (ANA-11).

Run from the repository root:

    uv run --no-project --python 3.13 --with numpy==2.5.1 --with zstandard==0.25.0 \
        --with scipy==1.17.1 python tests/fixtures/exposure/steps.py

This is the attribution of analytics-plan section 7 written a second time and
apart from the code under test: the frames are the ones example A's fixture days
were written from, the fills are the ones its test works out by hand, the forward
is put-call parity in the same frame, the IV comes from scipy's brentq and the
Greeks from Black-76's formulas in f64. Money is in paise. The legs are in the
order the fills open them, and a leg reads at every second in `seconds` it holds.
"""

from __future__ import annotations

import json
import math
import sys
from datetime import datetime, timedelta, timezone
from pathlib import Path

from scipy.optimize import brentq
from scipy.stats import norm

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "examples"))
from generate import ATM, DAY_1, DAY_2, STRIKE_STEP, WIDTH  # noqa: E402

COMMAND = (
    "uv run --no-project --python 3.13 --with numpy==2.5.1 --with zstandard==0.25.0 "
    "--with scipy==1.17.1 python tests/fixtures/exposure/steps.py"
)
IST = timezone(timedelta(hours=5, minutes=30))
RATE = 0.0525
STEP_SECONDS = 300
LOT = 65
YEAR_MS = 365 * 86_400_000
SESSION_OPEN = "09:15:00"
EXPIRY_CLOSE = "15:40:00"
CE, PE = "CE", "PE"
SELL, BUY = -1, 1

DAYS = {
    "2026-10-26": {
        "frames": DAY_1,
        "expiry": "2026-10-27",
        "step": 1_500,
        "legs": [
            (CE, SELL, ("09:20:01", 10_140), ("11:42:18", 12_710)),
            (PE, SELL, ("09:20:01", 9_685), ("14:00:01", 12_120)),
            (CE, SELL, ("13:05:45", 10_125), ("15:15:01", 9_020)),
        ],
    },
    "2026-10-28": {
        "frames": DAY_2,
        "expiry": "2026-11-03",
        "step": 2_000,
        "legs": [
            (CE, SELL, ("09:20:03", 39_940), ("10:10:01", 50_000)),
            (PE, SELL, ("09:20:03", 37_960), ("10:10:02", 38_600)),
        ],
    },
}


def moment(day: str, clock: str) -> datetime:
    return datetime.fromisoformat(f"{day}T{clock}").replace(tzinfo=IST)


def unix_ms(day: str, clock: str) -> int:
    return round(moment(day, clock).timestamp() * 1000)


def mid(quote: tuple) -> float:
    return (quote[1] + quote[2]) / 2


def price(side: str, forward, strike, years, sigma) -> float:
    root = sigma * math.sqrt(years)
    d1 = (math.log(forward / strike) + 0.5 * sigma * sigma * years) / root
    d2 = d1 - root
    discount = math.exp(-RATE * years)
    if side == CE:
        return discount * (forward * norm.cdf(d1) - strike * norm.cdf(d2))
    return discount * (strike * norm.cdf(-d2) - forward * norm.cdf(-d1))


def greeks(side: str, forward, strike, years, sigma) -> dict:
    root = sigma * math.sqrt(years)
    d1 = (math.log(forward / strike) + 0.5 * sigma * sigma * years) / root
    discount = math.exp(-RATE * years)
    value = price(side, forward, strike, years, sigma)
    decay = discount * forward * norm.pdf(d1) * sigma / (2 * math.sqrt(years))
    return {
        "delta": discount * (norm.cdf(d1) if side == CE else norm.cdf(d1) - 1),
        "gamma": discount * norm.pdf(d1) / (forward * root),
        "theta": (RATE * value - decay) / 365,
        "vega": 0.01 * discount * forward * math.sqrt(years) * norm.pdf(d1),
    }


def frame_read(day: dict, date: str, side: str, row: tuple) -> dict:
    clock, _, _, call, put = row[:5]
    ts = unix_ms(date, clock)
    expiry = unix_ms(day["expiry"], EXPIRY_CLOSE)
    years = (expiry - ts) / YEAR_MS
    half = WIDTH // 2
    differences = [
        (abs(mid(call) - mid(put) - 2 * i * day["step"]), i)
        for i in range(-half, half + 1)
    ]
    place = min(differences)[1]
    gap = mid(call) - mid(put) - 2 * place * day["step"]
    forward = (ATM + place * STRIKE_STEP + math.exp(RATE * years) * gap) / 100
    own = mid(call if side == CE else put)
    sigma = brentq(
        lambda s: price(side, forward, ATM / 100, years, s) - own / 100,
        1e-4,
        5.0,
        xtol=1e-12,
    )
    return {
        "second": int(moment(date, clock[:8]).timestamp()),
        "mid": own,
        "forward": forward * 100,
        "years": years,
        "sigma": sigma,
        **greeks(side, forward, ATM / 100, years, sigma),
    }


def read_seconds(date: str, day: dict) -> list[int]:
    first = min(unix_ms(date, leg[2][0]) for leg in day["legs"]) // 1000
    last = max(unix_ms(date, leg[3][0]) for leg in day["legs"]) // 1000
    open_second = unix_ms(date, SESSION_OPEN) // 1000
    grid = range(open_second, last + 1, STEP_SECONDS)
    fills = {unix_ms(date, leg[i][0]) // 1000 for leg in day["legs"] for i in (2, 3)}
    return sorted(fills | {second for second in grid if second >= first})


def latest(date: str, day: dict, second: int) -> tuple:
    seen = [row for row in day["frames"] if unix_ms(date, row[0][:8]) // 1000 <= second]
    return seen[-1]


def leg_parts(date: str, day: dict, leg: tuple, seconds: list[int]) -> dict:
    side, sign, entry, exit_ = leg
    signed = sign * LOT
    start = unix_ms(date, entry[0]) // 1000
    end = unix_ms(date, exit_[0]) // 1000
    held = [second for second in seconds if start <= second <= end]
    reads = [frame_read(day, date, side, latest(date, day, second)) for second in held]
    parts = {name: 0.0 for name in ("delta", "gamma", "theta", "vega", "execution")}
    moved = 0.0
    parts["execution"] += signed * (reads[0]["mid"] - entry[1])
    for a, b in zip(reads, reads[1:]):
        change = b["forward"] - a["forward"]
        parts["delta"] += signed * a["delta"] * change
        parts["gamma"] += signed * 0.5 * a["gamma"] * change * change / 100
        parts["theta"] += signed * 100 * a["theta"] * 365 * (a["years"] - b["years"])
        parts["vega"] += signed * 100 * a["vega"] * 100 * (b["sigma"] - a["sigma"])
        moved += signed * (b["mid"] - a["mid"])
    parts["execution"] += signed * (exit_[1] - reads[-1]["mid"])
    parts["path"] = moved
    parts["reads"] = len(reads)
    return parts


def book_after_entry(date: str, day: dict) -> dict:
    second = unix_ms(date, day["legs"][0][2][0]) // 1000
    row = latest(date, day, second)
    book = {"delta": 0.0, "gamma": 0.0, "theta": 0.0, "vega": 0.0}
    for side, sign, *_ in day["legs"][:2]:
        read = frame_read(day, date, side, row)
        for name in book:
            book[name] += sign * LOT * read[name]
    return book | {"forward_paise": read["forward"]}


def day_parts(date: str, day: dict) -> dict:
    seconds = read_seconds(date, day)
    legs = [leg_parts(date, day, leg, seconds) for leg in day["legs"]]
    totals = {name: sum(leg[name] for leg in legs) for name in legs[0]}
    gross = sum(leg[1] * LOT * (leg[3][1] - leg[2][1]) for leg in day["legs"])
    used = sum(totals[name] for name in ("delta", "gamma", "theta", "vega"))
    return {
        "date": date,
        "gross_pnl": gross,
        **totals,
        "residual": gross - used - totals["execution"],
        "residual_of_the_path": totals["path"] - used,
        "book_after_entry": book_after_entry(date, day),
    }


def main() -> None:
    written = {
        "command": COMMAND,
        "rate_ppb": round(RATE * 1e9),
        "step_seconds": STEP_SECONDS,
        "days": [day_parts(date, day) for date, day in DAYS.items()],
    }
    (HERE / "steps.json").write_text(
        json.dumps(written, indent=1) + "\n", encoding="utf-8"
    )
    print(json.dumps(written["days"], indent=0)[:900])


if __name__ == "__main__":
    main()
