"""Three NIFTY books over stored SPAN files, worked by marginism: `real_books.py <day folder> <kind> ...` per kind.

The books, 1 lot = 65, nearest expiry: the ATM straddle sold; with it the call above and the put below whose prices in
the file are nearest 5.00 bought; and one near-month future bought. ATM is the strike nearest the file's underlying.
"""

import json
import pathlib
import subprocess
import sys
import tempfile

from marginism import SpanCalculator
from marginism.exposure import ExposureConfig
from marginism.portfolio import Position

LOT = 65
FIVE = 5.0


def books(nifty):
    expiry = nifty.expiries[0]
    strikes = {"C": {}, "P": {}}
    for option in nifty.options:
        if option.expiry == expiry:
            strikes[option.option_type][option.strike] = option.price
    both = set(strikes["C"]) & set(strikes["P"])
    atm = min(both, key=lambda strike: (abs(strike - nifty.underlying_price), strike))
    wing = lambda side, beyond: min(
        (strike for strike in strikes[side] if beyond(strike)),
        key=lambda strike: (abs(strikes[side][strike] - FIVE), abs(strike - atm)),
    )
    call, put = wing("C", lambda strike: strike > atm), wing("P", lambda strike: strike < atm)
    leg = lambda kind, strike, quantity: Position("NIFTY", kind, quantity=quantity, expiry=expiry, strike=strike)
    straddle = [leg("CE", atm, -LOT), leg("PE", atm, -LOT)]
    near = min(future.expiry for future in nifty.futures)
    return {
        "straddle": straddle,
        "four legs": straddle + [leg("CE", call, LOT), leg("PE", put, LOT)],
        "future": [Position("NIFTY", "FUT", quantity=LOT, expiry=near)],
    }, (expiry, atm, call, put)


def worked(path):
    with tempfile.NamedTemporaryFile(suffix=".spn", dir=path.parent) as plain:
        subprocess.run(["zstd", "-dcq", str(path)], stdout=plain, check=True)
        plain.flush()
        calculator = SpanCalculator.from_file(plain.name, symbols=["NIFTY"], exposure=ExposureConfig())
    nifty = calculator.span_file.get("NIFTY")
    found, chosen = books(nifty)
    for name, legs in found.items():
        result = calculator.calculate(legs)
        assert not result.unmatched, result.unmatched
        [commodity] = result.by_commodity.values()
        print(json.dumps({
            "file": path.name, "book": name, "chosen": chosen, "underlying": nifty.underlying_price,
            "scan": round(commodity.scan_risk, 4), "calendar": round(commodity.calendar_spread_charge, 4),
            "nov": round(commodity.net_option_value, 4), "span": round(result.span_margin, 4),
            "elm": round(result.exposure_margin + result.expiry_day_elm, 4),
        }))


for name in sys.argv[1:]:
    worked(pathlib.Path(name))
