from bisect import bisect_right
from collections.abc import Iterable, Mapping
from datetime import date, timedelta

from tools.fyers.chain import is_live_future
from tools.fyers.ist import ist_day
from tools.fyers.kept import Kept

ONE_DAY = timedelta(days=1)
Listed = tuple[date, ...]


def own_since(kept: Iterable[Kept], expiries: set[date]) -> dict[str, date]:
    rolls = sorted(expiries)
    newest: dict[str, int] = {}
    found = {}
    for item in filter(is_live_future, kept):
        asked = newest[item.symbol] = max(newest.get(item.symbol, 0), item.end)
        behind = bisect_right(rolls, ist_day(asked))
        if behind:
            found[item.key] = rolls[behind - 1] + ONE_DAY
    return found


def listed_once(
    names: Mapping[str, Listed], traded: Mapping[str, int]
) -> dict[str, date]:
    last: dict[Listed, date] = {}
    for symbol, stamp in traded.items():
        listed = names[symbol]
        last[listed] = max(last.get(listed, date.min), ist_day(stamp))
    return {
        symbol: next((e for e in listed if e >= last.get(listed, date.min)), listed[-1])
        for symbol, listed in names.items()
    }
