from collections.abc import Callable, Iterable
from datetime import date

from tools.fyers.ist import day_end, ist_day
from tools.fyers.kept import Kept, inside, is_option, readable_rows
from tools.fyers.names import month_of
from tools.fyers.rawstore import Raw


def name_of(symbol: str) -> str:
    return month_of(symbol) or symbol


def under_two_dates(
    raw: Raw, kept: Iterable[Kept]
) -> dict[str, dict[date, list[Kept]]]:
    found: dict[str, dict[date, list[Kept]]] = {}
    for item in filter(is_option, kept):
        dates = found.setdefault(name_of(item.symbol), {})
        dates.setdefault(item.expiry, []).append(item)
    held = {
        name: {
            day: traded
            for day, items in dates.items()
            if (traded := [k for k in items if raw.candles(k.key) > 0])
        }
        for name, dates in found.items()
        if len(dates) > 1
    }
    return {name: dates for name, dates in held.items() if len(dates) > 1}


def last_day(raw: Raw, items: list[Kept], latest: date) -> date | None:
    last = 0
    for item in sorted(items, key=lambda k: -k.end):
        if item.end <= last or last and ist_day(last) == latest:
            break
        rows = readable_rows(raw, item, lambda line: None) or ()
        last = max([last, *(row[0] for row in rows)])
    return ist_day(last) if last else None


def in_reach(kept: list[Kept], window: tuple[date, date]) -> list[Kept]:
    names = {name_of(k.symbol) for k in filter(is_option, inside(kept, *window))}
    return [k for k in filter(is_option, kept) if name_of(k.symbol) in names]


def last_traded(
    raw: Raw,
    kept: list[Kept],
    window: tuple[date, date],
    known: Callable[[str], bool],
) -> dict[str, date]:
    found = {}
    for name, dates in under_two_dates(raw, in_reach(kept, window)).items():
        items = [item for under in dates.values() for item in under]
        latest = max(dates)
        asked = max(item.end for item in items) >= day_end(latest)
        if not asked or known(items[0].symbol):
            continue
        last = last_day(raw, items, latest)
        if last is not None and min(dates) <= last <= latest:
            found[name] = min(day for day in dates if day >= last)
    return found
