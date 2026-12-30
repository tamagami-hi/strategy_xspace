from bisect import bisect_left
from collections import Counter
from collections.abc import Callable, Iterable, Sequence
from dataclasses import dataclass, replace
from datetime import date
from functools import lru_cache
from itertools import pairwise

from tools.fyers.answers import ApiError
from tools.fyers.ist import day_end, day_start, days
from tools.fyers.kept import Kept, is_option, readable_rows
from tools.fyers.listed import kept_contracts
from tools.fyers.masters import Listing
from tools.fyers.names import month_of
from tools.fyers.rawstore import Raw
from tools.fyers.sources import masters_kept

FNO_MASTERS = ("NSE_FO", "BSE_FO")
Say = Callable[[str], None]
Window = tuple[date, date]


@dataclass(frozen=True)
class Named:
    symbols: dict[str, date]
    months: dict[str, date]

    def expiry(self, symbol: str) -> date | None:
        return self.months.get(month_of(symbol)) or self.symbols.get(symbol)

    def placed(self, item: Kept) -> Kept:
        own = None if item.expiry is None else self.expiry(item.symbol)
        return item if own in (None, item.expiry) else replace(item, expiry=own)


def months_in(listings: Iterable[Listing]) -> dict[str, date]:
    found: dict[str, set[date]] = {}
    for item in listings:
        month = month_of(item.symbol)
        if month is not None and item.expiry is not None:
            found.setdefault(month, set()).add(item.expiry)
    return {month: days.pop() for month, days in found.items() if len(days) == 1}


@lru_cache(maxsize=1)
def named_in(raw: Raw) -> Named:
    symbols: dict[str, date] = {}
    months: dict[str, date] = {}
    for master in masters_kept(raw, FNO_MASTERS):
        symbols |= {k.symbol: k.expiry for k in master.listings if k.expiry is not None}
        months |= months_in(master.listings)
    return Named(symbols, months)


def placed(raw: Raw, kept: Iterable[Kept]) -> list[Kept]:
    named = named_in(raw)
    return [named.placed(item) for item in kept]


def listed_under(item: Kept) -> date:
    return date.fromisoformat(item.key.split("/")[3])


def is_moved(item: Kept) -> bool:
    return item.expiry is not None and f"/{item.expiry}/" not in item.key


def moved_text(item: Kept) -> str:
    return f" {item.expiry}" if is_moved(item) else ""


def names_listed(raw: Raw, underlying: str, expiry: date) -> set[str]:
    try:
        options, futures = kept_contracts(raw, underlying, expiry) or ([], [])
    except (ApiError, ValueError):
        return set()
    return {*options, *futures}


def emptied(
    raw: Raw, underlying: str, listed: Iterable[date], kept: list[Kept]
) -> dict[date, str]:
    left: dict[date, set[str]] = {day: set() for day in listed}
    for item in filter(is_moved, kept):
        left.setdefault(listed_under(item), set()).add(item.symbol)
    for own in {k.expiry for k in kept}:
        left.pop(own, None)
    named, found = named_in(raw), {}
    for day, symbols in left.items():
        names = symbols | names_listed(raw, underlying, day)
        own = {named.expiry(symbol) for symbol in names}
        if own and not own & {None, day}:
            others = " and ".join(f"{e}" for e in sorted(own))
            found[day] = f"the symbol masters name its contracts under {others}"
    return found


def traded_on(raw: Raw, options: Iterable[Kept], day: date, say: Say) -> bool:
    start, end = day_start(day), day_end(day)
    return any(
        start <= row[0] <= end
        for item in options
        if item.start <= end and item.end >= start and raw.candles(item.key) > 0
        for row in readable_rows(raw, item, say) or ()
    )


def week_of(day: date) -> tuple[int, int]:
    return day.isocalendar()[:2]


def replaced(
    raw: Raw, known: list[date], kept: list[Kept], window: Window, say: Say
) -> dict[date, str]:
    in_week = Counter(map(week_of, known))
    found = {}
    for day, following in pairwise(known):
        if in_week[week_of(day)] == 1 or not window[0] <= day <= window[1]:
            continue
        own, others = (
            [k for k in kept if is_option(k) and k.expiry == e]
            for e in (day, following)
        )
        if not own or traded_on(raw, own, day, say):
            continue
        if traded_on(raw, others, day, say):
            found[day] = (
                f"none of its options has a candle that day, those of {following} have"
            )
    return found


def first_from(expiries: Sequence[date], day: date) -> date | None:
    at = bisect_left(expiries, day)
    return expiries[at] if at < len(expiries) else None


@dataclass(frozen=True)
class Expiries:
    known: tuple[date, ...]
    gone: dict[date, str]

    def nearest(self, day: date) -> date | None:
        return first_from(self.known, day)

    def changes(self, window: Window) -> dict[date, tuple[date, date | None]]:
        every = sorted({*self.known, *self.gone})
        listed = {day: first_from(every, day) for day in days(*window)}
        return {
            day: (expiry, self.nearest(day))
            for day, expiry in listed.items()
            if expiry in self.gone
        }

    def lines(self, window: Window) -> list[str]:
        passed = sorted({expiry for expiry, _ in self.changes(window).values()})
        return [f"{day} is no expiry: {self.gone[day]}" for day in passed]


def expiries_of(
    raw: Raw,
    underlying: str,
    kept: list[Kept],
    listed: set[date],
    window: Window,
    say: Say,
) -> Expiries:
    gone = emptied(raw, underlying, listed, kept)
    known = sorted(listed - gone.keys())
    gone |= replaced(raw, known, kept, window, say)
    return Expiries(tuple(day for day in known if day not in gone), gone)
