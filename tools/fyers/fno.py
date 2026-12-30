import json
import time
from collections.abc import Callable
from dataclasses import dataclass, field, replace
from datetime import date
from itertools import groupby
from pathlib import Path

from tools.fyers.answers import ApiError
from tools.fyers.candles import CandleError, CandleHeader, Instrument
from tools.fyers.chain import FUTURES
from tools.fyers.columns import Columns, columns_of
from tools.fyers.daycells import HOLD_BYTES, DayCells, Piece
from tools.fyers.dayfile import SOURCE, write_bytes
from tools.fyers.fnobook import Book, Place, book_of
from tools.fyers.fnorecords import (
    Answer,
    Part,
    Range,
    digest_of,
    keep_part,
    parts_in,
    record_path,
    without,
)
from tools.fyers.ist import ist_day
from tools.fyers.kept import ANY_GREEK, KeptPlaces, is_live_future, preferred
from tools.fyers.ladder import STEPS
from tools.fyers.ownfiles import OwnFiles
from tools.fyers.rawstore import Codec, Raw, relative
from tools.fyers.widefile import Grid, grid_of, lost_from, opened, wide_body

FNO = "FNO"
COMMODITIES = "MCX"
MINUTE = STEPS[0]


@dataclass(frozen=True)
class Work:
    raw: Raw
    out: Path
    into: Path
    files: OwnFiles
    say: Callable[[str], None]
    hold_bytes: int

    @property
    def codec(self) -> Codec:
        return self.files.codec

    def file(self, place: Place, segment: str, day: date) -> Path:
        key = f"{MINUTE.name}/{place.key(segment, day.year)}/{day}"
        return Path(relative(key, f".bin{self.codec.suffix}"))

    def spill_folder(self, place: Place, span: Range) -> Path:
        key = f"{MINUTE.name}/{place.key(FNO, span.first.year)}/{span.first}"
        return self.into / "_state" / "spill" / relative(key, "")


@dataclass
class Tally:
    days: list[date] = field(default_factory=list)
    futures: list[date] = field(default_factory=list)
    older: dict[date, str] = field(default_factory=dict)
    unread: list[str] = field(default_factory=list)
    written: int = 0
    answers: int = 0
    candles: int = 0


@dataclass(frozen=True)
class Outcome:
    written: int
    kept: int


def read_answer(work: Work, tally: Tally, answer: Answer) -> Columns | None:
    key = answer.item.key
    try:
        data = work.raw.data(answer.file)
        if data is not None:
            return columns_of(json.loads(data))
        work.say(f"missing {key}: its file is not in _raw; no candle of it is written")
    except (ApiError, ValueError) as error:
        work.say(f"refused {key}: {error}; its candles are not written")
    tally.unread.append(key)
    return None


def has_greeks(columns: Columns | None) -> bool:
    return columns is not None and any(f & ANY_GREEK for f in set(columns.cells[0]))


def lost_from_older(
    work: Work, packed: bytes, body: bytes, header: CandleHeader, grid: Grid, book: Book
) -> tuple[bool, str | None]:
    left_out = book.left_out_on(date.fromisoformat(header.period))
    try:
        held = work.codec.decompress(packed)
        if held == body:
            return True, None
        lost = lost_from(opened(held), header, grid, left_out)
    except (CandleError, ValueError) as error:
        return False, f"it cannot be read: {error}"
    return False, lost and f"the new one lacks {lost}"


def settle(
    work: Work, book: Book, file: Path, header: CandleHeader, pieces: list[Piece]
) -> tuple[int, str | None]:
    grid = grid_of(len(header.instruments), pieces)
    body, path = wide_body(header, grid), work.into / file
    there = [p for p in dict.fromkeys((path, work.out / file)) if p.is_file()]
    why = next(filter(None, map(work.files.why_left, there)), None)
    if why is not None:
        return 0, why
    older = next(iter(there), None)
    if older is not None:
        packed = older.read_bytes()
        same, why = lost_from_older(work, packed, body, header, grid, book)
        if same or why is not None:
            if older != path:
                write_bytes(path, packed)
            return 0, why
    write_bytes(path, work.codec.compress(body))
    return 1, None


def write_file(
    work: Work,
    book: Book,
    segment: str,
    day: date,
    listed: list[tuple[int, Instrument]],
    pieces: list[Piece],
) -> tuple[int, str | None]:
    place = book.place
    row = {index: n for n, (index, _) in enumerate(listed)}
    header = CandleHeader(
        MINUTE.name,
        f"{day}",
        segment,
        place.exchange,
        place.name,
        SOURCE,
        tuple(item for _, item in listed),
    )
    mine = [replace(p, symbol=row[p.symbol]) for p in pieces if p.symbol in row]
    return settle(work, book, work.file(place, segment, day), header, mine)


def write_day(
    work: Work,
    book: Book,
    tally: Tally,
    day: date,
    pieces: list[Piece],
    symbols: list[str],
    traded: dict[str, int],
) -> None:
    expiries = book.expiries(traded)
    held = sorted((symbols[index], index) for index in {p.symbol for p in pieces})
    listed = [(n, book.instrument(s, expiries.get(s))) for s, n in held]
    written, why = write_file(work, book, FNO, day, listed, pieces)
    tally.written += written
    tally.days.append(day)
    if why is not None:
        tally.older[day] = why
    futures = [(n, item) for n, item in listed if item.kind == "future"]
    if book.place.exchange == COMMODITIES and futures:
        futures.sort(key=lambda held: (held[1].expiry, held[1].symbol))
        written, why = write_file(work, book, FUTURES, day, futures, pieces)
        tally.written += written
        tally.futures.append(day)
        if why is not None:
            tally.older.setdefault(day, f"{FUTURES}: {why}")


def from_one_route(pieces: list[Piece], live: frozenset[int]) -> list[Piece]:
    told = {piece.symbol for piece in pieces if piece.order not in live}
    return [p for p in pieces if p.order not in live or p.symbol not in told]


def write_days(work: Work, book: Book, span: Range, tally: Tally) -> None:
    answers = book.own_in(span)
    by_key = {a.item.key: a for a in answers}
    order = {key: n for n, key in enumerate(by_key)}
    live = frozenset(n for n, a in enumerate(answers) if is_live_future(a.item))
    again: dict[str, Columns | None] = {}

    def holds(item) -> bool:
        again[item.key] = read_answer(work, tally, by_key[item.key])
        return has_greeks(again[item.key])

    def last_day(answer: Answer) -> date:
        return ist_day(answer.item.end)

    chosen = [by_key[k.key] for k in preferred([a.item for a in answers], holds)]
    index: dict[str, int] = {}
    traded: dict[str, int] = {}
    cells = DayCells(work.spill_folder(book.place, span), work.hold_bytes)

    def write_after(end: date) -> None:
        for day in [day for day in reversed(cells.days()) if day > end]:
            pieces = from_one_route(cells.take(day), live)
            write_day(work, book, tally, day, pieces, list(index), traded)

    newest_first = sorted(chosen, key=last_day, reverse=True)
    for end, batch in groupby(newest_first, key=last_day):
        write_after(end)
        for answer in batch:
            key, symbol = answer.item.key, answer.item.symbol
            kept = again.pop(key) if key in again else read_answer(work, tally, answer)
            if kept is None or not kept.stamps:
                continue
            row = index.setdefault(symbol, len(index))
            traded[symbol] = max(traded.get(symbol, 0), kept.stamps[-1])
            first = max(span.first, book.since.get(key, span.first))
            tally.candles += cells.add(row, order[key], kept, first, span.last)
            tally.answers += 1
    write_after(date.min)
    cells.close()


def days_beyond(work: Work, place: Place, span: Range, written: list[date]) -> list:
    folder = work.file(place, FNO, span.first).parent
    end = f".bin{work.codec.suffix}"
    names = {
        p.name for r in {work.into, work.out} for p in (r / folder).glob(f"*{end}")
    }
    found = sorted(date.fromisoformat(name.removesuffix(end)) for name in names)
    return [
        day for day in found if span.first <= day <= span.last and day not in written
    ]


def up_to_date(work: Work, book: Book, path: Path) -> list[Part]:
    def written(part: Part) -> bool:
        files = [(FNO, day) for day in part.days] + [(FUTURES, d) for d in part.futures]
        return all((work.into / work.file(book.place, *f)).is_file() for f in files)

    return [
        part
        for part in parts_in(path)
        if part.answers == digest_of(book.answers, book.since, part.span)
        and written(part)
    ]


def say_kept(work: Work, named: str, part: Part) -> None:
    for day, why in sorted(part.older.items()):
        work.say(f"{named}: {day} keeps its older file: {why}")
    if part.beyond:
        work.say(
            f"{named}: {len(part.beyond)} day files there hold nothing this writes, "
            f"{part.beyond[0]} to {part.beyond[-1]}; they are left as they are"
        )


def write_part(work: Work, book: Book, span: Range, named: str) -> tuple[Part, int]:
    begun, tally = time.monotonic(), Tally()
    write_days(work, book, span, tally)
    days = sorted(tally.days)
    part = Part(
        span,
        digest_of(book.answers, book.since, span),
        work.raw.done.read_to,
        tuple(days),
        tuple(sorted(tally.futures)),
        dict(sorted(tally.older.items())),
        tuple(days_beyond(work, book.place, span, days)),
        tuple(sorted(tally.unread)),
    )
    same = len(days) + len(part.futures) - tally.written
    work.say(
        f"{named}: {tally.written} day files written from {tally.answers} answers, "
        f"{tally.candles} candles in {time.monotonic() - begun:.0f} s; "
        f"{same} left as they were"
    )
    return part, tally.written


def write_year(work: Work, book: Book, span: Range) -> Outcome:
    place, year = book.place, span.first.year
    named = f"{MINUTE.name} {FNO} {place.exchange} {place.name} {year}"
    path = record_path(work.into, place.exchange, place.folder, year)
    ready = [part for part in up_to_date(work, book, path) if part.span.touches(span)]
    kept = sum(len(part.days) + len(part.futures) for part in ready)
    if ready:
        work.say(f"{named}: {kept} day files were up to date")
    for part in ready:
        say_kept(work, named, part)
    written = 0
    for lacking in without(span, [part.span for part in ready]):
        if not any(lacking.meets(a.item) for a in book.answers):
            continue
        dates = f" from {lacking.first} to {lacking.last}" if ready else ""
        part, count = write_part(work, book, lacking, named + dates)
        keep_part(path, part)
        say_kept(work, named, part)
        written += count
        kept += len(part.days) + len(part.futures) - count
    return Outcome(written, kept)


def write_fno(
    raw: Raw,
    out: Path,
    into: Path,
    places: KeptPlaces,
    chosen: list[Place],
    window: Range,
    codec: Codec,
    say: Callable[[str], None],
    hold_bytes: int = HOLD_BYTES,
    mine: Callable[[str, int], bool] = lambda underlying, year: True,
    files: OwnFiles | None = None,
) -> Outcome:
    work = Work(raw, out, into, files or OwnFiles(codec), say, hold_bytes)
    written = kept = 0
    for place in chosen:
        book = book_of(places, place, window, say)
        for year in book.years(window):
            if not mine(place.underlying, year):
                continue
            first, last = date(year, 1, 1), date(year, 12, 31)
            span = Range(max(window.first, first), min(window.last, last))
            outcome = write_year(work, book, span)
            written, kept = written + outcome.written, kept + outcome.kept
    return Outcome(written, kept)
