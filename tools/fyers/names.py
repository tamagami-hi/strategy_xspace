import re
from datetime import date
from decimal import Decimal

from tools.fyers.masters import INDEX, Master
from tools.fyers.universe import derivatives, listings, tokens

MONTHS = (
    "JAN",
    "FEB",
    "MAR",
    "APR",
    "MAY",
    "JUN",
    "JUL",
    "AUG",
    "SEP",
    "OCT",
    "NOV",
    "DEC",
)
WEEKLY_MONTHS = "123456789OND"
STRIKE = re.compile(r"^(\d+(?:\.\d+)?)(CE|PE)$")
MONTHLY = re.compile(
    rf"^(.+?\d\d(?:{'|'.join(MONTHS)}))(?:FUT|\d+(?:\.\d+)?(?:CE|PE))$"
)
UNSAFE = re.compile(r"[^A-Za-z0-9._-]")


def weekly_code(day: date) -> str:
    return f"{day:%y}{WEEKLY_MONTHS[day.month - 1]}{day:%d}"


def monthly_code(day: date) -> str:
    return f"{day:%y}{MONTHS[day.month - 1]}"


def month_of(symbol: str) -> str | None:
    found = MONTHLY.fullmatch(symbol)
    return found and found.group(1)


def option_parts(symbol: str, root: str, expiry: date) -> tuple[Decimal, str] | None:
    if ":" not in symbol:
        return None
    rest = symbol.split(":", 1)[1]
    if not rest.startswith(root):
        return None
    rest = rest[len(root) :]
    for code in (weekly_code(expiry), monthly_code(expiry)):
        found = STRIKE.fullmatch(rest[len(code) :]) if rest.startswith(code) else None
        if found:
            return Decimal(found.group(1)), found.group(2)
    return None


def roots(masters: dict[str, Master]) -> dict[str, str]:
    by_token = tokens(masters)
    found: dict[str, str] = {}
    for item in derivatives(masters):
        underlying = by_token.get(item.underlying_token)
        if underlying is not None:
            found.setdefault(underlying, item.underlying)
    return found


def root_of(masters: dict[str, Master], underlying: str) -> str | None:
    return roots(masters).get(underlying)


def underlying_name(known: dict[str, str], underlying: str) -> str:
    return known.get(underlying) or underlying.split(":", 1)[1].rsplit("-", 1)[0]


def index_names(masters: dict[str, Master]) -> dict[str, str]:
    found: dict[str, str] = {}
    for item in listings(masters, "NSE_CM", "BSE_CM"):
        if item.kind == INDEX and item.underlying:
            found.setdefault(item.symbol, item.underlying)
    return found


def index_name(masters: dict[str, Master], symbol: str) -> str | None:
    return index_names(masters).get(symbol)


def folder_name(name: str) -> str:
    return UNSAFE.sub("_", name)
