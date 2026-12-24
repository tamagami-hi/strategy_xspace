import shutil
import struct
from datetime import date
from pathlib import Path

from tools.fyers.ist import day_end, day_start, ist_day

ROW = struct.Struct("<iqB4q2Q5d")
HOLD_BYTES = 256 << 20
SUFFIX = ".rows"


class DayRows:
    def __init__(self, folder: Path, hold_bytes: int = HOLD_BYTES) -> None:
        self.folder = folder
        self.hold_bytes = hold_bytes
        self.held: dict[date, bytearray] = {}
        self.size = 0
        self.symbols: list[str] = []
        self.spilled: set[date] = set()
        shutil.rmtree(folder, ignore_errors=True)

    def add(self, symbol: str, rows: list[list], first: date, last: date) -> None:
        if not self.symbols or self.symbols[-1] != symbol:
            self.symbols.append(symbol)
        index = len(self.symbols) - 1
        low = high = 0
        buffer = None
        for row in rows:
            if not low <= row[0] <= high:
                day = ist_day(row[0])
                low, high = day_start(day), day_end(day)
                wanted = first <= day <= last
                buffer = self.held.setdefault(day, bytearray()) if wanted else None
            if buffer is not None:
                buffer += ROW.pack(index, *row)
                self.size += ROW.size
        if self.size > self.hold_bytes:
            self.spill()

    def path(self, day: date) -> Path:
        return self.folder / f"{day}{SUFFIX}"

    def spill(self) -> None:
        self.folder.mkdir(parents=True, exist_ok=True)
        for day, buffer in self.held.items():
            with self.path(day).open("ab") as handle:
                handle.write(buffer)
        self.spilled |= set(self.held)
        self.held = {}
        self.size = 0

    def days(self) -> set[date]:
        return self.spilled | set(self.held)

    def table(self, day: date) -> dict[str, dict[int, list]]:
        data = self.path(day).read_bytes() if day in self.spilled else b""
        table: dict[str, dict[int, list]] = {}
        for index, stamp, *cell in ROW.iter_unpack(data + self.held.get(day, b"")):
            table.setdefault(self.symbols[index], {}).setdefault(stamp, cell)
        return table

    def close(self) -> None:
        shutil.rmtree(self.folder, ignore_errors=True)
