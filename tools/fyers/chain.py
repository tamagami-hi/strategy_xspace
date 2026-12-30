import json
import shutil
from bisect import bisect_left
from collections.abc import Callable
from dataclasses import dataclass, replace
from datetime import date
from pathlib import Path

from tools.fyers.answers import ApiError, expiry_lists
from tools.fyers.candles import FLAG_PRESENT, FLAG_VOLUME, CandleHeader
from tools.fyers.chainfile import Candle, ChainFrame, ChainHeader, Side, encode_chain
from tools.fyers.dayfile import (
    EMPTY,
    SOURCE,
    day_bytes,
    instrument_of,
    read_spill,
)
from tools.fyers.groups import FUTURES, Group
from tools.fyers.ist import day_start, days, ist_day
from tools.fyers.kept import (
    Kept,
    Seen,
    greeks_held,
    inside,
    is_future,
    is_live_future,
    is_option,
    preferred,
    readable_rows,
    spill,
)
from tools.fyers.ladder import Step
from tools.fyers.moved import Expiries, emptied, expiries_of, named_for
from tools.fyers.names import option_parts
from tools.fyers.ownfiles import OwnFiles
from tools.fyers.rawstore import Raw
from tools.fyers.rolls import own_since
from tools.fyers.universe import VIX

STRIKES_PER_SIDE = 50
CANDLE_FLAGS = FLAG_PRESENT | FLAG_VOLUME
NOTHING = Candle(0, 0, 0, 0, 0, 0)
NO_SPOT = "no spot candle, so no ATM"


@dataclass(frozen=True)
class Day:
    day: date
    table: dict[str, dict[int, list]]
    seen: dict[str, Seen]


@dataclass(frozen=True)
class Book:
    contracts: dict[date, dict[str, tuple[int, str]]]
    nearest: dict[date, date | None]
    earlier: frozenset[str]


@dataclass(frozen=True)
class Read:
    mine: list[Kept]
    contracts: dict[date, dict[str, tuple[int, str]]]
    futures: set[date]
    expiries: Expiries


@dataclass(frozen=True)
class Futures:
    monthly: frozenset[date]
    own_since: dict[str, date]
    told: frozenset[tuple[str, date]]


def listed_expiries(
    raw: Raw, underlying: str, say: Callable[[str], None]
) -> tuple[set[date], set[date]]:
    found: set[date] = set()
    futures: set[date] = set()
    for entry in raw.expiry_lists(underlying):
        text = raw.text(entry["key"])
        try:
            options, more = expiry_lists(json.loads(text)) if text else ([], [])
        except (ApiError, ValueError) as error:
            say(f"refused {entry['key']}: {error}; its expiries are not read")
            continue
        found |= set(options)
        futures |= set(more)
    return found, futures


def told_days(raw: Raw, kept: list[Kept]) -> frozenset[tuple[str, date]]:
    live = {k.symbol for k in kept if is_live_future(k)}
    expired = [k for k in kept if k.symbol in live and not is_live_future(k)]
    return frozenset(
        (item.symbol, ist_day(row[0]))
        for item in expired
        for row in readable_rows(raw, item, lambda line: None) or ()
    )


def futures_of(raw: Raw, mine: list[Kept], listed: set[date]) -> Futures:
    kept = [k for k in mine if is_future(k)]
    expiries = listed | {k.expiry for k in kept}
    monthly = {(day.year, day.month): day for day in sorted(expiries)}
    own = own_since(kept, expiries)
    return Futures(frozenset(monthly.values()), own, told_days(raw, kept))


def vouched(futures: Futures, item: Kept, day: date) -> bool:
    if not is_live_future(item):
        return True
    own = day >= futures.own_since.get(item.key, day)
    told = (item.symbol, day) in futures.told
    return own and not told and item.expiry in futures.monthly


def contracts_of(mine: list[Kept], root: str, say: Callable[[str], None]) -> dict:
    found: dict[date, dict[str, tuple[int, str]]] = {}
    for item in filter(is_option, mine):
        parts = option_parts(item.symbol, root, item.expiry)
        if parts is not None:
            place = (int(parts[0] * 100), parts[1])
            found.setdefault(item.expiry, {})[item.symbol] = place
    placed = {symbol for names in found.values() for symbol in names}
    for symbol in sorted({k.symbol for k in mine if is_option(k)} - placed):
        say(f"refused {symbol}: its strike and side are not in its symbol; no chain")
    return found


def read_kept(
    raw: Raw,
    group: Group,
    index: list[Kept],
    window: tuple[date, date],
    say: Callable[[str], None],
) -> Read:
    owner = group.underlying
    chosen = [k for k in index if group.selects(k)]
    named = named_for(raw, owner, chosen, window)
    mine = [named.placed(item) for item in chosen]
    options, futures = listed_expiries(raw, owner, say)
    contracts = contracts_of(mine, group.name, say)
    known = set(contracts) | options
    expiries = expiries_of(raw, named, owner, mine, known, window, say)
    futures -= emptied(raw, named, owner, futures, mine).keys()
    return Read(mine, contracts, futures, expiries)


def window(strikes: list[int], spot: int) -> tuple[int, tuple[int, ...]]:
    at = bisect_left(strikes, spot)
    if 0 < at < len(strikes):
        at = at if strikes[at] - spot <= spot - strikes[at - 1] else at - 1
    at = min(at, len(strikes) - 1)
    low = max(0, at - STRIKES_PER_SIDE)
    return strikes[at], tuple(strikes[low : at + STRIKES_PER_SIDE + 1])


def candle(cell: list | None) -> Candle:
    if cell is None:
        return NOTHING
    flags = cell[0] & CANDLE_FLAGS
    return Candle(flags, *cell[1:5], cell[5] if flags & FLAG_VOLUME else 0)


def side(held: list[dict[int, list]], stamp: int) -> Side:
    return Side(*zip(*(candles.get(stamp, EMPTY) for candles in held), strict=True))


def listed_by(
    book: Book, held: Day, expiry: date, opened: int
) -> dict[str, tuple[int, str]]:
    return {
        symbol: place
        for symbol, place in book.contracts[expiry].items()
        if symbol in book.earlier
        or (symbol in held.seen and held.seen[symbol].first <= opened)
    }


def spot_symbol(group: Group, held: Day) -> str:
    own = group.underlying
    others = sorted(group.symbols - {own, VIX})
    return next((s for s in (own, *others) if held.table.get(s)), own)


def chain_of(
    group: Group, step: Step, held: Day, book: Book
) -> tuple[ChainHeader, tuple[ChainFrame, ...]] | str:
    spot = held.table.get(spot_symbol(group, held))
    expiry = book.nearest[held.day]
    if not spot:
        return NO_SPOT
    if expiry is None:
        return "no option expiry on or after the day is known"
    if expiry not in book.contracts:
        return "the nearest expiry has no kept option answers"
    listed = listed_by(book, held, expiry, min(spot))
    if not listed:
        return "no strike of the nearest expiry had traded by the first spot candle"
    return chain_at(group, step, held, expiry, listed)


def chain_at(
    group: Group,
    step: Step,
    held: Day,
    expiry: date,
    listed: dict[str, tuple[int, str]],
) -> tuple[ChainHeader, tuple[ChainFrame, ...]]:
    priced = spot_symbol(group, held)
    spot = held.table[priced]
    atm, axis = window(sorted({s for s, _ in listed.values()}), spot[min(spot)][1])
    by_place = {place: symbol for symbol, place in listed.items()}
    calls = [by_place.get((strike, "CE")) for strike in axis]
    puts = [by_place.get((strike, "PE")) for strike in axis]
    symbols = [priced, VIX, *filter(None, calls + puts)]
    stamps = sorted({t for s in symbols for t in held.table.get(s, {})})
    held_calls, held_puts = (
        [held.table.get(s, {}) if s else {} for s in some] for some in (calls, puts)
    )
    frames = tuple(
        ChainFrame(
            stamp * 1000,
            sequence,
            candle(spot.get(stamp)),
            candle(held.table.get(VIX, {}).get(stamp)),
            side(held_calls, stamp),
            axis,
            side(held_puts, stamp),
        )
        for sequence, stamp in enumerate(stamps)
    )
    header = ChainHeader(
        step.name,
        held.day.isoformat(),
        group.exchange,
        group.name,
        expiry.isoformat(),
        SOURCE,
        priced,
        VIX,
        atm,
    )
    return header, frames


def futures_path(out: Path, group: Group, step: Step, day: date, suffix: str) -> Path:
    return replace(group, segment=FUTURES).path(out, step, day, suffix)


def write_futures(
    out: Path, group: Group, step: Step, held: Day, files: OwnFiles
) -> bool | None:
    items = [held.seen[s].item for s in held.table if s in held.seen]
    futures = sorted(filter(is_future, items), key=lambda k: (k.expiry, k.symbol))
    if not futures:
        return None
    listed = tuple(instrument_of(item, group) for item in futures)
    header = CandleHeader(
        step.name,
        held.day.isoformat(),
        FUTURES,
        group.exchange,
        group.name,
        SOURCE,
        listed,
    )
    path = futures_path(out, group, step, held.day, files.codec.suffix)
    return files.write(path, day_bytes(header, held.table, files.codec))


def unlisted(futures: Futures, reading: list[Kept]) -> list[str]:
    live = filter(is_live_future, reading)
    return sorted({k.symbol for k in live if k.expiry not in futures.monthly})


def remove_unwritten(
    out: Path, group: Group, step: Step, files: OwnFiles, span: tuple, kept: set[str]
) -> int:
    suffix = files.codec.suffix
    unwritten = [day for day in days(*span) if day.isoformat() not in kept]
    paths = [futures_path(out, group, step, day, suffix) for day in unwritten]
    return sum([files.remove(path) for path in paths])


def book_of(raw: Raw, read: Read, window: tuple[date, date]) -> Book:
    first, last = window
    nearest = {day: read.expiries.nearest(day) for day in days(first, last)}
    earlier = frozenset(
        k.symbol
        for k in filter(is_option, read.mine)
        if k.end < day_start(first) and raw.candles(k.key) > 0
    )
    return Book(read.contracts, nearest, earlier)


def write_chains(
    raw: Raw,
    out: Path,
    group: Group,
    index: list[Kept],
    step: Step,
    window: tuple[date, date],
    files: OwnFiles,
    say: Callable[[str], None],
    futures_only: bool = False,
) -> int:
    named = f"{step.name} {group.segment} {group.exchange} {group.name}"
    read = read_kept(raw, group, index, window, say)
    for line in read.expiries.lines(window):
        say(f"{named}: {line}")
    book = book_of(raw, read, window)
    futures = futures_of(raw, read.mine, read.futures)
    chosen = set(book.nearest.values())
    reading = [
        k
        for k in preferred(inside(read.mine, *window), greeks_held(raw, say))
        if (is_future(k) if futures_only else not is_option(k) or k.expiry in chosen)
    ]

    def wanted(item: Kept, day: date) -> bool:
        if is_option(item):
            return item.expiry == book.nearest[day]
        return vouched(futures, item, day)

    folder = group.spill_folder(out, step)
    shutil.rmtree(folder, ignore_errors=True)
    seen = spill(raw, reading, window, folder, say, wanted)
    written, missed, kept = 0, {}, set()
    for spilled in sorted(folder.glob("*.jsonl")) if folder.is_dir() else []:
        held = Day(date.fromisoformat(spilled.stem), read_spill(spilled), seen)
        futures_written = write_futures(out, group, step, held, files)
        if futures_written is not None:
            written += futures_written
            kept.add(spilled.stem)
        chain = "" if futures_only else chain_of(group, step, held, book)
        if isinstance(chain, tuple):
            path = group.path(out, step, held.day, files.codec.suffix)
            written += files.write(path, encode_chain(*chain, files.codec))
        elif chain:
            missed.setdefault(chain, []).append(held.day)
        spilled.unlink()
    shutil.rmtree(folder, ignore_errors=True)
    for symbol in unlisted(futures, reading):
        say(
            f"{named}: {symbol} is not its month's last futures expiry; its rows "
            "are not written"
        )
    removed = remove_unwritten(out, group, step, files, window, kept)
    if removed:
        files = f"{removed} futures day file{'s' if removed > 1 else ''}"
        say(f"{named}: removed {files} this pass no longer writes")
    for reason, gone in missed.items():
        count = f"{len(gone)} day{'s' if len(gone) > 1 else ''}"
        say(f"{named}: no chain file on {count} from {gone[0]} to {gone[-1]}: {reason}")
    if reading:
        say(f"{named}: {len(reading)} answers")
    return written
