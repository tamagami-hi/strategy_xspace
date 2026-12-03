from datetime import date

from fyers_world import World, at, minutes, weekdays
from tools.fyers.ist import session_minutes

HOLIDAY = date(2026, 8, 27)
SPOT_DAYS = weekdays(date(2026, 8, 18), date(2026, 9, 4), frozenset({HOLIDAY}))
SPOT_GAP = at(date(2026, 9, 2), 10, 0)
OPTION_GAP = at(date(2026, 9, 3), 11, 0)
STRIKES = range(24800, 25250, 50)
GAPPY = "NSE:NIFTY2690825000CE"
VIX_REFUSAL = {"s": "error", "code": -300, "message": "invalid symbol"}


def chain(code: str) -> list[str]:
    return [
        f"NSE:NIFTY{code}{strike}{side}" for strike in STRIKES for side in ("CE", "PE")
    ]


def spot_closes() -> dict[int, float]:
    closes = {t: 24400.0 for t in minutes(SPOT_DAYS, frozenset({SPOT_GAP}))}
    closes[session_minutes(date(2026, 8, 31))[-1]] = 25012.4
    return closes


def nifty_world() -> World:
    week_one = minutes([date(2026, 9, 1)])
    week_two = minutes(weekdays(date(2026, 9, 1), date(2026, 9, 4)))
    world = World(
        spot={"NSE:NIFTY50-INDEX": spot_closes()},
        options={"NSE:NIFTY50-INDEX": ["2026-08-25", "2026-09-01", "2026-09-08"]},
        futures={"NSE:NIFTY50-INDEX": ["2026-08-25", "2026-09-29"]},
        contracts={
            ("NSE:NIFTY50-INDEX", "2026-09-01"): {
                "futures": [],
                "options": chain("26901"),
            },
            ("NSE:NIFTY50-INDEX", "2026-09-08"): {
                "futures": [],
                "options": chain("26908"),
            },
            ("NSE:NIFTY50-INDEX", "2026-09-29"): {
                "futures": ["NSE:NIFTY26SEPFUT"],
                "options": chain("26SEP"),
            },
        },
        refuse={"NSE:INDIAVIX-INDEX": VIX_REFUSAL},
    )
    world.candles.update({symbol: week_one for symbol in chain("26901")})
    world.candles.update({symbol: week_two for symbol in chain("26908")})
    world.candles[GAPPY] = [t for t in week_two if t != OPTION_GAP]
    world.candles["NSE:NIFTY26SEPFUT"] = week_two
    return world
