from collections.abc import Iterable
from dataclasses import dataclass
from datetime import date, timedelta

from tools.fyers.fetching import key_of
from tools.fyers.greeks import GREEKS
from tools.fyers.ist import day_end, day_start
from tools.fyers.universe import Contract

SECONDS = "5SEC"
RESOLUTION = "5S"
LIVE = "history-oi"
EXPIRED = "expired"
ONE_DAY = timedelta(days=1)
LISTED_BEFORE = timedelta(days=100)


@dataclass(frozen=True)
class Ask:
    key: str
    plain: str
    symbol: str
    endpoint: str
    start: int
    end: int


def window(day: date) -> str:
    return f"{day_start(day)}-{day_end(day)}"


def spot_key(spot: str, day: date) -> str:
    return key_of(SECONDS, "history", spot, window(day))


def expiries_key(underlying: str, first: date, last: date) -> str:
    return key_of(SECONDS, "lists", "expiries", underlying, f"{first}_{last}")


def list_span(first_day: date, today: date) -> tuple[date, date]:
    return first_day - LISTED_BEFORE, today - ONE_DAY


def nearest(expiries: Iterable[date], day: date) -> date | None:
    return min((e for e in expiries if e >= day), default=None)


def by_expiry(contracts: Iterable[Contract], kind: str) -> dict[date, tuple[str, ...]]:
    found: dict[date, list[str]] = {}
    for contract in contracts:
        if contract.kind == kind:
            found.setdefault(contract.expiry, []).append(contract.symbol)
    return {expiry: tuple(sorted(symbols)) for expiry, symbols in found.items()}


@dataclass(frozen=True)
class Chain:
    underlying: str
    today: date
    option_expiries: frozenset[date]
    options: dict[date, tuple[str, ...]]
    futures: dict[date, tuple[str, ...]]
    listed_after: dict[date, date]

    def future_on(self, expiry: date, day: date) -> bool:
        after = self.listed_after.get(expiry)
        return day <= expiry and (after is None or day > after)

    def ask(self, expiry: date, symbol: str, day: date, future: bool) -> Ask:
        place = f"{self.underlying}/{expiry}"
        live = expiry >= self.today
        endpoint = LIVE if live else EXPIRED if future else GREEKS
        key = key_of(SECONDS, endpoint, place, symbol, window(day))
        plain = key_of(SECONDS, EXPIRED, place, symbol, window(day))
        return Ask(
            key,
            plain if endpoint == GREEKS else "",
            symbol,
            endpoint,
            day_start(day),
            day_end(day),
        )

    def asks(self, day: date) -> list[Ask]:
        found = [
            self.ask(expiry, symbol, day, True)
            for expiry in sorted(self.futures)
            if self.future_on(expiry, day)
            for symbol in self.futures[expiry]
        ]
        expiry = nearest(self.option_expiries, day)
        symbols = self.options.get(expiry, ()) if expiry is not None else ()
        return found + [self.ask(expiry, symbol, day, False) for symbol in symbols]
