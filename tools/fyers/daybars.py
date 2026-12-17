from collections.abc import Callable, Iterable
from dataclasses import dataclass
from datetime import date
from pathlib import Path

from tools.fyers.candles import (
    FLAG_PRESENT,
    FLAG_VOLUME,
    CandleError,
    CandleFrame,
    CandleHeader,
    Instrument,
    decode,
    encode,
)
from tools.fyers.dayfile import EMPTY, frames_of, write_bytes
from tools.fyers.ist import day_start, ist_day
from tools.fyers.rawstore import Codec

MINUTES, DAYS = "1MIN", "1DAY"
SPOTS = {"INDEX": "*/*/[0-9][0-9][0-9][0-9]", "EQUITY": "*/[0-9][0-9][0-9][0-9]"}
SOURCE = "fyers 1MIN"
DAY_NAME = "[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]"
BAR_FIELDS = 6


class OnlyRefused(ValueError):
    pass


@dataclass(frozen=True)
class Outcome:
    written: int
    kept: int


def spot_folder(only: str) -> str:
    parts = only.split("/") if only else []
    if parts and (parts[0] not in SPOTS or any(p in ("", ".", "..") for p in parts)):
        raise OnlyRefused(
            "--only names a folder under 1MIN/INDEX or 1MIN/EQUITY, such as INDEX/NSE/NIFTY"
        )
    return only


def year_folders(out: Path, only: str, years: tuple[int, ...]) -> list[Path]:
    root = out / MINUTES
    found = []
    for segment, pattern in SPOTS.items():
        for folder in sorted((root / segment).glob(pattern)):
            group = folder.relative_to(root).parent.as_posix()
            wanted = not only or group == only or group.startswith(only + "/")
            if folder.is_dir() and wanted and (not years or int(folder.name) in years):
                found.append(folder)
    return found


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


def held_days(target: Path, codec: Codec) -> set[date]:
    if not target.is_file():
        return set()
    try:
        _, frames = decode(target.read_bytes(), codec)
    except CandleError:
        return set()
    return {ist_day(frame.timestamp_unix_ms // 1000) for frame in frames}


def minute_day(
    path: Path, day: date, codec: Codec, say: Callable[[str], None]
) -> tuple[CandleHeader, tuple[CandleFrame, ...]] | None:
    try:
        header, frames = decode(path.read_bytes(), codec)
    except CandleError as error:
        say(f"{path}: {error}; its day is left out")
        return None
    if header.timeframe != MINUTES or header.period != day.isoformat():
        say(
            f"{path}: holds {header.timeframe} {header.period}, not {MINUTES} {day};"
            " its day is left out"
        )
        return None
    return header, frames


def write_year(
    folder: Path, target: Path, codec: Codec, say: Callable[[str], None]
) -> int:
    table: dict[str, dict[int, list]] = {}
    listed: dict[str, Instrument] = {}
    first: CandleHeader | None = None
    for path in day_files(folder, codec):
        day = day_of(path)
        read = minute_day(path, day, codec, say)
        if read is None:
            continue
        header, frames = read
        first = first or header
        for column, bar in day_bars(frames).items():
            item = header.instruments[column]
            listed.setdefault(item.symbol, item)
            table.setdefault(item.symbol, {})[day_start(day)] = bar
    if first is None or not listed:
        return 0
    order = sorted(listed)
    header = CandleHeader(
        DAYS,
        folder.name,
        first.segment,
        first.exchange,
        first.name,
        SOURCE,
        tuple(listed[symbol] for symbol in order),
    )
    frames = frames_of(table, order)
    write_bytes(target, encode(header, frames, codec))
    return len(frames)


def write_days(
    out: Path,
    codec: Codec,
    say: Callable[[str], None],
    only: str = "",
    years: tuple[int, ...] = (),
    again: bool = False,
) -> Outcome:
    written = kept = 0
    for folder in year_folders(out, spot_folder(only), years):
        group = folder.relative_to(out / MINUTES).parent
        target = out / DAYS / group / f"{folder.name}.bin{codec.suffix}"
        wanted = {day_of(path) for path in day_files(folder, codec)}
        if not again and wanted and held_days(target, codec) == wanted:
            kept += 1
            continue
        days = write_year(folder, target, codec, say)
        if days:
            say(f"{target.relative_to(out).as_posix()}: {days} days")
            written += 1
    return Outcome(written, kept)
