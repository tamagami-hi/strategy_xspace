"""B1's valid matrix fixtures, a stock day and an index F&O day; generate.py imports this.

The valid days are in matrix/, a root of its own beside archive/, which gains
no file after A2; the broken copies, in matrix_broken/<case>/, are in
matrix_cases.py. STOCKS 2026-10-29 has three capture generations: three stocks
into the base file, four into the .p2 that tickvault's resolve_segment_path
rolls for the new width, then three again, appended to the base behind a
sequence reset. INDICES_FnO 2026-10-29 has one generation of three indices.
This module also reads every valid file back with tickvault's readers and
writes the manifest's "matrix" key.
"""

from __future__ import annotations

import hashlib
from collections import Counter
from itertools import pairwise

import numpy as np
from matrix_codec import (
    INDEX_FNO,
    KINDS,
    STOCKS,
    MatrixCodec,
    MatrixFrame,
    Row,
    header_entry,
)

ROOT = "matrix"
ROOTS = (ROOT, "matrix_broken")
DATE = "2026-10-29"
DOTFILE = "STOCKS/.2026-10-29.bin.zst.q7w1.tmp"
VALID = ("kept", "duplicate")
NOT_READ = "not_read"


def futures(first_token: int, lot: int, *expiries: str) -> tuple:
    return tuple((first_token + k, expiry, lot) for k, expiry in enumerate(expiries))


MONTHS = ("2026-11-24", "2026-12-29", "2027-01-26")
STOCK_ROWS = {
    "M&M": Row(1, "M&M", "M&M", 519_937, 1, futures(14_200_001, 200, *MONTHS)),
    "RELIANCE": Row(
        2, "RELIANCE", "RELIANCE", 738_561, 1, futures(14_200_011, 500, *MONTHS)
    ),
    "ZYDUSLIFE": Row(
        3, "ZYDUSLIFE", "ZYDUSLIFE", 2_029_825, 1, futures(14_200_021, 900, *MONTHS[:2])
    ),
    "ABB": Row(4, "ABB", "ABB", 3_329, 1, futures(14_200_031, 125, MONTHS[0])),
}
INDEX_ROWS = (
    Row(1, "NIFTY", "NIFTY 50", 256_265, 0, futures(9_500_001, 65, *MONTHS)),
    Row(2, "BANKNIFTY", "NIFTY BANK", 260_105, 0, futures(9_500_011, 30, *MONTHS)),
    Row(
        3,
        "SENSEX",
        "SENSEX",
        265,
        0,
        futures(298_000_001, 20, "2026-11-26", "2026-12-31"),
    ),
)


def stock_day(kit, codec) -> list:
    """Three generations, a width change rolled to a .p2 and back, a second captured twice."""
    three = (STOCK_ROWS["M&M"], STOCK_ROWS["RELIANCE"], STOCK_ROWS["ZYDUSLIFE"])
    four = (STOCK_ROWS["ABB"],) + three

    def at(clock, seq, mark, rows, expect="kept", zeros=()):
        return MatrixFrame(kit.ist_ms(DATE, clock), seq, mark, rows, expect, zeros)

    first = [
        at("09:15:00.400", 0, 1, three),
        at(
            "09:15:01.400",
            1,
            2,
            three,
            zeros=(
                ("spot", "ltp", None, 1),
                ("fut_current", "volume", None, 0),
                ("fut_mid", "ask_price", 4, 2),
            ),
        ),
        at("09:15:02.400", 2, 3, three, "duplicate"),
    ]
    second = [
        at("09:15:02.900", 0, 4, four),
        at(
            "09:15:03.900",
            1,
            5,
            four,
            zeros=(
                ("spot", "oi", None, 0),
                ("fut_current", "bid_orders", 0, 3),
                ("fut_current", "ohlc_close", None, 0),
            ),
        ),
        at("09:15:04.900", 2, 6, four),
    ]
    third = [at("09:15:05.400", 0, 7, three), at("09:15:06.400", 1, 8, three)]
    base = kit.raw / ROOT / STOCKS / f"{DATE}.bin"
    generations = [(three, first), (four, second), (three, third)]
    written = codec.generations(STOCKS, base, DATE, generations)
    names = [path.name for path in written]
    if names != [f"{DATE}.bin", f"{DATE}.p2.bin"]:
        raise SystemExit(f"tickvault's resolver named {names}")
    return [
        built(kit, ROOT, STOCKS, path, frames, rows)
        for (path, frames), rows in zip(written.items(), (three, four))
    ]


def index_day(kit, codec) -> list:
    frames = [
        MatrixFrame(kit.ist_ms(DATE, f"09:15:{k:02d}.700"), k, k + 1, INDEX_ROWS)
        for k in range(3)
    ]
    frames[2].zero_cells = (("spot", "ohlc_open", None, 2),)
    base = kit.raw / ROOT / INDEX_FNO / f"{DATE}.bin"
    written = codec.generations(INDEX_FNO, base, DATE, [(INDEX_ROWS, frames)])
    return [
        built(kit, ROOT, INDEX_FNO, path, got, INDEX_ROWS)
        for path, got in written.items()
    ]


def built(kit, root, kind, path, frames, rows):
    raw = path.read_bytes()
    meta = header_entry(kind, 1, DATE, rows)
    entries = [frame.entry(k + 1) for k, frame in enumerate(frames)]
    item = kit.Built(
        root, f"{kind}/{path.name}.zst", raw, meta, entries, 1 + len(frames)
    )
    item.matrix_frames = frames
    return item


def build(kit, layout, writer):
    """The valid matrix files and the days they make; the codec is left on ``kit``."""
    codec = MatrixCodec(layout, writer)
    kit.mcodec = codec
    files = stock_day(kit, codec) + index_day(kit, codec)
    days = [
        {
            "root": ROOT,
            "kind": kind,
            "date": DATE,
            "segments": [f.file for f in files if f.file.startswith(kind)],
        }
        for kind in (INDEX_FNO, STOCKS)
    ]
    return files, days


def read_back(reader, codec, item, out) -> dict:
    """tickvault's reader over a valid matrix file, every value checked against the writes."""
    kind = item.file.split("/")[0]
    model = reader.StockBinReader if kind == STOCKS else reader.IndexFnoBinReader
    with model(out / item.path) as opened:
        header = opened.header()
        got = [opened.frame(k) for k in range(len(opened))]
    refs = header.stocks if kind == STOCKS else header.indices
    if len(got) != len(item.matrix_frames):
        raise SystemExit(f"{item.path}: tickvault read {len(got)} frames")
    for frame, read in zip(item.matrix_frames, got):
        expected = codec.frame(kind, frame)
        for leg, back in zip(expected.legs(), read.legs()):
            same = all(
                np.array_equal(v, back.scalars[n]) for n, v in leg.scalars.items()
            )
            same &= len(leg.depth) == len(back.depth) and all(
                np.array_equal(v, b[n])
                for level, b in zip(leg.depth, back.depth)
                for n, v in level.items()
            )
            if not same:
                raise SystemExit(
                    f"{item.path}: frame {frame.mark} reads back otherwise"
                )
    return {
        "schema_version": header.schema_version,
        "frames": len(got),
        "rows": [
            ref.tradingsymbol if kind == STOCKS else ref.underlying for ref in refs
        ],
        "futures": [len(ref.futures) for ref in refs],
        "refs": [ref_entry(kind, ref) for ref in refs],
    }


def ref_entry(kind: str, ref) -> dict:
    """A header row as tickvault's reader reads it: the names, tokens, lots and expiries."""
    return {
        "symbol": ref.tradingsymbol if kind == STOCKS else ref.underlying,
        "spot_token": int(ref.spot_token),
        "lot_size": int(ref.lot_size) if kind == STOCKS else None,
        "futures": [
            {
                "token": int(f.token),
                "expiry": str(f.expiry),
                "lot_size": int(f.lot_size),
            }
            for f in ref.futures
        ],
    }


def sequence_resets(frames: list[dict]) -> int:
    valid = [f["sequence"] for f in frames if f["expect"] in VALID]
    return sum(1 for previous, current in pairwise(valid) if current <= previous)


def file_entry(scan, reader, codec, item, raw, out) -> dict:
    data = (out / item.path).read_bytes()
    kind = item.file.split("/")[0]
    raw_path = raw / "compress" / item.path.removesuffix(".zst")
    found = scan.scan_frames(raw_path)
    return {
        "root": item.root,
        "file": item.file,
        "path": item.path,
        "kind": kind,
        "sha256": hashlib.sha256(data).hexdigest(),
        "compressed_bytes": len(data),
        "raw_bytes": len(item.raw),
        "header": item.header,
        "records": item.records,
        "sequence_resets": None if item.file_error else sequence_resets(item.frames),
        "frames": item.frames,
        "file_error": item.file_error,
        "torn_tail": item.torn_tail,
        "tickvault_scan": None
        if item.cut_compressed
        else {
            "frames": found.frames,
            "first_timestamp_ms": found.first_timestamp_ms,
            "last_timestamp_ms": found.last_timestamp_ms,
            "truncated": found.truncated,
        },
        "tickvault_header_axis": None
        if item.cut_compressed
        else scan.read_header_axis(raw_path, KINDS[kind]),
        "tickvault_reader": read_back(reader, codec, item, out)
        if item.root == ROOT
        else None,
    }


def day_entries(files, days) -> list[dict]:
    by_path = {item.path: item for item in files}
    entries = []
    for day in days:
        segments = [by_path[f"{day['root']}/{file}"] for file in day["segments"]]
        error = "file_refused" if any(s.file_error for s in segments) else None
        frames = [(s.file, f) for s in segments for f in s.frames]
        kept = sorted(
            (
                {"timestamp_ms": f["timestamp_ms"], "mark": f["mark"], "file": file}
                for file, f in frames
                if f["expect"] == "kept"
            ),
            key=lambda k: k["timestamp_ms"],
        )
        refused = Counter(
            f["expect"] for _, f in frames if f["expect"] not in VALID + (NOT_READ,)
        )
        entries.append(
            {
                **day,
                "schema_versions": sorted(
                    {s.header["schema_version"] for s in segments if s.header}
                ),
                "kept": [] if error else kept,
                "duplicates": 0
                if error
                else sum(f["expect"] == "duplicate" for _, f in frames),
                "refused": dict(sorted(refused.items())),
                "day_error": error,
            }
        )
    return entries


def section(scan, reader, layout, kit, files, days, cases, raw, out) -> dict:
    """The manifest's "matrix" key, from tickvault's scan and readers over every file."""
    return {
        "values": {
            "row": "each header row has a number s, the same for that instrument in every file",
            "mark": "each data frame has a mark m, 1 to 8, unique within its day",
            "leg": "l is 0 for spot, 1 fut_current, 2 fut_mid, 3 fut_far",
            "scalar_price": "100,000,000 + 10,000,000 l + 100,000 s + 1,000 m + 10 p, "
            "p the column's place among ltp, ohlc_open, ohlc_high, ohlc_low, ohlc_close",
            "scalar_quantity": "1,000,000,000 (q + 1) + 10,000,000 l + 100,000 s + 1,000 m, "
            "q the column's place among oi, volume, buy_quantity, sell_quantity, oi_day_high, oi_day_low",
            "depth_price": "500,000,000 + 10,000,000 l + 100,000 s + 1,000 m + 100 v + 10 k, "
            "v the level from 0 (best), k 0 for bid and 1 for ask",
            "depth_quantity": "8,000,000,000 + 1,000,000,000 v + 10,000,000 l + 100,000 s + 1,000 m + k",
            "depth_orders": "1,000,000 (l + 1) + 100,000 v + 1,000 s + 10 m + k",
            "unused_slots": "a future slot beyond a row's futures holds the scheme's values too; "
            "only the header says it is undefined",
            "zero_cells": "each listed (leg, column, level, position) is written as 0; level null is a scalar",
            "expect": "kept, duplicate, a frame refusal, or not_read when the file is refused",
        },
        "instr_scalar_columns": [
            {"name": c.name, "is_price": c.is_price}
            for c in layout.INSTR_SCALAR_COLUMNS
        ],
        "depth_level_columns": [
            {"name": c.name, "is_price": c.is_price, "bytes": c.dtype.itemsize}
            for c in layout.DEPTH_LEVEL_COLUMNS
        ],
        "depth_levels": layout.DEPTH_LEVELS,
        "files": [
            file_entry(scan, reader, kit.mcodec, item, raw, out) for item in files
        ],
        "days": day_entries(files, days),
        "ignored": [{"root": ROOT, "path": DOTFILE, "reason": "dotfile"}],
        "broken": cases,
    }
