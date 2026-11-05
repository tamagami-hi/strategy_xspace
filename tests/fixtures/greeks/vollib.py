"""Write vollib.json: Black-76 prices, IVs and Greeks from py_vollib (ANA-11).

Run from the repository root:

    uv run --no-project --python 3.13 --with py_vollib==1.0.1 \
        python tests/fixtures/greeks/vollib.py

The Rust greeks module reaches Black-76 through the blackscholes crate, whose
inputs and Greeks are f32; these values come from py_vollib in f64, the test
reference analytics-plan section 7 names, and never run in a running path.
Units are py_vollib's and black76.py's: rupees, years of 365 days, the rate
continuous per year, theta per calendar day, vega per volatility point, rho per
percentage point of the rate. The cases are both sides at the money, each side
in and out of the money, the deep wings a tick above nothing, six days out, the
last day and its last hour.

`allowed` is how far each value may move when each of the five inputs is
rounded to f32 alone, the sum of those moves and the rounding of the value
itself: the precision f32 allows, worked out here and not by the code under
test. For the IV it is that price's move, with the volatility itself left out
and the price rounded too, over vega per unit of volatility. Rust's tests read
it as it stands.
"""

from __future__ import annotations

import json
import math
from pathlib import Path

from py_vollib.black import black
from py_vollib.black.greeks import analytical
from py_vollib.black.implied_volatility import implied_volatility

HERE = Path(__file__).resolve().parent
COMMAND = (
    "uv run --no-project --python 3.13 --with py_vollib==1.0.1 "
    "python tests/fixtures/greeks/vollib.py"
)
FORWARD = 24_500.0
RATE = 0.0525
F32_ROUNDING = 2.0**-24
SIX_DAYS = 6 / 365
LAST_DAY = 1 / 365
LAST_HOUR = 1 / (365 * 6.25)
SIGMAS = (0.12, 0.25)
NAMES = ("price", "delta", "gamma", "theta", "vega", "rho")
SIDES = {"call": "c", "put": "p"}
SIGMA_PLACE = 4
VOLATILITY_POINTS = 100


def values(flag: str, forward, strike, years, rate, sigma) -> dict:
    args = (flag, forward, strike, years, rate, sigma)
    return {
        "price": black(*args),
        "delta": analytical.delta(*args),
        "gamma": analytical.gamma(*args),
        "theta": analytical.theta(*args),
        "vega": analytical.vega(*args),
        "rho": analytical.rho(*args),
    }


def allowed(flag: str, inputs: tuple, found: dict) -> dict:
    moved = {name: abs(found[name]) * F32_ROUNDING for name in NAMES}
    priced = abs(found["price"]) * F32_ROUNDING
    for place in range(len(inputs)):
        rounded = list(inputs)
        rounded[place] *= 1 + F32_ROUNDING
        nudged = values(flag, *rounded)
        for name in NAMES:
            moved[name] += abs(nudged[name] - found[name])
        if place != SIGMA_PLACE:
            priced += abs(nudged["price"] - found["price"])
    return moved | {"iv": priced / (found["vega"] * VOLATILITY_POINTS)}


def strike_at(flag: str, years: float, sigma: float, price: float) -> float:
    low, high = FORWARD * 0.5, FORWARD
    if flag == "c":
        low, high = FORWARD, FORWARD * 1.5
    for _ in range(200):
        middle = (low + high) / 2
        above = black(flag, FORWARD, middle, years, RATE, sigma) > price
        if (flag == "c") == above:
            low = middle
        else:
            high = middle
    return float(round(low / 50) * 50)


def strikes(years: float, sigma: float) -> list[tuple[str, float]]:
    wing_call = strike_at("c", years, sigma, 0.5)
    wing_put = strike_at("p", years, sigma, 0.5)
    near = math.ceil(FORWARD * sigma * math.sqrt(years) / 50) * 50
    return [
        ("at the money", FORWARD),
        ("near", FORWARD + near),
        ("near", FORWARD - near),
        ("deep", wing_call),
        ("deep", wing_put),
    ]


def case(side: str, where: str, strike: float, years: float, sigma: float) -> dict:
    flag = SIDES[side]
    inputs = (FORWARD, strike, years, RATE, sigma)
    found = values(flag, *inputs)
    solved = implied_volatility(found["price"], FORWARD, strike, RATE, years, flag)
    return {
        "side": side,
        "where": where,
        "forward": FORWARD,
        "strike": strike,
        "years": years,
        "rate": RATE,
        "sigma": sigma,
        **found,
        "iv": solved,
        "allowed": allowed(flag, inputs, found),
    }


def cases() -> list[dict]:
    return [
        case(side, where, strike, years, sigma)
        for years in (SIX_DAYS, LAST_DAY, LAST_HOUR)
        for sigma in SIGMAS
        for where, strike in strikes(years, sigma)
        for side in SIDES
    ]


def main() -> None:
    written = {
        "command": COMMAND,
        "library": "py_vollib 1.0.1",
        "cases": cases(),
    }
    path = HERE / "vollib.json"
    path.write_text(json.dumps(written, indent=1) + "\n")
    print(f"{len(written['cases'])} cases to {path}")


if __name__ == "__main__":
    main()
