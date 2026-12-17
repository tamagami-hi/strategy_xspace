import json
from datetime import date

from fyers_world import at
from tools.fyers.chainfile import decode_chain
from tools.fyers.ist import day_end, day_start
from tools.fyers.names import weekly_code
from tools.fyers.rawstore import Raw

NIFTY = "NSE:NIFTY50-INDEX"
SENSEX = "BSE:SENSEX-INDEX"
VIX = "NSE:INDIAVIX-INDEX"
DAY = date(2026, 11, 26)
EARLIER = date(2026, 11, 23)
NEAR = date(2026, 12, 1)
GREEKS = [17.84, 0.5127, 0.0006, -38.52, 4.21]
COLUMNS = [
    "timestamp",
    "open",
    "high",
    "low",
    "close",
    "volume",
    "open_interest",
    "implied_volatility",
    "delta",
    "gamma",
    "theta",
    "vega",
]


class Plain:
    suffix = ""

    def compress(self, data):
        return data

    def decompress(self, data):
        return data


def span(first: date, last: date) -> str:
    return f"{day_start(first)}-{day_end(last)}"


def keep(raw: Raw, key: str, body: dict) -> None:
    raw.keep(key, json.dumps(body), body["s"], len(body.get("candles", [])))


def keep_index(raw: Raw, symbol: str, day: date, prices: dict[int, float]) -> None:
    candles = [[t, p, p + 1, p - 1, p, 0] for t, p in sorted(prices.items())]
    keep(
        raw, f"1MIN/history/{symbol}/{span(day, day)}", {"s": "ok", "candles": candles}
    )


def option_symbol(underlying: str, root: str, expiry: date, strike: int, side: str):
    exchange = underlying.split(":")[0]
    return f"{exchange}:{root}{weekly_code(expiry)}{strike}{side}"


def option_row(stamp: int, close: float, greeks: list | None = None) -> list:
    return [stamp, close, close + 1, close - 1, close, 75, 1500, *(greeks or GREEKS)]


def keep_contract(
    raw: Raw,
    underlying: str,
    expiry: date,
    symbol: str,
    window: tuple[date, date],
    candles: list[list],
    endpoint: str = "expired-greeks",
) -> None:
    key = f"1MIN/{endpoint}/{underlying}/{expiry}/{symbol}/{span(*window)}"
    body = {"s": "ok" if candles else "no_data", "candles": candles}
    if endpoint != "history-oi":
        width = len(candles[0]) if candles else len(COLUMNS)
        body["columns"] = COLUMNS[:width]
    keep(raw, key, body)


def keep_chain(
    raw: Raw,
    underlying: str,
    root: str,
    expiry: date,
    strikes: list[int],
    days: tuple[date, ...] = (EARLIER, DAY),
) -> None:
    window = (date(2026, 11, 2), expiry)
    for strike in strikes:
        for side in ("CE", "PE"):
            symbol = option_symbol(underlying, root, expiry, strike, side)
            base = strike // 100 + (1 if side == "CE" else 2)
            candles = [
                option_row(at(day, 9, 15 + n), base + n) for day in days for n in (0, 1)
            ]
            keep_contract(raw, underlying, expiry, symbol, window, candles)


def keep_expiries(
    raw: Raw, underlying: str, options: list[date], futures: tuple[date, ...] = ()
) -> None:
    data = {
        "expiry_dates": {
            "options": [d.isoformat() for d in options],
            "futures": [d.isoformat() for d in futures],
        }
    }
    keep(
        raw,
        f"lists/expiries/{underlying}/2026-01-01_2026-12-31",
        {"code": 200, "data": data, "message": "", "s": "ok"},
    )


def read_chain_day(out, exchange: str, name: str, day: date):
    path = out / f"1MIN/CHAIN/{exchange}/{name}/{day:%Y}/{day}.bin"
    return decode_chain(path.read_bytes(), Plain())
