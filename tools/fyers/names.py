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
UNSAFE = re.compile(r"[^A-Za-z0-9._-]")


def weekly_code(day: date) -> str:
    return f"{day:%y}{WEEKLY_MONTHS[day.month - 1]}{day:%d}"


def monthly_code(day: date) -> str:
    return f"{day:%y}{MONTHS[day.month - 1]}"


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


def root_of(masters: dict[str, Master], underlying: str) -> str | None:
    by_token = tokens(masters)
    for item in derivatives(masters):
        if by_token.get(item.underlying_token) == underlying:
            return item.underlying
    return None


def index_name(masters: dict[str, Master], symbol: str) -> str | None:
    for item in listings(masters, "NSE_CM", "BSE_CM"):
        if item.symbol == symbol and item.kind == INDEX and item.underlying:
            return item.underlying
    return None


def folder_name(name: str) -> str:
    return UNSAFE.sub("_", name)
