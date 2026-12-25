import json
import sys
from collections import Counter
from collections.abc import Iterator
from dataclasses import dataclass
from datetime import date
from functools import cache
from pathlib import Path

from tools.fyers.answers import FyersError, contract_lists, expiry_lists
from tools.fyers.coverage import (
    Stops,
    asks_again,
    key_asked_again,
    record_paths,
    stops_in,
    walked_on,
)
from tools.fyers.greeks import REFUSED
from tools.fyers.ist import ist_day
from tools.fyers.listed import CONTRACTS, CONTRACTS_AGAIN
from tools.fyers.rawstore import relative

FINEST = "1MIN"
REFERENCE_GAPS = "1MIN/NSE:NIFTY50-INDEX"
OPTION_ENDINGS = ("CE", "PE")


@dataclass(frozen=True, slots=True)
class Window:
    first: int
    last: int


@dataclass(frozen=True, slots=True)
class Refusal:
    endpoint: str
    place: str
    window: Window


@dataclass(frozen=True, slots=True)
class Series:
    place: str
    kept: tuple[Window, ...] = ()

    @property
    def owner(self) -> str:
        return self.place.split("/", 1)[0]


@cache
def window_of(span: str) -> Window | None:
    try:
        start, end = (int(part) for part in span.split("-"))
    except ValueError:
        return None
    return Window(ist_day(start).toordinal(), ist_day(end).toordinal())


def covers(kept: tuple[Window, ...], window: Window) -> bool:
    return any(w.first <= window.first and window.last <= w.last for w in kept)


def joined(kept: tuple[Window, ...], window: Window) -> tuple[Window, ...]:
    first, last, apart = window.first, window.last, []
    for held in kept:
        if held.last + 1 < first or held.first > last + 1:
            apart.append(held)
        else:
            first, last = min(first, held.first), max(last, held.last)
    same = (first, last) == (window.first, window.last)
    apart.append(window if same else Window(first, last))
    return tuple(sorted(apart, key=lambda w: w.first))


def entry_of(line: bytes) -> dict | None:
    try:
        entry = json.loads(line)
    except ValueError:
        return None
    if isinstance(entry, dict) and isinstance(entry.get("key"), str):
        return entry
    return None


class Tail:
    def __init__(self, path: Path) -> None:
        self.path = path
        self.offset = 0

    def new(self) -> Iterator[dict]:
        try:
            log = self.path.open("rb")
        except FileNotFoundError:
            return
        with log:
            log.seek(self.offset)
            for line in log:
                if not line.endswith(b"\n"):
                    return
                self.offset += len(line)
                entry = entry_of(line)
                if entry is not None:
                    yield entry


class Index:
    def __init__(self, out: Path) -> None:
        self.out = out
        state = out / "_state"
        self.logs = {
            name: Tail(state / f"{name}.jsonl")
            for name in ("checkpoints", "errors", "gaps")
        }
        self.series: dict[str, Series] = {}
        self.refusals: dict[str, dict[Refusal, None]] = {}
        self.done: dict[str, Counter[Window]] = {}
        self.expiry_files: dict[str, dict[str, str]] = {}
        self.contract_counts: dict[tuple[str, str], int] = {}
        self.contract_files: dict[tuple[str, str], str] = {}
        self.distinct: dict[tuple[str, str], int] = {}
        self.places: dict[str, set[str]] = {}
        self.refused_lists: set[str] = set()
        self.kept_lists: set[str] = set()
        self.spot_done: Counter[str] = Counter()
        self.underlying_done: Counter[str] = Counter()
        self.coarser_done: Counter[tuple[str, str]] = Counter()
        self.coarser_refused: set[str] = set()
        self.recorded: dict[Path, tuple[tuple[int, int], Stops | None]] = {}
        self.coarser_windows: Counter[Window] = Counter()
        self.gaps: dict[str, Counter[int]] = {}
        self.option_gaps: dict[str, Counter[int]] = {}
        self.no_session: frozenset[int] = frozenset()
        self.newest_spot_day = 0
        self.ended: set[str] = set()
        self.expiries: dict[str, tuple[date, ...] | None] = {}

    def refresh(self) -> None:
        for entry in self.logs["checkpoints"].new():
            self.keep(entry)
        for entry in self.logs["errors"].new():
            self.refuse(entry["key"])
        for entry in self.logs["gaps"].new():
            self.gap(entry)

    def keep(self, entry: dict) -> None:
        if entry.get("s") == REFUSED:
            return
        key = entry["key"]
        parts = key.split("/")
        if len(parts) == 4 and parts[0] == "lists":
            self.keep_list(parts, key, entry)
            return
        if len(parts) not in (4, 6):
            return
        window = window_of(parts[-1])
        if window is None:
            return
        symbol, place = parts[-2], "/".join(parts[2:-2])
        if parts[0] != FINEST:
            owner = f"{place.split('/')[0]}/" if place else symbol
            self.coarser_done[(owner, parts[0])] += 1
            self.coarser_windows[window] += 1
            return
        candles = int(entry.get("candles") or 0)
        held = self.held(place, symbol)
        if not covers(held.kept, window):
            self.series[symbol] = Series(held.place, joined(held.kept, window))
        if not candles:
            self.ended.add(symbol)
        owner = f"{held.owner}/" if held.place else symbol
        self.done.setdefault(owner, Counter())[window] += 1
        if place:
            self.underlying_done[held.owner] += 1
        else:
            self.spot_done[symbol] += 1
            if parts[1] == "history":
                self.newest_spot_day = max(self.newest_spot_day, window.last)

    def keep_list(self, parts: list[str], key: str, entry: dict) -> None:
        self.kept_lists.add(key)
        self.underlying_done[parts[2]] += 1
        if parts[1] == "expiries":
            self.expiry_files.setdefault(parts[2], {})[key] = str(entry.get("file", ""))
        elif parts[1] in (CONTRACTS, CONTRACTS_AGAIN):
            place, count = (parts[2], parts[3]), int(entry.get("candles") or 0)
            if parts[1] == CONTRACTS or count > self.contract_counts.get(place, 0):
                self.contract_counts[place] = count
                self.contract_files[place] = str(entry.get("file", ""))
                self.distinct.pop(place, None)

    def held(self, place: str, symbol: str) -> Series:
        if place:
            self.places.setdefault(place, set()).add(symbol)
        found = self.series.get(symbol)
        if found is None:
            found = self.series[symbol] = Series(sys.intern(place))
        return found

    def distinct_contracts(self, underlying: str, expiry: str, read) -> int:
        key = (underlying, expiry)
        if key not in self.distinct:
            try:
                body = json.loads(read(self.out / "_raw" / self.contract_files[key]))
                options, futures = contract_lists(body)
            except (OSError, ValueError, KeyError, FyersError):
                return self.contract_counts[key]
            self.distinct[key] = len({*options, *futures})
        return self.distinct[key]

    def refuse(self, key: str) -> None:
        parts = key.split("/")
        if parts[0] == "lists":
            self.refused_lists.add(key)
            return
        window = window_of(parts[-1]) if len(parts) in (4, 6) else None
        if window is None:
            return
        if parts[0] != FINEST:
            self.coarser_refused.add(key)
            return
        place, symbol = "/".join(parts[2:-2]), parts[-2]
        self.held(place, symbol)
        self.refusals.setdefault(symbol, {})[Refusal(parts[1], place, window)] = None

    def failing(self, symbol: str, day: date) -> tuple[Window, ...]:
        refused = self.refusals.get(symbol)
        if not refused:
            return ()
        stops = cache(self.stops)
        asked = [
            r.window
            for r in refused
            if asks_again(
                stops(r.place, symbol), FINEST, r.endpoint, walked_on(r.place, day)
            )
        ]
        return tuple(dict.fromkeys(asked))

    def coarser_failing(self, day: date) -> list[str]:
        stops = cache(self.stops)
        return [key for key in self.coarser_refused if key_asked_again(key, day, stops)]

    def stops(self, place: str, symbol: str) -> Stops | None:
        for path in record_paths(self.out / "_coverage", place, symbol):
            try:
                found = path.stat()
            except OSError:
                continue
            stamp = (found.st_mtime_ns, found.st_size)
            held = self.recorded.get(path)
            if held is None or held[0] != stamp:
                held = (stamp, stops_in(path))
                self.recorded[path] = held
            return held[1]
        return None

    def gap(self, entry: dict) -> None:
        if entry["key"] == REFERENCE_GAPS and "weekdays_without_candles" in entry:
            self.no_session = frozenset(
                date.fromisoformat(d).toordinal()
                for d in entry["weekdays_without_candles"]
            )
        symbol = str(entry.get("symbol", ""))
        held = self.series.get(symbol)
        owner = f"{held.owner}/" if held is not None and held.place else symbol
        days = {*entry.get("missing_days", []), *entry.get("missing", {})}
        table = self.option_gaps if symbol.endswith(OPTION_ENDINGS) else self.gaps
        counter = table.setdefault(owner, Counter())
        for day in days:
            counter[date.fromisoformat(day).toordinal()] += 1

    def has_ended(self, symbol: str, series: Series, kinds: tuple[str, ...]) -> bool:
        if symbol in self.ended:
            return True
        for kind in kinds:
            where = "/".join(p for p in (kind, series.place, symbol) if p)
            if (self.out / "_coverage" / relative(where, ".json")).is_file():
                self.ended.add(symbol)
                return True
        return False

    def expiries_in(self, key: str, read) -> tuple[date, ...] | None:
        if key not in self.expiries:
            try:
                body = json.loads(read(self.out / "_raw" / self.file_of(key)))
                options, futures = expiry_lists(body)
                self.expiries[key] = tuple(sorted({*options, *futures}))
            except (OSError, ValueError, FyersError):
                return None
        return self.expiries[key]

    def file_of(self, key: str) -> str:
        return self.expiry_files[key.split("/")[2]][key]
