import time
from collections.abc import Callable
from dataclasses import dataclass, field
from datetime import date
from typing import Protocol
from urllib.parse import urlencode

from tools.fyers.answers import ServerError, answer
from tools.fyers.credentials import Token
from tools.fyers.transport import NetworkError, Reply

DATA_HOST = "https://api-t1.fyers.in"
HISTORY = "/data/history"
EXPIRY_DATES = "/data/history/fno/expired/expiry-dates"
CONTRACTS = "/data/history/fno/expired/underlying-symbols"
EXPIRED = "/data/history/fno/expired/historical-data"
EPOCH = "0"
CALENDAR = "1"
YES = "1"
RETRIES = 3
PAUSES_SECONDS = (30, 60, 120)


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
    sleep: Callable[[float], None] = field(default=time.sleep)

    def get(self, path: str, params: dict[str, str], retries: int = RETRIES) -> Answer:
        url = f"{DATA_HOST}{path}?{urlencode(params)}"
        headers = {"Authorization": self.token.header()}

        def call() -> Answer:
            reply = self.send("GET", url, headers, None)
            return Answer(answer(reply), reply.text)

        attempt = 0
        while True:
            try:
                return self.limiter.run(call)
            except (ServerError, NetworkError):
                if attempt >= retries:
                    raise
                self.sleep(PAUSES_SECONDS[attempt])
                attempt += 1

    def history(
        self,
        symbol: str,
        resolution: str,
        start: int,
        end: int,
        oi: bool,
        retries: int = RETRIES,
    ) -> Answer:
        params = {"symbol": symbol, "resolution": resolution, **span(start, end)}
        return self.get(HISTORY, {**params, "oi_flag": YES} if oi else params, retries)

    def expired_history(
        self,
        symbol: str,
        resolution: str,
        start: int,
        end: int,
        greeks: bool = False,
        retries: int = RETRIES,
    ) -> Answer:
        params = {"symbol": symbol, "resolution": resolution, **span(start, end)}
        params = {**params, "include_oi": YES}
        return self.get(
            EXPIRED, {**params, "include_greeks": YES} if greeks else params, retries
        )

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
