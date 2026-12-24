import shutil
import struct
from array import array
from bisect import bisect_left, bisect_right
from dataclasses import dataclass
from datetime import date
from pathlib import Path

from tools.fyers.columns import CODES, Columns
from tools.fyers.ist import day_end, day_start, ist_day

PIECE = struct.Struct("<iiq")
STAMP = "q"
SIZES = tuple(array(code).itemsize for code in STAMP + CODES)
HOLD_BYTES = 256 << 20
SUFFIX = ".cells"


@dataclass(frozen=True)
class Piece:
    symbol: int
    order: int
    stamps: array
    cells: tuple[array, ...]


def pieces_in(data: bytes) -> list[Piece]:
    held, at, found = memoryview(data), 0, []
    while at < len(data):
        symbol, order, count = PIECE.unpack_from(data, at)
        at += PIECE.size
        columns = []
        for code, size in zip(STAMP + CODES, SIZES, strict=True):
            column = array(code)
            column.frombytes(held[at : at + count * size])
            columns.append(column)
            at += count * size
        stamps, *cells = columns
        found.append(Piece(symbol, order, stamps, tuple(cells)))
    return found


class DayCells:
    def __init__(self, folder: Path, hold_bytes: int = HOLD_BYTES) -> None:
        self.folder = folder
        self.hold_bytes = hold_bytes
        self.held: dict[date, bytearray] = {}
        self.size = 0
        self.spilled: set[date] = set()
        shutil.rmtree(folder, ignore_errors=True)

    def add(
        self, symbol: int, order: int, answer: Columns, first: date, last: date
    ) -> int:
        stamps = answer.stamps
        views = [memoryview(c).cast("B") for c in (stamps, *answer.cells)]
        start = low = bisect_left(stamps, day_start(first))
        end = bisect_right(stamps, day_end(last))
        while low < end:
            day = ist_day(stamps[low])
            high = bisect_right(stamps, day_end(day), low, end)
            buffer = self.held.setdefault(day, bytearray())
            before = len(buffer)
            buffer += PIECE.pack(symbol, order, high - low)
            for view, size in zip(views, SIZES, strict=True):
                buffer += view[low * size : high * size]
            self.size += len(buffer) - before
            low = high
        if self.size > self.hold_bytes:
            self.spill()
        return end - start

    def path(self, day: date) -> Path:
        return self.folder / f"{day}{SUFFIX}"

    def spill(self) -> None:
        self.folder.mkdir(parents=True, exist_ok=True)
        for day in sorted(self.held):
            if self.size <= self.hold_bytes // 2:
                break
            buffer = self.held.pop(day)
            with self.path(day).open("ab") as handle:
                handle.write(buffer)
            self.spilled.add(day)
            self.size -= len(buffer)

    def days(self) -> list[date]:
        return sorted(self.spilled | set(self.held))

    def take(self, day: date) -> list[Piece]:
        found = []
        if day in self.spilled:
            self.spilled.remove(day)
            found = pieces_in(self.path(day).read_bytes())
            self.path(day).unlink()
        buffer = self.held.pop(day, bytearray())
        self.size -= len(buffer)
        return found + pieces_in(bytes(buffer))

    def close(self) -> None:
        shutil.rmtree(self.folder, ignore_errors=True)
