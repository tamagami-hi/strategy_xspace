import json
from datetime import date, datetime

import fyers_short
from fyers_chains import (
    SENSEX,
    VIX,
    keep_contract,
    keep_expiries,
    keep_index,
    option_row,
)
from fyers_world import FIXTURES, at

from tools.fyers.ist import IST
from tools.fyers.masters import NAMES

FRIDAY, MONDAY, TUESDAY, WEDNESDAY, THURSDAY = (
    date(2026, 12, d) for d in (18, 28, 29, 30, 31)
)
BEFORE, WEEK, HOLIDAY = (date(2026, 12, d) for d in (17, 24, 25))
LISTED = date(2024, 6, 3)
RUN = date(2026, 12, 27)
OLD = (80_000, 81_000)
LIVE = tuple(range(80_000, 81_001, 100))
TOKENS = {"NSE_FO": ("NIFTY", "101000000026000"), "BSE_FO": ("SENSEX", "12100000001")}
MOVED = f"the symbol masters name its contracts under {THURSDAY}"


def december(strike, side="CE"):
    return f"BSE:SENSEX26DEC{strike}{side}"


def master_row(symbol, expiry, name="BSE_FO", kind=14):
    root, token = TOKENS[name]
    stamp = int(
        datetime(expiry.year, expiry.month, expiry.day, 15, 30, tzinfo=IST).timestamp()
    )
    side, strike = (symbol[-2:], "1.0") if kind == 14 else ("XX", "0.0")
    return (
        f"1,{root},{kind},20,0.05,,0915-1530,{RUN},{stamp},{symbol},12,11,1,{root},1,"
        f"{strike},{side},{token},,0,0"
    )


def keep_masters(raw, rows, day=RUN, name="BSE_FO"):
    for each in NAMES:
        own = "\n".join(rows) + "\n" if each == name else ""
        held = (FIXTURES / f"master_{each}.csv").read_text()
        raw.keep_file(f"masters/{day}/{each}", ".csv", (own + held).encode())


def keep_list(raw, underlying, expiry, options, futures=()):
    lists = {"options": list(options), "futures": list(futures)}
    fyers_short.keep_list(raw, underlying, expiry, lists)


def keep_option(raw, symbol, expiry, trading, underlying=SENSEX, **more):
    window = more.pop("window", (LISTED, expiry))
    rows = [option_row(at(day, 9, 15 + n), 10.0 + n) for day in trading for n in (0, 1)]
    keep_contract(raw, underlying, expiry, symbol, window, rows, **more)


def keep_spots(raw, trading, underlying=SENSEX, price=80_440.0):
    for day in trading:
        keep_index(raw, underlying, day, {at(day, 9, 15): price, at(day, 9, 16): price})
        keep_index(raw, VIX, day, {at(day, 9, 15): 12.25})


def sensex(raw):
    trading = (FRIDAY, MONDAY, TUESDAY)
    keep_spots(raw, trading)
    keep_expiries(raw, SENSEX, [BEFORE, WEEK, HOLIDAY, HOLIDAY, TUESDAY])
    for expiry, strike, days in (
        (HOLIDAY, OLD[0], trading[:1]),
        (TUESDAY, OLD[1], trading),
    ):
        both = [december(strike, side) for side in ("CE", "PE")]
        keep_list(raw, SENSEX, expiry, both)
        for symbol in both:
            keep_option(raw, symbol, expiry, days)
    keep_option(raw, "BSE:SENSEX26D2499000CE", WEEK, ())
    for side in ("CE", "PE"):
        keep_option(raw, f"BSE:SENSEX26D2480000{side}", WEEK, trading[:1])
        for strike in LIVE:
            asked = {"endpoint": "history-oi", "window": (LISTED, TUESDAY)}
            keep_option(raw, december(strike, side), THURSDAY, trading, **asked)
    return raw


def raw_files(out):
    held = {
        str(p.relative_to(out)): p.read_bytes()
        for p in (out / "_raw").rglob("*")
        if p.is_file()
    }
    return held, (out / "_state/checkpoints.jsonl").read_bytes()


def pin(out, day=RUN):
    (out / "_state").mkdir(parents=True, exist_ok=True)
    (out / "_state/run.json").write_text(json.dumps({"date": f"{day}"}))
