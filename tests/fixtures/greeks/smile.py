"""Write smile.json: a known smile, quoted and read back without the Rust code (ANA-11).

Run from the repository root:

    python3 tests/fixtures/greeks/smile.py

Two NIFTY days, one six days from expiry and one on expiry day, three frames
each, every frame on its own 101-strike axis. The quotes are Black-76 prices of
a known smile, in paise, with a one-paisa spread. Everything under `expected`
is then read from those quotes alone: the forward by put-call parity, each IV
by scipy's brentq, each delta by scipy's normal, the wings and the volatility
at the forward by numpy.interp, the slope by numpy.polyfit. `true_iv_call_25`,
`true_iv_put_25` and `true_butterfly` are the smile's own, solved from the smile
and not from the quotes. `s_table_iv_atm` is the S table's ATM, the mean of the
call's and put's IV at the strike nearest the spot.

Units: strikes, spot and quotes in paise; time in years of 365 days (ENG-9),
to the expiry day's 15:30 IST; the rate continuous per year (ENG-8).
"""

from __future__ import annotations

import json
import math
from datetime import datetime, timedelta, timezone
from itertools import pairwise
from pathlib import Path

import numpy
from scipy.optimize import brentq
from scipy.stats import norm

HERE = Path(__file__).resolve().parent
COMMAND = "python3 tests/fixtures/greeks/smile.py"
IST = timezone(timedelta(hours=5, minutes=30))
MS_PER_YEAR = 365 * 86_400_000
RATE = 0.055
WING = 0.25
STEP = 5_000
HALF_WIDTH = 50
EXPIRY_CLOSE = "15:30:00"

BASE = 0.13
SKEW = -0.012
CURVE = 0.004
FLAT_BEYOND = 4.0

CASES = [
    {
        "name": "six_days",
        "date": "2026-10-28",
        "expiry": "2026-11-03",
        "frames": [
            ("open", "09:15:00", 2_452_035, None),
            ("entry", "09:20:00", 2_456_706, 3),
            ("close", "15:29:59", 2_461_240, None),
        ],
    },
    {
        "name": "expiry_day",
        "date": "2026-11-03",
        "expiry": "2026-11-03",
        "frames": [
            ("open", "09:15:00", 2_447_815, None),
            ("entry", "09:20:00", 2_446_690, None),
            ("close", "14:00:00", 2_450_325, None),
        ],
    },
]


def instant_ms(date: str, clock: str) -> int:
    moment = datetime.fromisoformat(f"{date}T{clock}").replace(tzinfo=IST)
    return int(moment.timestamp()) * 1000


def black76(side: str, forward: float, strike: float, years: float, sigma: float):
    discount = math.exp(-RATE * years)
    root = sigma * math.sqrt(years)
    d1 = (math.log(forward / strike) + 0.5 * root * root) / root
    d2 = d1 - root
    if side == "call":
        price = discount * (forward * norm.cdf(d1) - strike * norm.cdf(d2))
        return price, discount * norm.cdf(d1)
    price = discount * (strike * norm.cdf(-d2) - forward * norm.cdf(-d1))
    return price, -discount * norm.cdf(-d1)


def smile(strike: float, forward: float, years: float) -> float:
    x = math.log(strike / forward) / (BASE * math.sqrt(years))
    held = max(-FLAT_BEYOND, min(FLAT_BEYOND, x))
    return BASE + SKEW * held + CURVE * held * held


def true_wing(side: str, forward: float, years: float) -> float:
    def excess(strike: float) -> float:
        sigma = smile(strike, forward, years)
        return abs(black76(side, forward, strike, years, sigma)[1]) - WING

    span = 8.0 * BASE * math.sqrt(years) * forward
    low, high = (
        (forward, forward + span) if side == "call" else (forward - span, forward)
    )
    return smile(brentq(excess, low, high), forward, years)


def quoted(price_paise: float) -> tuple[int, int]:
    return math.floor(price_paise), math.ceil(price_paise)


def quotes(spot: int, years: float, blank: int | None) -> dict:
    forward = spot * math.exp(RATE * years)
    centre = round(spot / STEP) * STEP
    strikes = [centre + step * STEP for step in range(-HALF_WIDTH, HALF_WIDTH + 1)]
    written = {name: [] for name in ("call_bid", "call_ask", "put_bid", "put_ask")}
    outward_call = [k for k in strikes if k >= forward]
    empty = None if blank is None else outward_call[blank]
    for strike in strikes:
        sigma = smile(strike, forward, years)
        for side in ("call", "put"):
            price = black76(side, forward, strike, years, sigma)[0]
            bid, ask = (0, 0) if strike == empty else quoted(price)
            written[f"{side}_bid"].append(bid)
            written[f"{side}_ask"].append(ask)
    return {"spot": spot, "strikes": strikes, **written}


def usable_mid(bid: int, ask: int) -> float | None:
    return (bid + ask) / 2.0 if bid > 0 and ask > 0 and ask >= bid else None


def parity_forward(frame: dict, years: float) -> float:
    pairs = []
    for at, strike in enumerate(frame["strikes"]):
        call = usable_mid(frame["call_bid"][at], frame["call_ask"][at])
        put = usable_mid(frame["put_bid"][at], frame["put_ask"][at])
        if call is not None and put is not None:
            pairs.append((abs(call - put), strike, call - put))
    _, strike, difference = min(pairs, key=lambda pair: pair[0])
    return strike + math.exp(RATE * years) * difference


def read_quote(frame: dict, side: str, at: int, forward: float, years: float):
    mid = usable_mid(frame[f"{side}_bid"][at], frame[f"{side}_ask"][at])
    if mid is None:
        return None
    strike = frame["strikes"][at]
    discount = math.exp(-RATE * years)
    worth = forward - strike if side == "call" else strike - forward
    bound = forward if side == "call" else strike
    if mid <= max(worth, 0.0) * discount or mid >= bound * discount:
        return None

    def excess(sigma: float) -> float:
        return black76(side, forward, strike, years, sigma)[0] - mid

    sigma = brentq(excess, 1e-4, 5.0, xtol=1e-12)
    delta = black76(side, forward, strike, years, sigma)[1]
    return {"at": at, "strike": strike, "iv": sigma, "delta": abs(delta)}


def wing(known: list[dict]) -> dict:
    for inner, outer in pairwise(known):
        if inner["delta"] >= WING > outer["delta"]:
            if abs(inner["at"] - outer["at"]) != 1:
                return {"missing": "gap"}
            iv = numpy.interp(
                WING, [outer["delta"], inner["delta"]], [outer["iv"], inner["iv"]]
            )
            return {"iv": float(iv), "bracket": [inner["at"], outer["at"]]}
    return {"missing": "unreached"}


def nearest_position(strikes: list[int], spot: int) -> int:
    return min(range(len(strikes)), key=lambda at: (abs(strikes[at] - spot), at))


def at_forward(put: dict, call: dict, forward: float) -> float:
    below, above = (math.log(q["strike"] / forward) for q in (put, call))
    return float(numpy.interp(0.0, [below, above], [put["iv"], call["iv"]]))


def s_table_atm(frame: dict, forward: float, years: float) -> float:
    atm = nearest_position(frame["strikes"], frame["spot"])
    both = [read_quote(frame, side, atm, forward, years) for side in ("call", "put")]
    return sum(quote["iv"] for quote in both) / 2.0


def expected(frame: dict, years: float) -> dict:
    forward = parity_forward(frame, years)
    strikes = frame["strikes"]
    calls = [
        read_quote(frame, "call", at, forward, years)
        for at, strike in enumerate(strikes)
        if strike >= forward
    ]
    puts = [
        read_quote(frame, "put", at, forward, years)
        for at, strike in reversed(list(enumerate(strikes)))
        if strike < forward
    ]
    calls = [quote for quote in calls if quote is not None]
    puts = [quote for quote in puts if quote is not None]
    iv_atm = at_forward(puts[0], calls[0], forward)
    call, put = wing(calls), wing(puts)
    found = {
        "forward_paise": forward,
        "years": years,
        "iv_atm": iv_atm,
        "s_table_iv_atm": s_table_atm(frame, forward, years),
        "atm_neighbours": [puts[0]["at"], calls[0]["at"]],
        "iv_call_25": call.get("iv"),
        "iv_put_25": put.get("iv"),
        "call_bracket": call.get("bracket"),
        "put_bracket": put.get("bracket"),
        "risk_reversal": None,
        "butterfly": None,
        "slope": None,
        "slope_strikes": None,
        "unknown": None,
    }
    if "missing" in call:
        found["unknown"] = f"call_{call['missing']}"
    elif "missing" in put:
        found["unknown"] = f"put_{put['missing']}"
    if found["unknown"] is not None:
        return found
    low, high = put["bracket"][1], call["bracket"][1]
    used = [quote for quote in puts + calls if low <= quote["at"] <= high]
    x = [math.log(q["strike"] / forward) / (iv_atm * math.sqrt(years)) for q in used]
    y = [q["iv"] for q in used]
    found["risk_reversal"] = call["iv"] - put["iv"]
    found["butterfly"] = 0.5 * (call["iv"] + put["iv"]) - iv_atm
    found["slope"] = float(numpy.polyfit(x, y, 1)[0])
    found["slope_strikes"] = len(used)
    return found


def frame_of(case: dict, moment: str, clock: str, spot: int, blank: int | None) -> dict:
    timestamp_ms = instant_ms(case["date"], clock)
    years = (instant_ms(case["expiry"], EXPIRY_CLOSE) - timestamp_ms) / MS_PER_YEAR
    frame = quotes(spot, years, blank)
    forward = spot * math.exp(RATE * years)
    call_25 = true_wing("call", forward, years)
    put_25 = true_wing("put", forward, years)
    return {
        "moment": moment,
        "timestamp_ms": timestamp_ms,
        **frame,
        "expected": expected(frame, years),
        "true_iv_call_25": call_25,
        "true_iv_put_25": put_25,
        "true_butterfly": 0.5 * (call_25 + put_25) - BASE,
    }


def main() -> None:
    cases = [
        {
            "name": case["name"],
            "date": case["date"],
            "expiry": case["expiry"],
            "frames": [frame_of(case, *frame) for frame in case["frames"]],
        }
        for case in CASES
    ]
    written = {"command": COMMAND, "rate": RATE, "cases": cases}
    text = json.dumps(written, indent=1, sort_keys=True) + "\n"
    (HERE / "smile.json").write_text(text, encoding="utf-8")
    for case in cases:
        for frame in case["frames"]:
            found = frame["expected"]
            print(
                case["name"], frame["moment"], found["unknown"], found["slope_strikes"]
            )


if __name__ == "__main__":
    main()
