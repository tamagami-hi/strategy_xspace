from collections.abc import Callable
from dataclasses import dataclass
from datetime import date
from typing import Protocol
from urllib.parse import urlencode

from tools.fyers.answers import answer
from tools.fyers.credentials import Token
from tools.fyers.ist import day_end, day_start
from tools.fyers.transport import Reply

DATA_HOST = "https://api-t1.fyers.in"
HISTORY = "/data/history"
EXPIRY_DATES = "/data/history/fno/expired/expiry-dates"
CONTRACTS = "/data/history/fno/expired/underlying-symbols"
EXPIRED = "/data/history/fno/expired/historical-data"
ONE_MINUTE = "1"
EPOCH = "0"
CALENDAR = "1"
YES = "1"


class Pacer(Protocol):
    def run(self, call: Callable[[], dict]) -> dict: ...


def epochs(first: date, last: date) -> dict[str, str]:
    return {
        "date_format": EPOCH,
        "range_from": str(day_start(first)),
        "range_to": str(day_end(last)),
    }


@dataclass(frozen=True)
class FyersClient:
    send: Callable[[str, str, dict, bytes | None], Reply]
    token: Token
    limiter: Pacer

    def get(self, path: str, params: dict[str, str]) -> dict:
        url = f"{DATA_HOST}{path}?{urlencode(params)}"
        headers = {"Authorization": self.token.header()}
        return self.limiter.run(lambda: answer(self.send("GET", url, headers, None)))

    def history(self, symbol: str, first: date, last: date, oi: bool) -> dict:
        params = {"symbol": symbol, "resolution": ONE_MINUTE, **epochs(first, last)}
        return self.get(HISTORY, {**params, "oi_flag": YES} if oi else params)

    def expired_history(self, symbol: str, first: date, last: date) -> dict:
        params = {"symbol": symbol, "resolution": ONE_MINUTE, **epochs(first, last)}
        return self.get(EXPIRED, {**params, "include_oi": YES})

    def expiry_dates(self, symbol: str, first: date, last: date) -> dict:
        params = {
            "symbol": symbol,
            "range_from": first.isoformat(),
            "range_to": last.isoformat(),
            "date_format": CALENDAR,
        }
        return self.get(EXPIRY_DATES, params)

    def contracts(self, symbol: str, expiry: date) -> dict:
        return self.get(
            CONTRACTS, {"symbol": symbol, "expiry_date": expiry.isoformat()}
        )
