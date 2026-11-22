from copy import deepcopy

STRIKE = 2_500_000
EXPIRY = "2026-10-27"


def row(clock, price, bid=None, ask=None, spot=STRIKE, vix=1600, axis=None):
    return {
        "clock": clock,
        "spot": spot,
        "vix": vix,
        "ce": [
            price,
            price - 10 if bid is None else bid,
            price + 10 if ask is None else ask,
        ],
        "pe": [9000, 8990, 9010],
        "strikes": axis or [STRIKE - 5000, STRIKE, STRIKE + 5000],
    }


FRIDAY = [
    row("09:15:00", 10100, vix=1500),
    row("09:20:00", 10000),
    row("09:20:01", 10010, bid=10000, ask=10020),
    row("09:25:00", 8500),
    row("09:25:01", 8510, ask=8520),
    row("15:29:59", 9000),
]
MONDAY = [
    row("09:15:00", 8000, axis=[STRIKE, STRIKE + 5000, STRIKE + 10000]),
    row("09:16:00", 8100),
    row("09:16:01", 8200, ask=8210),
    row("09:20:00", 8000),
    row("09:20:01", 8010, bid=8000, ask=8020),
    row("15:29:59", 7500),
]
TUESDAY = [
    row("09:15:00", 7000),
    row("09:15:01", 7010),
    row("09:16:00", 7100),
    row("09:16:01", 7110),
    row("09:20:00", 7000),
    row("09:20:01", 7010),
    row("15:15:00", 6500),
    row("15:15:01", 6510),
    row("15:29:59", 6000),
]


def trading(frame, oi, volume):
    return {**frame, "oi": {"ce": oi}, "volume": {"ce": volume}}


FIRST_TRADE_FRIDAY = [
    trading(row("09:15:00", 13874, vix=1500), 0, 0),
    trading(row("09:20:00", 13874, bid=10000, ask=10020), 0, 0),
    trading(row("09:20:01", 13874, bid=10000, ask=10020), 0, 0),
    trading(row("09:20:02", 10015, bid=10005, ask=10025), 0, 75),
    trading(row("09:20:03", 10010, bid=9995, ask=10015), 4000, 150),
    row("15:29:59", 9000),
]
FIRST_TRADE_MONDAY = [
    trading(row("09:15:00", 9000), 4000, 0),
    trading(row("09:16:00", 9000, bid=8100, ask=8120), 0, 0),
    trading(row("09:16:01", 9000, bid=8190, ask=8210), 0, 0),
    trading(row("09:20:00", 8000), 4000, 30),
    row("15:29:59", 7500),
]


def day(date, rows, expiry=EXPIRY, underlying="NIFTY"):
    return {"date": date, "expiry": expiry, "underlying": underlying, "rows": rows}


STEADY = [
    day("2026-10-23", FRIDAY),
    day("2026-10-26", MONDAY),
    day("2026-10-27", TUESDAY),
]


def scenarios():
    cases = {"steady": deepcopy(STEADY)}
    shock = deepcopy(STEADY)
    for frame in shock[1]["rows"]:
        frame["ce"] = [90000, 89990, 90010]
    cases["future_shock"] = shock
    no_price = deepcopy(STEADY)
    for frame in no_price[1]["rows"]:
        frame["ce"] = [0, 0, 0]
    cases["no_price"] = no_price
    no_axis = deepcopy(STEADY)
    for frame in no_axis[1]["rows"]:
        frame["strikes"] = [STRIKE + 5000, STRIKE + 10000]
    cases["no_axis"] = no_axis
    missing = deepcopy(STEADY)
    missing[1]["underlying"] = "BANKNIFTY"
    cases["missing"] = missing
    rolled = deepcopy(STEADY)
    rolled[1]["expiry"] = "2026-11-03"
    rolled[2]["expiry"] = "2026-11-03"
    cases["rolled"] = rolled
    reentry = deepcopy(STEADY)
    reentry[1]["rows"] = [
        row("09:15:00", 12499),
        row("09:15:01", 12500),
        row("09:15:02", 12500, ask=12510),
        row("10:00:00", 10001),
        row("10:00:01", 10000),
        row("10:00:02", 10000, bid=9990),
        row("15:29:59", 9500),
    ]
    reentry[2]["rows"] = [
        row("09:15:00", 12487),
        row("09:15:01", 12488, ask=12500),
        row("09:15:02", 12490, ask=12500),
        row("10:00:00", 10000),
        row("10:00:01", 10000),
        row("15:15:00", 9000),
        row("15:15:01", 9000),
    ]
    cases["reentry"] = reentry
    held_filter = deepcopy(reentry)
    held_filter[1]["rows"][3:] = [
        row("10:00:00", 10001, vix=1400),
        row("10:00:01", 10000, vix=1400),
        row("10:00:02", 10000, bid=9990, vix=1400),
        {**row("11:00:00", 10000, vix=1400), "pe": [12000, 11990, 12010]},
        {**row("11:00:01", 10000, vix=1400), "pe": [12000, 11990, 12010]},
        row("15:29:59", 9500, vix=1400),
    ]
    cases["held_filter"] = held_filter
    expiry_rows = [
        row("09:15:00", 11000),
        row("15:30:00", 16000, spot=STRIKE + 10000),
        row("15:39:58", 17000, spot=STRIKE + 20000),
        row("15:40:01", 900000, spot=STRIKE + 900000),
    ]
    cases["expiry"] = [day("2026-10-26", FRIDAY), day("2026-10-27", expiry_rows)]
    cases["fractional"] = [
        day("2026-12-07", FRIDAY, expiry="2026-12-08"),
        day(
            "2026-12-08",
            [
                row("09:15:00", 11000),
                row("15:00:00", 15000, spot=STRIKE + 1),
                row("15:29:58", 15000, spot=STRIKE + 2),
                row("15:30:01", 900000, spot=STRIKE + 900000),
            ],
            expiry="2026-12-08",
        ),
    ]
    cases["expired_btst"] = [
        day("2026-10-27", TUESDAY),
        day(
            "2026-10-28",
            [
                row("09:15:00", 8000),
                row("09:15:01", 8010, bid=8000),
                row("09:16:00", 8100),
                row("09:16:01", 8200),
                row("15:29:59", 7500),
            ],
            expiry="2026-11-03",
        ),
    ]
    cases["first_trade"] = [
        day("2026-10-23", FIRST_TRADE_FRIDAY),
        day("2026-10-26", FIRST_TRADE_MONDAY),
    ]
    cases["missing_expiry"] = [
        day("2026-10-26", FRIDAY),
        day("2026-10-27", TUESDAY, underlying="BANKNIFTY"),
        day("2026-10-28", MONDAY, expiry="2026-11-03"),
    ]
    return cases
