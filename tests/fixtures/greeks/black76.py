"""Write black76.json: Black-76 values from an implementation of their own (A3).

Run from the repository root:

    python3 tests/fixtures/greeks/black76.py

The Rust greeks module prices through the blackscholes crate; these values
come from the formulas alone, with the standard library's erf, so the tests
compare two implementations. Units: the forward, the strike and the price in
rupees; time in years of 365 days (ENG-9); the rate continuous per year; theta
per calendar day (1/365 of a year); vega per volatility point; rho per
percentage point of the rate with the forward held, as Black-76 has it.
"""

from __future__ import annotations

import json
import math
from pathlib import Path

HERE = Path(__file__).resolve().parent
COMMAND = "python3 tests/fixtures/greeks/black76.py"


def cdf(x: float) -> float:
    return 0.5 * (1.0 + math.erf(x / math.sqrt(2.0)))


def pdf(x: float) -> float:
    return math.exp(-0.5 * x * x) / math.sqrt(2.0 * math.pi)


def black76(
    side: str, forward: float, strike: float, years: float, rate: float, sigma: float
):
    discount = math.exp(-rate * years)
    root = sigma * math.sqrt(years)
    d1 = (math.log(forward / strike) + 0.5 * sigma * sigma * years) / root
    d2 = d1 - root
    if side == "call":
        price = discount * (forward * cdf(d1) - strike * cdf(d2))
        delta = discount * cdf(d1)
    else:
        price = discount * (strike * cdf(-d2) - forward * cdf(-d1))
        delta = -discount * cdf(-d1)
    decay = discount * forward * pdf(d1) * sigma / (2.0 * math.sqrt(years))
    return {
        "price": price,
        "delta": delta,
        "gamma": discount * pdf(d1) / (forward * root),
        "theta": (rate * price - decay) / 365.0,
        "vega": 0.01 * discount * forward * math.sqrt(years) * pdf(d1),
        "rho": -0.01 * years * price,
    }


def cases():
    found = []
    for forward in (24_567.06, 82_045.01):
        step = 50.0 if forward < 50_000 else 100.0
        atm = round(forward / step) * step
        for strike in (atm - 6 * step, atm, atm + 6 * step):
            for days in (0.5, 6.0, 30.0):
                for rate in (0.055, 0.0525):
                    for sigma in (0.12, 0.25):
                        for side in ("call", "put"):
                            years = days / 365.0
                            found.append(
                                {
                                    "side": side,
                                    "forward": forward,
                                    "strike": strike,
                                    "years": years,
                                    "rate": rate,
                                    "sigma": sigma,
                                    **black76(
                                        side, forward, strike, years, rate, sigma
                                    ),
                                }
                            )
    return found


def main() -> None:
    written = {"command": COMMAND, "cases": cases()}
    text = json.dumps(written, indent=1, sort_keys=True) + "\n"
    (HERE / "black76.json").write_text(text, encoding="utf-8")
    print(f"wrote {len(written['cases'])} cases")


if __name__ == "__main__":
    main()
