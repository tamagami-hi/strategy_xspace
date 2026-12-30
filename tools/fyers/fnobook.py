from collections.abc import Callable, Iterable
from dataclasses import dataclass, replace
from datetime import date

from tools.fyers.candles import CandleError, Instrument
from tools.fyers.chain import listed_expiries
from tools.fyers.fnorecords import Answer, Range
from tools.fyers.ist import ist_day
from tools.fyers.kept import Kept, KeptPlaces, is_future, is_live_future, kept_of
from tools.fyers.moved import emptied, named_for
from tools.fyers.names import folder_name, option_parts, underlying_name
from tools.fyers.rolls import ONE_DAY, Listed, listed_once, own_since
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
class LeftOut:
    symbol: str
    first: date
    until: date


@dataclass(frozen=True)
class Book:
    place: Place
    answers: list[Answer]
    since: dict[str, date]
    listed: dict[str, Listed]
    left_out: tuple[LeftOut, ...]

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
        return frozenset(k.symbol for k in self.left_out if k.first <= day < k.until)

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


def left_out_of(items: list[Kept], since: dict[str, date]) -> tuple[LeftOut, ...]:
    live = {k.symbol for k in items if is_live_future(k)}
    copied = [(k, since[k.key]) for k in items if k.key in since]
    replaced = [
        (k, ist_day(k.end) + ONE_DAY)
        for k in items
        if k.symbol in live and not is_live_future(k)
    ]
    return tuple(
        LeftOut(k.symbol, ist_day(k.start), until) for k, until in copied + replaced
    )


def book_of(
    places: KeptPlaces, place: Place, window: Range, say: Callable[[str], None]
) -> Book:
    done = places.raw.done
    years = date(window.first.year, 1, 1), date(window.last.year, 12, 31)
    found = [
        Answer(item, done.place_of(item.key), entry["file"], entry.get("candles", 0))
        for _, entry in done.at(places.places[place.underlying])
        if (item := kept_of(entry, places.step)) is not None and item.expiry is not None
    ]
    named = named_for(places.raw, place.underlying, [a.item for a in found], years)
    every = [replace(a, item=named.placed(a.item)) for a in found]
    answers = [a for a in every if a.candles > 0]
    listed: dict[str, set[date]] = {}
    for answer in answers:
        listed.setdefault(answer.item.symbol, set()).add(answer.item.expiry)
    kept = [a.item for a in every]
    _, rolls = listed_expiries(places.raw, place.underlying, say)
    gone = emptied(places.raw, named, place.underlying, rolls, kept)
    rolls = (rolls - gone.keys()) | {k.expiry for k in filter(is_future, kept)}
    items = [a.item for a in answers]
    since = own_since(items, rolls)
    names = {symbol: tuple(sorted(days)) for symbol, days in listed.items()}
    return Book(place, answers, since, names, left_out_of(items, since))
