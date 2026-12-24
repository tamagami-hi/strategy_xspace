from bisect import bisect_left
from datetime import date, timedelta
from pathlib import Path

from tools.fyers.candles import read_header, records
from tools.fyers.commodities import LISTED_FROM
from tools.fyers.fnorecords import Answer, Part, parts_in, record_path
from tools.fyers.ist import ist_day
from tools.fyers.kept import Kept
from tools.fyers.ladder import Step
from tools.fyers.rawstore import Codec, relative
from tools.fyers.universe import EXPIRED_FROM, exchange_of

ONE_DAY = timedelta(days=1)
SERVED_FROM = {**EXPIRED_FROM, "MCX": LISTED_FROM}


def served_from(item: Kept) -> date:
    return max(ist_day(item.start), SERVED_FROM[exchange_of(item.underlying)])


class Tree:
    def __init__(self, roots: list[Path], codec: Codec) -> None:
        self.roots, self.codec = roots, codec
        self.end = f".bin{codec.suffix}"
        self.held: dict[str, list[str]] = {}
        self.listed: dict[Path, frozenset[str]] = {}

    def names(self, folder: str) -> list[str]:
        if folder not in self.held:
            place = relative(folder, "")
            found = {
                path.name.removesuffix(self.end)
                for root in self.roots
                for path in (root / place).glob(f"*{self.end}")
            }
            self.held[folder] = sorted(found)
        return self.held[folder]

    def between(self, step: Step, place: str, first: date, last: date) -> list[str]:
        folder = f"{step.name}/{place}"
        years = range(first.year, last.year + 1)
        if step.unit != "minute":
            held = self.names(folder)
            return [f"{folder}/{y}" for y in years if f"{y}" in held]
        found = []
        for year in years:
            days = self.names(f"{folder}/{year}")
            low = bisect_left(days, f"{first}")
            high = bisect_left(days, f"{last + ONE_DAY}")
            found += [f"{folder}/{year}/{day}" for day in days[low:high]]
        return found

    def lists(self, file: str, symbol: str) -> bool:
        for root in self.roots:
            path = root / relative(file, self.end)
            if path not in self.listed:
                self.listed[path] = self.symbols(path)
            if symbol in self.listed[path]:
                return True
        return False

    def symbols(self, path: Path) -> frozenset[str]:
        if not path.is_file():
            return frozenset()
        payloads = records(self.codec.decompress(path.read_bytes()))
        listed = read_header(payloads[0]).instruments if payloads else ()
        return frozenset(item.symbol for item in listed)


class FnoRecords:
    def __init__(self, roots: list[Path]) -> None:
        self.roots = roots
        self.held: dict[tuple[str, str, int], list[Part]] = {}

    def parts(self, exchange: str, folder: str, year: int) -> list[Part]:
        unit = (exchange, folder, year)
        if unit not in self.held:
            paths = [record_path(root, *unit) for root in self.roots]
            found = [part for path in paths for part in parts_in(path)]
            self.held[unit] = sorted(found, key=lambda part: part.span.first)
        return self.held[unit]

    def holds(self, exchange: str, folder: str, answer: Answer) -> bool:
        first, last = served_from(answer.item), ist_day(answer.item.end)
        for year in range(first.year, last.year + 1):
            for part in self.parts(exchange, folder, year):
                if part.log_to > answer.place and part.span.first <= first:
                    first = max(first, part.span.last + ONE_DAY)
        return first > last

    def unread(self, exchange: str, folder: str, answer: Answer) -> bool:
        years = range(
            ist_day(answer.item.start).year, ist_day(answer.item.end).year + 1
        )
        return any(
            answer.item.key in part.unread
            for year in years
            for part in self.parts(exchange, folder, year)
        )

    def older(self) -> dict[str, str]:
        return {
            f"{exchange}/{folder} {day}": why
            for (exchange, folder, _), parts in sorted(self.held.items())
            for part in parts
            for day, why in part.older.items()
        }
