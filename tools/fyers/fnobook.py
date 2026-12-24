from collections.abc import Callable, Iterable
from dataclasses import dataclass
from datetime import date

from tools.fyers.candles import CandleError, Instrument
from tools.fyers.chain import is_future, listed_expiries
from tools.fyers.fnorecords import Answer, Range
from tools.fyers.ist import ist_day
from tools.fyers.kept import KeptPlaces, kept_of
from tools.fyers.names import folder_name, option_parts, underlying_name
from tools.fyers.rolls import Listed, listed_once, own_since
from tools.fyers.universe import exchange_of


@dataclass(frozen=True)
class Place:
    underlying: str
    exchange: str
    name: str
    folder: str

    def key(self, segment: str, year: int) -> str:
        return f"{segment}/{self.exchange}/{self.folder}/{year}"


@dataclass(frozen=True)
class Copied:
    symbol: str
    first: date
    since: date


@dataclass(frozen=True)
class Book:
    place: Place
    answers: list[Answer]
    since: dict[str, date]
    listed: dict[str, Listed]
    copied: tuple[Copied, ...]

    def years(self, window: Range) -> list[int]:
        asked = [a.item for a in self.answers if window.meets(a.item)]
        spans = {(ist_day(k.start).year, ist_day(k.end).year) for k in asked}
        found = {year for first, last in spans for year in range(first, last + 1)}
        return [y for y in sorted(found) if window.first.year <= y <= window.last.year]

    def own_in(self, span: Range) -> list[Answer]:
        def begins(answer: Answer) -> date:
            return self.since.get(answer.item.key, date.min)

        return [
            a
            for a in self.answers
            if span.meets(a.item) and begins(a) <= min(span.last, ist_day(a.item.end))
        ]

    def left_out_on(self, day: date) -> frozenset[str]:
        return frozenset(c.symbol for c in self.copied if c.first <= day < c.since)

    def expiries(self, traded: dict[str, int]) -> dict[str, date]:
        twice = {s: listed for s, listed in self.listed.items() if len(listed) > 1}
        last = {symbol: traded[symbol] for symbol in twice if symbol in traded}
        return listed_once(twice, last)

    def instrument(self, symbol: str, expiry: date | None) -> Instrument:
        listed = self.listed[symbol]
        named = f"{expiry or listed[0]}"
        if symbol.endswith("FUT"):
            return Instrument(symbol, "future", named, 0, "")
        tried = (option_parts(symbol, self.place.name, e) for e in listed)
        parts = next(filter(None, tried), None)
        if parts is None:
            return Instrument(symbol, "option", named, 0, "")
        return Instrument(symbol, "option", named, int(parts[0] * 100), parts[1])


def places_of(underlyings: Iterable[str], known: dict[str, str]) -> list[Place]:
    held: dict[tuple[str, str], str] = {}
    found = []
    for underlying in sorted(underlyings):
        name = underlying_name(known, underlying)
        place = Place(underlying, exchange_of(underlying), name, folder_name(name))
        other = held.setdefault((place.exchange, place.folder), underlying)
        if other != underlying:
            raise CandleError(
                f"{place.exchange}/{place.folder} would hold both {other} and "
                f"{underlying}; no day file is written"
            )
        found.append(place)
    return found


def book_of(places: KeptPlaces, place: Place, say: Callable[[str], None]) -> Book:
    done = places.raw.done
    answers, listed = [], {}
    _, rolls = listed_expiries(places.raw, place.underlying, say)
    for _, entry in done.at(places.places[place.underlying]):
        item = kept_of(entry, places.step)
        if item is None or item.expiry is None:
            continue
        if is_future(item):
            rolls.add(item.expiry)
        if entry.get("candles", 0) > 0:
            at = done.place_of(item.key)
            answers.append(Answer(item, at, entry["file"], entry["candles"]))
            listed.setdefault(item.symbol, set()).add(item.expiry)
    since = own_since((a.item for a in answers), rolls)
    copied = tuple(
        Copied(a.item.symbol, ist_day(a.item.start), since[a.item.key])
        for a in answers
        if a.item.key in since
    )
    names = {symbol: tuple(sorted(days)) for symbol, days in listed.items()}
    return Book(place, answers, since, names, copied)
