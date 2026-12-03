from collections.abc import Callable
from dataclasses import dataclass
from datetime import date
from typing import Protocol
from urllib.parse import urlencode

from tools.fyers.answers import answer
from tools.fyers.credentials import Token
from tools.fyers.transport import Reply

DATA_HOST = "https://api-t1.fyers.in"
HISTORY = "/data/history"
EXPIRY_DATES = "/data/history/fno/expired/expiry-dates"
CONTRACTS = "/data/history/fno/expired/underlying-symbols"
EXPIRED = "/data/history/fno/expired/historical-data"
EPOCH = "0"
CALENDAR = "1"
YES = "1"


@dataclass(frozen=True)
class Answer:
    body: dict
    text: str


class Pacer(Protocol):
    def run(self, call: Callable[[], Answer]) -> Answer: ...


def span(start: int, end: int) -> dict[str, str]:
    return {"date_format": EPOCH, "range_from": str(start), "range_to": str(end)}


@dataclass(frozen=True)
class FyersClient:
    send: Callable[[str, str, dict, bytes | None], Reply]
    token: Token
    limiter: Pacer

    def get(self, path: str, params: dict[str, str]) -> Answer:
        url = f"{DATA_HOST}{path}?{urlencode(params)}"
        headers = {"Authorization": self.token.header()}

        def call() -> Answer:
            reply = self.send("GET", url, headers, None)
            return Answer(answer(reply), reply.text)

        return self.limiter.run(call)

    def history(
        self, symbol: str, resolution: str, start: int, end: int, oi: bool
    ) -> Answer:
        params = {"symbol": symbol, "resolution": resolution, **span(start, end)}
        return self.get(HISTORY, {**params, "oi_flag": YES} if oi else params)

    def expired_history(
        self, symbol: str, resolution: str, start: int, end: int
    ) -> Answer:
        params = {"symbol": symbol, "resolution": resolution, **span(start, end)}
        return self.get(EXPIRED, {**params, "include_oi": YES})

    def expiry_dates(self, symbol: str, first: date, last: date) -> Answer:
        params = {
            "symbol": symbol,
            "range_from": first.isoformat(),
            "range_to": last.isoformat(),
            "date_format": CALENDAR,
        }
        return self.get(EXPIRY_DATES, params)

    def contracts(self, symbol: str, expiry: date) -> Answer:
        return self.get(
            CONTRACTS, {"symbol": symbol, "expiry_date": expiry.isoformat()}
        )
