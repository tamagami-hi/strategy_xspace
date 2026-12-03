import re
from dataclasses import dataclass
from datetime import date, timedelta
from decimal import Decimal

from tools.fyers.ist import days, windows
from tools.fyers.limiter import PER_MINUTE


@dataclass(frozen=True)
class Underlying:
    name: str
    spot: str
    exchange: str
    root: str
    first: date


NIFTY = Underlying("NIFTY", "NSE:NIFTY50-INDEX", "NSE", "NIFTY", date(2018, 10, 10))
SENSEX = Underlying("SENSEX", "BSE:SENSEX-INDEX", "BSE", "SENSEX", date(2023, 8, 7))
UNDERLYINGS = {u.name: u for u in (NIFTY, SENSEX)}
VIX = "NSE:INDIAVIX-INDEX"
FIRST_SLICE = (date(2026, 9, 1), date(2026, 11, 30))
STRIKES_EACH_SIDE = 15
MINUTE_SPAN_DAYS = 100
EXPIRY_SPAN_DAYS = 366
LOOK_BACK = timedelta(days=14)
LOOK_AHEAD = timedelta(days=35)
ONE_DAY = timedelta(days=1)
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
SIDES = ("CE", "PE")
STRIKE = re.compile(r"^(\d+(?:\.\d+)?)(CE|PE)$")
SYMBOL = re.compile(r"^(NSE|BSE):[A-Z0-9&_-]+(?:\.[0-9]+)?[A-Z]*$")

Window = tuple[date, date]


def spot_windows(start: date, end: date) -> list[Window]:
    return windows(start - LOOK_BACK, end, MINUTE_SPAN_DAYS)


def vix_windows(start: date, end: date) -> list[Window]:
    return windows(start, end, MINUTE_SPAN_DAYS)


def expiry_windows(start: date, end: date) -> list[Window]:
    return windows(start - LOOK_BACK, end + LOOK_AHEAD, EXPIRY_SPAN_DAYS)


def weekly_code(day: date) -> str:
    return f"{day:%y}{WEEKLY_MONTHS[day.month - 1]}{day:%d}"


def monthly_code(day: date) -> str:
    return f"{day:%y}{MONTHS[day.month - 1]}"


def future_symbol(underlying: Underlying, month: date) -> str:
    return f"{underlying.exchange}:{underlying.root}{monthly_code(month)}FUT"


def is_symbol(symbol: str) -> bool:
    return bool(SYMBOL.fullmatch(symbol))


def option_parts(
    symbol: str, underlying: Underlying, expiry: date
) -> tuple[Decimal, str] | None:
    head = f"{underlying.exchange}:{underlying.root}"
    if not symbol.startswith(head):
        return None
    rest = symbol[len(head) :]
    for code in (weekly_code(expiry), monthly_code(expiry)):
        found = STRIKE.fullmatch(rest[len(code) :]) if rest.startswith(code) else None
        if found:
            return Decimal(found.group(1)), found.group(2)
    return None


def pick_contracts(
    options: list[str],
    underlying: Underlying,
    expiry: date,
    reference: Decimal,
    width: int,
) -> list[str]:
    listed: dict[Decimal, dict[str, str]] = {}
    for symbol in options:
        parts = option_parts(symbol, underlying, expiry) if is_symbol(symbol) else None
        if parts:
            strike, side = parts
            listed[strike] = {**listed.get(strike, {}), side: symbol}
    strikes = sorted(listed)
    if not strikes:
        return []
    atm = min(
        range(len(strikes)), key=lambda i: (abs(strikes[i] - reference), strikes[i])
    )
    chosen = strikes[max(0, atm - width) : atm + width + 1]
    return [listed[s][side] for s in chosen for side in SIDES if side in listed[s]]


def option_windows(
    expiries: list[date], start: date, end: date
) -> list[tuple[date, Window]]:
    ordered = sorted(set(expiries))
    found = []
    for previous, expiry in zip([None, *ordered[:-1]], ordered, strict=True):
        first = max(previous or start, start)
        last = min(expiry, end)
        if expiry >= start and first <= last:
            found.append((expiry, (first, last)))
    return found


def future_windows(
    expiries: list[date], start: date, end: date
) -> list[tuple[date, Window]]:
    ordered = sorted(set(expiries))
    found = []
    for previous, expiry in zip([None, *ordered[:-1]], ordered, strict=True):
        first = max(previous + ONE_DAY if previous else start, start)
        last = min(expiry, end)
        if expiry >= start and first <= last:
            found.append((expiry, (first, last)))
    return found


def next_month(day: date) -> date:
    return date(day.year + day.month // 12, day.month % 12 + 1, 1)


def active_future(
    underlying: Underlying, expiries: list[date], start: date, end: date
) -> tuple[str, Window] | None:
    if not expiries:
        return None
    last_expired = max(expiries)
    if last_expired >= end:
        return None
    first = max(last_expired + ONE_DAY, start)
    return future_symbol(underlying, next_month(last_expired)), (first, end)


@dataclass(frozen=True)
class Estimate:
    underlying: str
    start: date
    end: date
    spot: int
    expiry_lists: int
    expiries: int
    contract_lists: int
    options: int
    futures: int

    @property
    def total(self) -> int:
        parts = (self.spot, self.expiry_lists, self.contract_lists, self.options)
        return sum(parts) + self.futures


def estimate(underlying: Underlying, start: date, end: date, width: int) -> Estimate:
    every = days(start, end)
    expiries = len({day.isocalendar()[:2] for day in every})
    months = len({(day.year, day.month) for day in every})
    return Estimate(
        underlying.name,
        start,
        end,
        spot=len(spot_windows(start, end)),
        expiry_lists=len(expiry_windows(start, end)),
        expiries=expiries,
        contract_lists=expiries,
        options=expiries * len(SIDES) * (2 * width + 1),
        futures=months,
    )


def minutes_at(requests: int, per_minute: int = PER_MINUTE) -> float:
    return requests / per_minute
