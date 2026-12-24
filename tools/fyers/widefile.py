import struct
from array import array
from collections.abc import Iterator
from dataclasses import dataclass

from tools.fyers.candles import (
    FIRST_WITH_GREEKS,
    FLAG_PRESENT,
    GREEKS,
    TAG_DATA,
    U32,
    U64,
    CandleError,
    CandleHeader,
    framed,
    header_payload,
    read_header,
    records,
)
from tools.fyers.chainfile import VALUE_FLAGS
from tools.fyers.columns import CODES
from tools.fyers.daycells import Piece
from tools.fyers.ist import clock_text

SHORT_RUN = 5
MILLIS = 1000
HEAD = U32.size + 2 * U64.size
FLAG_BITS = tuple(flag for _, flag in VALUE_FLAGS)


@dataclass(frozen=True)
class Grid:
    width: int
    stamps: list[int]
    cells: tuple[array, ...]


@dataclass(frozen=True)
class Opened:
    body: bytes
    header: CandleHeader
    grid: Grid


def zeros(code: str, count: int) -> array:
    return array(code, bytes(array(code).itemsize * count))


def runs(places: list[int]) -> Iterator[tuple[int, int]]:
    start = 0
    for n in range(1, len(places) + 1):
        if n == len(places) or places[n] != places[n - 1] + 1:
            yield start, n
            start = n


def lay(grid: Grid, views: list[memoryview], piece: Piece, places: list[int]) -> None:
    width, symbol = grid.width, piece.symbol
    whole = places[-1] - places[0] == len(places) - 1
    for low, high in [(0, len(places))] if whole else runs(places):
        at = places[low] * width + symbol
        if high - low < SHORT_RUN:
            for cells, column in zip(grid.cells, piece.cells, strict=True):
                for n in range(low, high):
                    cells[at + (n - low) * width] = column[n]
            continue
        end = at + (high - low - 1) * width + 1
        for view, column in zip(views, piece.cells, strict=True):
            view[at:end:width] = memoryview(column)[low:high]


def grid_of(width: int, pieces: list[Piece]) -> Grid:
    stamps = sorted(set().union(*(piece.stamps for piece in pieces)))
    place = {stamp: n for n, stamp in enumerate(stamps)}
    cells = tuple(zeros(code, len(stamps) * width) for code in CODES)
    grid, views = Grid(width, stamps, cells), [memoryview(cell) for cell in cells]
    for piece in sorted(pieces, key=lambda piece: piece.order, reverse=True):
        lay(grid, views, piece, [place[stamp] for stamp in piece.stamps])
    return grid


def wide_body(header: CandleHeader, grid: Grid) -> bytes:
    width = grid.width
    views = [memoryview(cell).cast("B") for cell in grid.cells]
    spans = [width * cell.itemsize for cell in grid.cells]
    count = U64.pack(width)
    size = U32.pack(HEAD + sum(spans) + len(spans) * U64.size)
    parts = [framed(header_payload(header))]
    for n, stamp in enumerate(grid.stamps):
        parts.append(size + U32.pack(TAG_DATA) + U64.pack(stamp * MILLIS) + U64.pack(n))
        for view, span in zip(views, spans, strict=True):
            parts.append(count)
            parts.append(view[n * span : (n + 1) * span])
    return b"".join(parts)


def opened(body: bytes) -> Opened:
    payloads = records(body)
    if not payloads:
        raise CandleError("an empty candles file")
    try:
        header = read_header(payloads[0])
    except (struct.error, UnicodeDecodeError) as error:
        raise CandleError(f"an unreadable candles header: {error}") from None
    width = len(header.instruments)
    dark = header.schema_version < FIRST_WITH_GREEKS
    codes = CODES[: -len(GREEKS)] if dark else CODES
    frames = payloads[1:]
    cells, at = [], HEAD
    for code in codes:
        span = width * array(code).itemsize
        column = array(code)
        column.frombytes(b"".join(f[at + 8 : at + 8 + span] for f in frames))
        cells.append(column)
        at += U64.size + span
    if any(len(frame) != at for frame in frames):
        raise CandleError(f"a frame does not hold {width} instruments")
    cells += [zeros(code, width * len(frames)) for code in CODES[len(codes) :]]
    stamps = [U64.unpack_from(frame, U32.size)[0] // MILLIS for frame in frames]
    return Opened(body, header, Grid(width, stamps, tuple(cells)))


def lost_at(old: Grid, row: int, new: Grid, to: int) -> int | None:
    place = {stamp: n for n, stamp in enumerate(new.stamps)}
    flags = old.cells[0]
    for n, stamp in enumerate(old.stamps):
        at = n * old.width + row
        if not flags[at] & FLAG_PRESENT:
            continue
        if stamp not in place:
            return stamp
        there = place[stamp] * new.width + to
        if flags[at] & ~new.cells[0][there]:
            return stamp
        values = zip(FLAG_BITS, old.cells[1:], new.cells[1:], strict=True)
        if any(flags[at] & bit and a[at] != b[there] for bit, a, b in values):
            return stamp
    return None


def lost_from(
    old: Opened, header: CandleHeader, new: Grid, excused: frozenset[str]
) -> str | None:
    rows = {item.symbol: n for n, item in enumerate(header.instruments)}
    same = old.grid.stamps == new.stamps
    for row, item in enumerate(old.header.instruments):
        if item.symbol in excused:
            continue
        to = rows.get(item.symbol)
        if to is None:
            return item.symbol
        pairs = zip(old.grid.cells, new.cells, strict=True)
        if same and all(
            a[row :: old.grid.width] == b[to :: new.width] for a, b in pairs
        ):
            continue
        stamp = lost_at(old.grid, row, new, to)
        if stamp is not None:
            return f"{item.symbol} at {clock_text(stamp)}"
    return None
