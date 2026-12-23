"""E29 T5's year files: 1DAY files of an index over two years and of three stocks.

Run from the repository root with Python 3.14, whose compression.zstd the
writers need:

    python3.14 tests/fixtures/candles/year_days.py

It writes YEAR/ beside itself through tools/fyers' own writers and nothing
else: the year files under 1DAY, the minute days that have no frame in them
under 1MIN, the broken year files under YEAR/broken/<case>/, and
YEAR/manifest.json, which lists what each file holds and what a reader must
refuse.
"""

from __future__ import annotations

import json
import sys
from datetime import date
from pathlib import Path

HERE = Path(__file__).resolve().parent
CHECKOUT = HERE.parents[2]
for place in (str(CHECKOUT), str(HERE)):
    if place not in sys.path:
        sys.path.insert(0, place)

from days import (  # noqa: E402
    SESSION,
    SPOT,
    STOCKS,
    index_group,
    spot_cells,
    write_equity,
    write_index,
)
from tools.fyers.candles import (  # noqa: E402
    CandleFrame,
    CandleHeader,
    Instrument,
    ZstdChecked,
    encode,
    framed,
    frame_payload,
    header_payload,
)
from tools.fyers.daybars import FROM_DAYS, MIXED  # noqa: E402
from tools.fyers.dayfile import EMPTY, frames_of, write_bytes  # noqa: E402
from tools.fyers.ist import day_start  # noqa: E402

NIFTY = "NSE:NIFTY50-INDEX"
INDEX_DAYS = {
    2024: (date(2024, 3, 26), date(2024, 3, 27), date(2024, 12, 31)),
    2025: (date(2025, 1, 1), date(2025, 1, 2)),
}
INDEX_SOURCES = {2024: FROM_DAYS, 2025: MIXED}
STOCK_DAYS = (date(2024, 3, 26), date(2024, 3, 27))
UNTRADED = ("NSE:TCS-EQ", date(2024, 3, 27))
MINUTE_DAY = date(2024, 3, 28)
OFF_MIDNIGHT = 9 * 3600 + 15 * 60


def index_cell(day: date) -> list:
    base = 2_200_000 + 100 * day.toordinal() % 50_000
    return [1, base, base + 15_000, base - 9_000, base + 4_000, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0]


def stock_cell(row: int, day: date) -> list:
    base = (195_000, 298_000, 390_000)[row] + 700 * day.day
    volume = 10_000 * (row + 1) + day.day
    return [SPOT, base, base + 2_500, base - 1_800, base + 900, volume, 0, 0.0, 0.0, 0.0, 0.0, 0.0]


def header(segment: str, exchange: str, name: str, period: str, source: str, items, timeframe="1DAY"):
    return CandleHeader(timeframe, period, segment, exchange, name, source, tuple(items))


def index_items() -> tuple[Instrument, ...]:
    return (Instrument(NIFTY, "index", "", 0, ""),)


def stock_items() -> tuple[Instrument, ...]:
    return tuple(Instrument(s, "equity", "", 0, "") for s in STOCKS)


def index_table(year: int) -> dict:
    return {NIFTY: {day_start(day): index_cell(day) for day in INDEX_DAYS[year]}}


def stock_table() -> dict:
    return {
        symbol: {
            day_start(day): stock_cell(row, day)
            for day in STOCK_DAYS
            if (symbol, day) != UNTRADED
        }
        for row, symbol in enumerate(STOCKS)
    }


def written(path: Path, head: CandleHeader, table: dict, codec) -> dict:
    order = [item.symbol for item in head.instruments]
    frames = frames_of({symbol: table.get(symbol, {}) for symbol in order}, order)
    write_bytes(path, encode(head, frames, codec))
    return {
        "source": head.source,
        "instruments": order,
        "frames": [
            {
                "stamp_ms": frame.timestamp_unix_ms,
                "cells": [
                    [frame.flags[at], frame.open[at], frame.high[at], frame.low[at],
                     frame.close[at], frame.volume[at]]
                    for at in range(len(order))
                ],
            }
            for frame in frames
        ],
    }


def frame_at(stamp_s: int, sequence: int, cell: list) -> CandleFrame:
    return CandleFrame(stamp_s * 1000, sequence, *((value,) for value in cell))


def raw_file(head: CandleHeader, frames: list[CandleFrame], cut: int = 0) -> bytes:
    body = framed(header_payload(head)) + b"".join(
        framed(frame_payload(frame, 1, head.schema_version)) for frame in frames
    )
    return body[: len(body) - cut] if cut else body


def write_broken(out: Path, codec) -> dict:
    file = "1DAY/INDEX/NSE/NIFTY/2024.bin.zst"
    good = header("INDEX", "NSE", "NIFTY", "2024", FROM_DAYS, index_items())
    first, later = date(2024, 3, 26), date(2024, 3, 28)
    plain = [frame_at(day_start(first), 0, index_cell(first))]
    stamps = [
        day_start(first),
        day_start(date(2024, 3, 27)) + OFF_MIDNIGHT,
        day_start(date(2025, 1, 1)),
        day_start(first),
        day_start(date(2024, 3, 25)),
        day_start(later),
    ]
    mixed = [frame_at(s, n, index_cell(first)) for n, s in enumerate(stamps)]
    cases = {
        "wrong_year": (header("INDEX", "NSE", "NIFTY", "2025", FROM_DAYS, index_items()), plain, 0,
                       {"refused": "header_mismatch"}),
        "not_a_year": (header("INDEX", "NSE", "NIFTY", "2024-03-26", FROM_DAYS, index_items()), plain, 0,
                       {"refused": "bad_header"}),
        "minute_file": (header("INDEX", "NSE", "NIFTY", "2024", FROM_DAYS, index_items(), "1MIN"), plain, 0,
                        {"refused": "header_mismatch"}),
        "torn_tail": (good, plain, 5, {"refused": "torn_tail"}),
        "frames": (good, mixed, 0, {
            "kept": [day_start(first) * 1000, day_start(later) * 1000],
            "refused": {"off_minute": 1, "off_date": 1, "stamp_repeated": 1, "stamp_descending": 1},
        }),
    }
    manifest = {}
    for name, (head, frames, cut, expect) in cases.items():
        write_bytes(out / "broken" / name / file, codec.compress(raw_file(head, frames, cut)))
        manifest[name] = {"file": file, **expect}
    return manifest


def write_year(out: Path) -> dict:
    codec = ZstdChecked()
    files = {}
    for year, days in INDEX_DAYS.items():
        relative = f"1DAY/INDEX/NSE/NIFTY/{year}.bin.zst"
        head = header("INDEX", "NSE", "NIFTY", str(year), INDEX_SOURCES[year], index_items())
        files[relative] = written(out / relative, head, index_table(year), codec)
    relative = "1DAY/EQUITY/NSE/2024.bin.zst"
    head = header("EQUITY", "NSE", "", "2024", FROM_DAYS, stock_items())
    files[relative] = written(out / relative, head, stock_table(), codec)
    group = index_group("NSE", "NIFTY", NIFTY)
    write_index(out, codec, group, NIFTY, MINUTE_DAY, spot_cells(MINUTE_DAY, SESSION, 2_210_000, 5))
    for day in (STOCK_DAYS[1], MINUTE_DAY):
        write_equity(out, codec, day, SESSION, 2)
    manifest = {"files": files, "broken": write_broken(out, codec)}
    (out / "manifest.json").write_text(json.dumps(manifest, indent=1) + "\n")
    return manifest


if __name__ == "__main__":
    write_year(HERE / "YEAR")
    print(HERE / "YEAR")
