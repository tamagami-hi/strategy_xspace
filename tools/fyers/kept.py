import json
import math
from array import array
from collections.abc import Callable, Iterable, Iterator
from dataclasses import dataclass
from datetime import date
from pathlib import Path

from tools.fyers.answers import FIXED_COLUMNS, ApiError, columns, rows
from tools.fyers.candles import (
    FLAG_DELTA,
    FLAG_GAMMA,
    FLAG_IV,
    FLAG_OI,
    FLAG_PRESENT,
    FLAG_THETA,
    FLAG_VEGA,
    FLAG_VOLUME,
    CandleError,
    paise,
)
from tools.fyers.coverage import LIVE_ENDPOINTS
from tools.fyers.greeks import AGAIN, GREEK_NAMES, GREEKS, REFUSED
from tools.fyers.ist import day_end, day_start, ist_day
from tools.fyers.ladder import Step
from tools.fyers.rawstore import Raw

CONTRACT_ENDPOINTS = frozenset({"expired", GREEKS, AGAIN, "history-oi"})
GREEK_FLAGS = {
    "iv": FLAG_IV,
    "delta": FLAG_DELTA,
    "gamma": FLAG_GAMMA,
    "theta": FLAG_THETA,
    "vega": FLAG_VEGA,
}
ANY_GREEK = FLAG_IV | FLAG_DELTA | FLAG_GAMMA | FLAG_THETA | FLAG_VEGA


@dataclass(frozen=True)
class Kept:
    key: str
    endpoint: str
    underlying: str
    expiry: date | None
    symbol: str
    start: int
    end: int


def is_option(item: Kept) -> bool:
    return item.expiry is not None and not item.symbol.endswith("FUT")


def is_future(item: Kept) -> bool:
    return item.expiry is not None and item.symbol.endswith("FUT")


def is_live_future(item: Kept) -> bool:
    return is_future(item) and item.endpoint in LIVE_ENDPOINTS


def parse_key(key: str, step: Step) -> Kept | None:
    parts = key.split("/")
    if parts[0] != step.name or len(parts) < 4:
        return None
    endpoint = parts[1]
    try:
        start, end = (int(n) for n in parts[-1].split("-"))
        if endpoint in CONTRACT_ENDPOINTS and len(parts) == 6:
            return Kept(
                key,
                endpoint,
                parts[2],
                date.fromisoformat(parts[3]),
                parts[4],
                start,
                end,
            )
        if endpoint == "history" and len(parts) == 4:
            return Kept(key, endpoint, "", None, parts[2], start, end)
    except ValueError:
        return None
    return None


def kept_of(entry: dict, step: Step) -> Kept | None:
    return None if entry.get("s") == REFUSED else parse_key(entry["key"], step)


def kept_items(raw: Raw, step: Step) -> Iterator[Kept]:
    return (k for e in raw.entries() if (k := kept_of(e, step)) is not None)


def kept_index(raw: Raw, step: Step) -> list[Kept]:
    return list(kept_items(raw, step))


class KeptPlaces:
    def __init__(self, raw: Raw, step: Step) -> None:
        self.raw, self.step = raw, step
        self.places: dict[str, array] = {}
        self.spots: set[str] = set()
        self.underlyings: set[str] = set()
        for place, entry in raw.done.placed():
            item = kept_of(entry, step)
            if item is not None:
                owner = item.underlying or item.symbol
                self.places.setdefault(owner, array("q")).append(place)
                if item.endpoint == "history":
                    self.spots.add(item.symbol)
                if item.underlying:
                    self.underlyings.add(item.underlying)

    def owned(self, owners: Iterable[str]) -> Iterator[tuple[int, Kept]]:
        found = sorted(p for owner in owners for p in self.places.get(owner, ()))
        for place, entry in self.raw.done.at(found):
            yield place, kept_of(entry, self.step)


def inside(kept: list[Kept], first: date, last: date) -> list[Kept]:
    return [k for k in kept if k.start <= day_end(last) and k.end >= day_start(first)]


def window_of(item: Kept) -> tuple[str, int, int]:
    return item.symbol, item.start, item.end


def preferred(kept: list[Kept], holds: Callable[[Kept], bool]) -> list[Kept]:
    answered = {window_of(k) for k in kept if k.endpoint == GREEKS}
    again = {window_of(k) for k in kept if k.endpoint == AGAIN and holds(k)}

    def chosen(item: Kept) -> bool:
        window = window_of(item)
        if item.endpoint == AGAIN or window in again:
            return item.endpoint == AGAIN and window in again
        return item.endpoint != "expired" or window not in answered

    return [k for k in kept if chosen(k)]


def measure(value: object) -> float | None:
    if type(value) is float:
        return value if math.isfinite(value) else None
    if isinstance(value, bool) or not isinstance(value, int | float):
        return None
    return float(value) if math.isfinite(value) else None


def count(value: object) -> int | None:
    if isinstance(value, bool) or not isinstance(value, int | float):
        return None
    return int(value) if value >= 0 and value == int(value) else None


def candle_rows(body: dict, until: int | None = None) -> list[list]:
    named = columns(body)
    missing = [name for name in FIXED_COLUMNS if name not in named]
    if missing:
        raise ApiError(None, f"the answer's columns lack {', '.join(missing)}")
    at = {name: named.index(name) for name in FIXED_COLUMNS}
    oi = named.index("open_interest") if "open_interest" in named else len(named)
    greek_at = {GREEK_NAMES[n]: i for i, n in enumerate(named) if n in GREEK_NAMES}
    greek_places = [(greek_at.get(name), flag) for name, flag in GREEK_FLAGS.items()]
    found = []
    for row in rows(body):
        if until is not None and row[at["timestamp"]] > until:
            continue
        try:
            prices = [paise(row[at[name]]) for name in ("open", "high", "low", "close")]
        except CandleError:
            continue
        volume = count(row[at["volume"]])
        interest = count(row[oi]) if len(row) > oi else None
        flags = FLAG_PRESENT | (FLAG_VOLUME if volume is not None else 0)
        flags |= FLAG_OI if interest is not None else 0
        greeks = []
        for place, flag in greek_places:
            value = None if place is None else measure(row[place])
            flags |= flag if value is not None else 0
            greeks.append(value or 0.0)
        stamp = row[at["timestamp"]]
        found.append([stamp, flags, *prices, volume or 0, interest or 0, *greeks])
    return found


def readable_rows(
    raw: Raw, item: Kept, say: Callable[[str], None], until: int | None = None
) -> list[list] | None:
    text = raw.text(item.key)
    if text is None:
        return None
    try:
        return candle_rows(json.loads(text), until)
    except (ApiError, ValueError) as error:
        say(f"refused {item.key}: {error}; its candles are not written")
        return None


def greek_rows(raw: Raw, item: Kept, say: Callable[[str], None]) -> int | None:
    found = readable_rows(raw, item, say)
    return None if found is None else sum(1 for row in found if row[1] & ANY_GREEK)


def greeks_held(raw: Raw, say: Callable[[str], None]) -> Callable[[Kept], bool]:
    return lambda item: (greek_rows(raw, item, say) or 0) > 0


@dataclass(frozen=True)
class Seen:
    item: Kept
    first: int


def every_row(item: Kept, day: date) -> bool:
    return True


def to_its_end(item: Kept) -> int | None:
    return None


def spill(
    raw: Raw,
    kept: list[Kept],
    window: tuple[date, date],
    folder: Path,
    say: Callable[[str], None],
    wanted: Callable[[Kept, date], bool] = every_row,
    until: Callable[[Kept], int | None] = to_its_end,
) -> dict[str, Seen]:
    first, last = window
    seen: dict[str, Seen] = {}
    for item in kept:
        found = readable_rows(raw, item, say, until(item))
        if not found:
            continue
        by_day: dict[date, list] = {}
        for candle in found:
            day = ist_day(candle[0])
            if first <= day <= last and wanted(item, day):
                by_day.setdefault(day, []).append([item.symbol, *candle])
        earliest = min(candle[0] for candle in found)
        prior = seen.get(item.symbol)
        holder = item if by_day or prior is None else prior.item
        start = earliest if prior is None else min(prior.first, earliest)
        seen[item.symbol] = Seen(holder, start)
        for day, lines in by_day.items():
            path = folder / f"{day}.jsonl"
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("a") as handle:
                handle.write("".join(json.dumps(line) + "\n" for line in lines))
    return seen
