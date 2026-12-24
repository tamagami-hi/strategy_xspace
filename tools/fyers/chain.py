import json
import shutil
from bisect import bisect_left
from collections.abc import Callable
from dataclasses import dataclass, replace
from datetime import date, timedelta
from pathlib import Path

from tools.fyers.answers import ApiError, expiry_lists
from tools.fyers.candles import FLAG_PRESENT, FLAG_VOLUME, CandleHeader
from tools.fyers.chainfile import Candle, ChainFrame, ChainHeader, Side, encode_chain
from tools.fyers.dayfile import (
    EMPTY,
    SOURCE,
    instrument_of,
    read_spill,
    write_bytes,
    write_day,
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
from tools.fyers.names import option_parts
from tools.fyers.rawstore import Codec, Raw
from tools.fyers.rolls import own_since
from tools.fyers.universe import VIX

STRIKES_PER_SIDE = 50
SERIAL_MONTHS = 3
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
class Futures:
    listed_after: dict[date, date]
    own_since: dict[str, date]
    expired: dict[str, list[Kept]]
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


def month_back(day: date, count: int) -> tuple[int, int]:
    index = day.year * 12 + day.month - 1 - count
    return index // 12, index % 12 + 1


def listings(expiries: set[date]) -> dict[date, date]:
    monthly = {month_back(e, 0): e for e in sorted(expiries)}
    found = {}
    for expiry in monthly.values():
        before = [month_back(expiry, n) for n in range(SERIAL_MONTHS, 0, -1)]
        gaps = [month for month in before if month not in monthly]
        opened = date(*gaps[-1], 1) - timedelta(days=1) if gaps else None
        found[expiry] = opened or monthly[before[0]]
    return found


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
    expired: dict[str, list[Kept]] = {}
    for item in kept:
        if not is_live_future(item):
            expired.setdefault(item.symbol, []).append(item)
    expiries = listed | {k.expiry for k in kept}
    return Futures(
        listings(expiries), own_since(kept, expiries), expired, told_days(raw, kept)
    )


def replaced(futures: Futures, item: Kept, day: date) -> bool:
    answers = futures.expired.get(item.symbol, ())
    return day < futures.own_since.get(item.key, day) and any(
        answer.start <= day_start(day) <= answer.end for answer in answers
    )


def vouched(futures: Futures, item: Kept, day: date) -> bool:
    if not is_live_future(item):
        return True
    if (item.symbol, day) in futures.told or replaced(futures, item, day):
        return False
    after = futures.listed_after.get(item.expiry)
    return after is not None and day > after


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


def futures_path(out: Path, group: Group, step: Step, day: date, codec: Codec) -> Path:
    return replace(group, segment=FUTURES).path(out, step, day, codec.suffix)


def write_futures(out: Path, group: Group, step: Step, held: Day, codec: Codec) -> int:
    items = [held.seen[s].item for s in held.table if s in held.seen]
    futures = sorted(filter(is_future, items), key=lambda k: (k.expiry, k.symbol))
    if not futures:
        return 0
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
    write_day(
        futures_path(out, group, step, held.day, codec), header, held.table, codec
    )
    return 1


def unlisted(futures: Futures, reading: list[Kept]) -> list[str]:
    live = filter(is_live_future, reading)
    return sorted({k.symbol for k in live if k.expiry not in futures.listed_after})


def remove_unwritten(
    out: Path, group: Group, step: Step, codec: Codec, span: tuple, kept: set[str]
) -> int:
    unwritten = (day for day in days(*span) if day.isoformat() not in kept)
    paths = (futures_path(out, group, step, day, codec) for day in unwritten)
    gone = [path for path in paths if path.exists()]
    for path in gone:
        path.unlink()
    return len(gone)


def book_of(
    raw: Raw,
    group: Group,
    mine: list[Kept],
    window: tuple,
    options: set[date],
    say: Callable,
) -> Book:
    first, last = window
    contracts = contracts_of(mine, group.name, say)
    known = set(contracts) | options
    nearest = {
        day: min((e for e in known if e >= day), default=None)
        for day in days(first, last)
    }
    earlier = frozenset(
        k.symbol
        for k in filter(is_option, mine)
        if k.end < day_start(first) and raw.candles(k.key) > 0
    )
    return Book(contracts, nearest, earlier)


def write_chains(
    raw: Raw,
    out: Path,
    group: Group,
    index: list[Kept],
    step: Step,
    window: tuple[date, date],
    codec: Codec,
    say: Callable[[str], None],
    futures_only: bool = False,
) -> int:
    mine = [k for k in index if group.selects(k)]
    options, listed = listed_expiries(raw, group.underlying, say)
    book = book_of(raw, group, mine, window, options, say)
    futures = futures_of(raw, mine, listed)
    chosen = set(book.nearest.values())
    reading = [
        k
        for k in preferred(inside(mine, *window), greeks_held(raw, say))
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
        if write_futures(out, group, step, held, codec):
            written += 1
            kept.add(spilled.stem)
        chain = "" if futures_only else chain_of(group, step, held, book)
        if isinstance(chain, tuple):
            path = group.path(out, step, held.day, codec.suffix)
            write_bytes(path, encode_chain(*chain, codec))
            written += 1
        elif chain:
            missed.setdefault(chain, []).append(held.day)
        spilled.unlink()
    shutil.rmtree(folder, ignore_errors=True)
    named = f"{step.name} {group.segment} {group.exchange} {group.name}"
    for symbol in unlisted(futures, reading):
        say(
            f"{named}: {symbol} is not its month's last futures expiry, so its "
            "listing is not known; its rows are not written"
        )
    removed = remove_unwritten(out, group, step, codec, window, kept)
    if removed:
        files = f"{removed} futures day file{'s' if removed > 1 else ''}"
        say(f"{named}: removed {files} this pass no longer writes")
    for reason, gone in missed.items():
        count = f"{len(gone)} day{'s' if len(gone) > 1 else ''}"
        say(f"{named}: no chain file on {count} from {gone[0]} to {gone[-1]}: {reason}")
    if reading:
        say(f"{named}: {len(reading)} answers")
    return written
