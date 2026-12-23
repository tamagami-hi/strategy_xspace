import re
from dataclasses import dataclass
from datetime import date

from tools.fyers.masters import (
    EQUITY,
    FUTSTK,
    FUTURES,
    INDEX,
    OPTIONS,
    OPTSTK,
    Listing,
    Master,
)

NIFTY = "NSE:NIFTY50-INDEX"
SENSEX = "BSE:SENSEX-INDEX"
VIX = "NSE:INDIAVIX-INDEX"
FIRST_SPOTS = (NIFTY, SENSEX, VIX)
FIRST_UNDERLYINGS = (NIFTY, SENSEX)
REFERENCE = {"NSE": NIFTY, "BSE": SENSEX}
OPTION_SIDES = frozenset({"CE", "PE"})
EXPIRED_FROM = {"NSE": date(2018, 10, 10), "BSE": date(2023, 8, 7)}
SYMBOL = re.compile(r"^(NSE|BSE|MCX):[A-Z0-9&_-]+(?:\.[0-9]+)?[A-Z]*$")


@dataclass(frozen=True)
class Contract:
    symbol: str
    underlying: str
    expiry: date
    kind: str


@dataclass(frozen=True)
class Stage:
    number: int
    name: str
    spot_kind: str
    spots: tuple[str, ...]
    underlyings: tuple[str, ...]


def is_symbol(symbol: str) -> bool:
    return bool(SYMBOL.fullmatch(symbol))


def exchange_of(symbol: str) -> str:
    return symbol.split(":", 1)[0]


def listings(masters: dict[str, Master], *names: str) -> list[Listing]:
    return [
        item for name in names if name in masters for item in masters[name].listings
    ]


def tokens(masters: dict[str, Master]) -> dict[str, str]:
    return {item.token: item.symbol for item in listings(masters, "NSE_CM", "BSE_CM")}


def derivatives(masters: dict[str, Master]) -> list[Listing]:
    found = listings(masters, "NSE_FO", "BSE_FO")
    return [item for item in found if item.kind in FUTURES | OPTIONS]


def underlying_of(item: Listing, by_token: dict[str, str]) -> str | None:
    return by_token.get(item.underlying_token)


def active_contracts(
    masters: dict[str, Master], underlying: str, today: date
) -> list[Contract]:
    by_token = tokens(masters)
    found = [
        Contract(
            item.symbol,
            underlying,
            item.expiry,
            "option" if item.kind in OPTIONS else "future",
        )
        for item in derivatives(masters)
        if item.expiry is not None
        and item.expiry >= today
        and underlying_of(item, by_token) == underlying
    ]
    return sorted(found, key=lambda c: (c.expiry, c.symbol))


def fno_underlyings(masters: dict[str, Master], stock: bool) -> list[str]:
    by_token = tokens(masters)
    wanted = {FUTSTK, OPTSTK} if stock else (FUTURES | OPTIONS) - {FUTSTK, OPTSTK}
    found = {
        underlying_of(item, by_token)
        for item in derivatives(masters)
        if item.kind in wanted
    }
    return sorted(symbol for symbol in found if symbol is not None)


def unmatched(masters: dict[str, Master]) -> int:
    by_token = tokens(masters)
    return sum(underlying_of(item, by_token) is None for item in derivatives(masters))


def of_kind(masters: dict[str, Master], kind: int, *names: str) -> list[str]:
    return sorted(
        {item.symbol for item in listings(masters, *names) if item.kind == kind}
    )


def stages(masters: dict[str, Master]) -> tuple[Stage, ...]:
    indices = [
        s for s in of_kind(masters, INDEX, "NSE_CM", "BSE_CM") if s not in FIRST_SPOTS
    ]
    index_fno = [
        u for u in fno_underlyings(masters, stock=False) if u not in FIRST_UNDERLYINGS
    ]
    return (
        Stage(1, "NIFTY and SENSEX", "index", FIRST_SPOTS, FIRST_UNDERLYINGS),
        Stage(2, "other indices", "index", tuple(indices), tuple(index_fno)),
        Stage(3, "NSE cash", "equity", tuple(of_kind(masters, EQUITY, "NSE_CM")), ()),
        Stage(
            4, "stock F&O", "equity", (), tuple(fno_underlyings(masters, stock=True))
        ),
    )
