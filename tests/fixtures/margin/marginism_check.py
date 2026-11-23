"""Works books.json through marginism, so the margin tests have a side that is not our code.

Run where marginism 0.1.1 is installed (github.com/marketcalls/marginism, commit 733c56d, MIT); it is never a
dependency of this project. `python3 marginism_check.py > marginism.json`. Amounts are paise as marginism gives them.
"""

import json
import pathlib

from marginism import SpanCalculator
from marginism.exposure import ExposureConfig
from marginism.portfolio import Position

HERE = pathlib.Path(__file__).parent
RATES = ExposureConfig(overrides={"M&M": 0.0525})


def paise(rupees):
    return round(rupees * 100, 6)


def worked(calculator, book):
    legs = [Position(symbol, kind, quantity=quantity, expiry=expiry, strike=strike)
            for symbol, kind, expiry, strike, quantity in book["legs"]]
    result = calculator.calculate(legs)
    assert not result.unmatched, result.unmatched
    [commodity] = result.by_commodity.values()
    return {
        "name": book["name"],
        "scan": paise(commodity.scan_risk),
        "calendar": paise(commodity.calendar_spread_charge),
        "nov": paise(commodity.net_option_value),
        "span": paise(result.span_margin),
        "elm": paise(result.exposure_margin),
    }


def main():
    calculator = SpanCalculator.from_file(str(HERE / "nsccl.20261104.i1.spn"), exposure=RATES)
    books = json.loads((HERE / "books.json").read_text())
    print(json.dumps([worked(calculator, book) for book in books], indent=1))


main()
