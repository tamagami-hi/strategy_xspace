import struct
from collections.abc import Callable, Iterable
from dataclasses import dataclass
from datetime import date
from pathlib import Path

from tools.fyers.candles import (
    COUNTS,
    FLAG_PRESENT,
    FLAG_VOLUME,
    GREEKS,
    PRICES,
    U32,
    CandleError,
    CandleFrame,
    CandleHeader,
    Instrument,
    decode,
    encode,
    read_frame,
    read_header,
    records,
)
from tools.fyers.dailyfetch import SPOT_STAGES
from tools.fyers.dayfile import EMPTY, frames_of
from tools.fyers.groups import groups
from tools.fyers.ist import day_start, ist_day
from tools.fyers.kept import Kept, inside, kept_items, readable_rows
from tools.fyers.ladder import STEPS
from tools.fyers.masters import Master
from tools.fyers.ownfiles import OwnFiles
from tools.fyers.rawstore import Codec, Raw

MINUTES, DAYS = "1MIN", "1DAY"
DAY_STEP = next(step for step in STEPS if step.name == DAYS)
SPOTS = {"INDEX": "*/*/[0-9][0-9][0-9][0-9]", "EQUITY": "*/[0-9][0-9][0-9][0-9]"}
FROM_DAYS, FROM_MINUTES, MIXED = "fyers 1D", "fyers 1MIN", "fyers 1D+1MIN"
YEARS_OWN = (FROM_DAYS, FROM_MINUTES, MIXED)
DAY_NAME = "[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]"
BAR_FIELDS = 6
CELL_FIELDS = ("flags", *PRICES, *COUNTS, *GREEKS)
Say = Callable[[str], None]
Bars = dict[str, dict[date, list]]


class OnlyRefused(ValueError):
    pass


@dataclass(frozen=True)
class Outcome:
    written: int
    kept: int


@dataclass(frozen=True)
class Place:
    folder: str
    segment: str
    exchange: str
    name: str
    kind: str
    symbols: frozenset[str]


@dataclass(frozen=True)
class Year:
    bars: Bars
    listed: dict[str, Instrument]
    source: str
    name: str | None


def spot_folder(only: str) -> str:
    parts = only.split("/") if only else []
    if parts and (parts[0] not in SPOTS or any(p in ("", ".", "..") for p in parts)):
        raise OnlyRefused(
            "--only names a folder under 1MIN/INDEX or 1MIN/EQUITY, such as INDEX/NSE/NIFTY"
        )
    return only


def chosen(folder: str, only: str) -> bool:
    return not only or folder == only or folder.startswith(only + "/")


def places(out: Path, masters: dict[str, Master], only: str) -> list[Place]:
    found: dict[str, Place] = {}
    for group in groups(masters, SPOT_STAGES):
        if group.segment in SPOTS:
            parts = (group.segment, group.exchange, group.folder)
            folder = "/".join(part for part in parts if part)
            found[folder] = Place(
                folder,
                group.segment,
                group.exchange,
                group.name,
                group.kind,
                group.symbols,
            )
    root = out / MINUTES
    for segment, pattern in SPOTS.items():
        for year in (root / segment).glob(pattern):
            folder = year.relative_to(root).parent.as_posix()
            if year.is_dir() and folder not in found:
                parts = folder.split("/")
                found[folder] = Place(folder, segment, parts[1], "", "", frozenset())
    return [found[folder] for folder in sorted(found) if chosen(folder, only)]


def merged(bar: list | None, flag: int, cell: tuple[int, ...]) -> list:
    counted = flag & FLAG_VOLUME
    open_, high, low, close, volume = cell
    if bar is None:
        return [FLAG_PRESENT | counted, open_, high, low, close, volume]
    flags = FLAG_PRESENT | (bar[0] & counted)
    return [flags, bar[1], max(bar[2], high), min(bar[3], low), close, bar[5] + volume]


def day_bars(frames: Iterable[CandleFrame]) -> dict[int, list]:
    bars: dict[int, list] = {}
    for frame in sorted(frames, key=lambda f: f.timestamp_unix_ms):
        cells = zip(frame.open, frame.high, frame.low, frame.close, frame.volume)
        for column, (flag, cell) in enumerate(zip(frame.flags, cells)):
            if flag & FLAG_PRESENT:
                bars[column] = merged(bars.get(column), flag, cell)
    return {
        column: [*bar[:5], bar[5] if bar[0] & FLAG_VOLUME else 0, *EMPTY[BAR_FIELDS:]]
        for column, bar in bars.items()
    }


def day_files(folder: Path, codec: Codec) -> list[Path]:
    return sorted(folder.glob(f"{DAY_NAME}.bin{codec.suffix}"))


def day_of(path: Path) -> date:
    return date.fromisoformat(path.name[: len("YYYY-MM-DD")])


def bars_in(header: CandleHeader, frames: Iterable[CandleFrame]) -> Bars:
    bars: Bars = {}
    for frame in frames:
        day = ist_day(frame.timestamp_unix_ms // 1000)
        cells = zip(*(getattr(frame, name) for name in CELL_FIELDS))
        for item, cell in zip(header.instruments, cells):
            if cell[0] & FLAG_PRESENT:
                bars.setdefault(item.symbol, {})[day] = list(cell)
    return bars


def held(target: Path, codec: Codec) -> tuple[Bars, str]:
    if not target.is_file():
        return {}, ""
    try:
        header, frames = decode(target.read_bytes(), codec)
    except CandleError:
        return {}, ""
    return bars_in(header, frames), header.source


def days_in(bars: Bars) -> set[date]:
    return {day for days in bars.values() for day in days}


def up_to_date(target: Path, folder: Path, daily: Bars, codec: Codec) -> bool:
    minute_days = {day_of(path) for path in day_files(folder, codec)}
    if daily and not minute_days <= days_in(daily):
        return False
    bars, source = held(target, codec)
    if daily:
        return source == FROM_DAYS and bars == daily
    if any(faults(cell) for of_symbol in bars.values() for cell in of_symbol.values()):
        return False
    return source == FROM_MINUTES and days_in(bars) == minute_days


def opened(
    path: Path, day: date, codec: Codec, say: Say
) -> tuple[CandleHeader, bytes] | None:
    try:
        body = codec.decompress(path.read_bytes())
        (size,) = U32.unpack_from(body, 0)
        header = read_header(body[U32.size : U32.size + size])
    except (CandleError, ValueError, struct.error) as error:
        say(f"{path}: {error}; its minutes are left out")
        return None
    if header.timeframe != MINUTES or header.period != day.isoformat():
        say(
            f"{path}: holds {header.timeframe} {header.period}, not {MINUTES} {day};"
            " its minutes are left out"
        )
        return None
    return header, body


def minute_frames(path: Path, header: CandleHeader, body: bytes, say: Say) -> tuple:
    width, version = len(header.instruments), header.schema_version
    try:
        return tuple(read_frame(p, width, version) for p in records(body)[1:])
    except (CandleError, struct.error) as error:
        say(f"{path}: {error}; its minutes are left out")
        return ()


def faults(cell: list) -> list[str]:
    open_, high, low, close = cell[1:5]
    found = (
        ("the high is below the open", high < open_),
        ("the high is below the close", high < close),
        ("the low is above the open", low > open_),
        ("the low is above the close", low > close),
        ("the low is below 0", low < 0),
    )
    return [words for words, wrong in found if wrong]


def prices(cell: list) -> str:
    open_, high, low, close = cell[1:5]
    return f"(open {open_}, high {high}, low {low}, close {close} paise)"


def gives_way(symbol: str, day: date, cell: list) -> str:
    return (
        f"{symbol} {day}: FYERS' daily bar {prices(cell)} is impossible;"
        " the day's minutes stand in where held"
    )


def left_out(symbol: str, day: date, cell: list) -> str:
    return (
        f"{symbol} {day}: the bar built from its minutes {prices(cell)} is"
        f" impossible ({', '.join(faults(cell))}); left out as unknown"
    )


def daily_bars(raw: Raw, items: list[Kept], year: int, say: Say) -> Bars:
    found: Bars = {}
    for item in inside(items, date(year, 1, 1), date(year, 12, 31)):
        for row in readable_rows(raw, item, say) or []:
            day = ist_day(row[0])
            if day.year != year:
                continue
            if faults(row[1:]):
                say(gives_way(item.symbol, day, row[1:]))
            else:
                found.setdefault(item.symbol, {})[day] = row[1:]
    return found


def minute_bars(
    folder: Path, daily: Bars, codec: Codec, say: Say
) -> tuple[Bars, dict[str, Instrument], str | None]:
    bars: Bars = {}
    listed: dict[str, Instrument] = {}
    name = None
    for path in day_files(folder, codec):
        day = day_of(path)
        found = opened(path, day, codec, say)
        if found is None:
            continue
        header, body = found
        name = header.name if name is None else name
        lacking = [i for i in header.instruments if day not in daily.get(i.symbol, {})]
        if not lacking:
            continue
        frames = minute_frames(path, header, body, say)
        for column, bar in day_bars(frames).items():
            item = header.instruments[column]
            if day in daily.get(item.symbol, {}):
                continue
            if faults(bar):
                say(left_out(item.symbol, day, bar))
                continue
            listed.setdefault(item.symbol, item)
            bars.setdefault(item.symbol, {})[day] = bar
    return bars, listed, name


def year_of(place: Place, folder: Path, daily: Bars, codec: Codec, say: Say) -> Year:
    minutes, listed, name = minute_bars(folder, daily, codec, say)
    bars = {symbol: dict(days) for symbol, days in minutes.items()}
    for symbol, days in daily.items():
        bars.setdefault(symbol, {}).update(days)
        listed.setdefault(symbol, Instrument(symbol, place.kind, "", 0, ""))
    source = MIXED if minutes and daily else FROM_DAYS if daily else FROM_MINUTES
    return Year(bars, listed, source, name)


def encoded(place: Place, year: Year, number: int, codec: Codec) -> bytes:
    order = sorted(year.listed)
    header = CandleHeader(
        DAYS,
        str(number),
        place.segment,
        place.exchange,
        place.name or year.name or "",
        year.source,
        tuple(year.listed[symbol] for symbol in order),
    )
    table = {
        symbol: {day_start(day): cell for day, cell in year.bars[symbol].items()}
        for symbol in order
    }
    return encode(header, frames_of(table, order), codec)


def place_years(
    out: Path, place: Place, items: list[Kept], years: tuple[int, ...]
) -> list[int]:
    folder = out / MINUTES / place.folder
    found = {int(p.name) for p in folder.glob("[0-9][0-9][0-9][0-9]") if p.is_dir()}
    for item in items:
        found |= set(range(ist_day(item.start).year, ist_day(item.end).year + 1))
    return sorted(year for year in found if not years or year in years)


def daily_index(raw: Raw, symbols: set[str]) -> dict[str, list[Kept]]:
    by_symbol: dict[str, list[Kept]] = {}
    for item in kept_items(raw, DAY_STEP):
        if item.symbol in symbols:
            by_symbol.setdefault(item.symbol, []).append(item)
    return by_symbol


def write_days(
    out: Path,
    raw: Raw,
    masters: dict[str, Master],
    codec: Codec,
    say: Say,
    only: str = "",
    years: tuple[int, ...] = (),
    again: bool = False,
    files: OwnFiles | None = None,
) -> Outcome:
    files = files or OwnFiles(codec, YEARS_OWN)
    asked = spot_folder(only)
    chosen_places = places(out, masters, asked)
    by_symbol = daily_index(raw, {s for p in chosen_places for s in p.symbols})
    written = kept = 0
    for place in chosen_places:
        items = [k for s in sorted(place.symbols) for k in by_symbol.get(s, [])]
        for number in place_years(out, place, items, years):
            folder = out / MINUTES / place.folder / str(number)
            target = out / DAYS / place.folder / f"{number}.bin{codec.suffix}"
            daily = daily_bars(raw, items, number, say)
            if not again and up_to_date(target, folder, daily, codec):
                kept += 1
                continue
            if files.why_left(target) is not None:
                continue
            year = year_of(place, folder, daily, codec, say)
            if not year.listed:
                continue
            data = encoded(place, year, number, codec)
            if not again and target.is_file() and target.read_bytes() == data:
                kept += 1
                continue
            if not files.write(target, data):
                continue
            count = len(days_in(year.bars))
            say(f"{target.relative_to(out).as_posix()}: {count} days, {year.source}")
            written += 1
    return Outcome(written, kept)
