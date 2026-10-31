"""Write the archive fixtures with tickvault's own codec (build-order A1 and B1).

Run from the repository root, never inside tickvault's own environment:

    uv run --no-project --python 3.13 --with numpy==2.5.1 --with zstandard==0.25.0 \
        python tests/fixtures/generate.py --tickvault /home/nethunter07/PROJECTS/market_data_dwndr

Schema-2 days go through tickvault's IndexBinWriter, one open, bind, flush,
append and close cycle per capture generation, as its own tests do. Schema-1
days go through a port of its test builder ``_write_v1_file``
(backend/tests/test_index_frame_axis.py), because its writer no longer writes
them. Frames its writer would refuse go through a port of
``writer.encode_index_frame`` without the ``validate()`` call. Every file is
compressed by ``compress.compress_file`` (zstd level 17, one thread, no
content size), then read back by tickvault's ``reader`` and ``scan``.

The codec and its ports are in fixture_codec.py, the days in archive_days.py,
the broken copies in broken_cases.py, and the days added later, each in a root
of its own, in later_days.py. The stock and index F&O matrices (B1) go through
tickvault's StockBinWriter and IndexFnoBinWriter: their codec is in
matrix_codec.py, their days in matrix_days.py, their broken copies in
matrix_cases.py, and their manifest is the key "matrix". The matrix days
whose rows registration cannot key (B3) are in matrix_names.py, under the key
"matrix_names". The script replaces archive/, broken/, sensex/, matrix/,
matrix_broken/, matrix_names/ and manifest.json beside itself and writes
nothing else outside its temporary folder. Its output must not change when it
is run again, and tickvault's tree must not change at all.
"""

from __future__ import annotations

import argparse
import hashlib
import importlib
import json
import platform
import shutil
import subprocess
import sys
import tempfile
from collections import Counter
from dataclasses import dataclass
from datetime import UTC, datetime, timedelta, timezone
from itertools import pairwise
from pathlib import Path
from types import SimpleNamespace

import numpy as np
import zstandard

HERE = Path(__file__).resolve().parent
IST = timezone(timedelta(hours=5, minutes=30))
EPOCH = datetime(1970, 1, 1, tzinfo=UTC)
COMMAND = (
    "uv run --no-project --python 3.13 --with numpy==2.5.1 --with zstandard==0.25.0 "
    "python tests/fixtures/generate.py --tickvault /home/nethunter07/PROJECTS/market_data_dwndr"
)
VALID = ("kept", "duplicate")
NOT_VALIDATED = "not_read"
DOTFILE = "INDICES/NIFTY/.2026-10-29.bin.zst.k3j2.tmp"
SPOT_BASE = 2_456_705
LATER_ROOTS = ("sensex",)
READ_BACK = ("archive",) + LATER_ROOTS
DOTFILE_BYTES = b"\x28\xb5\x2f\xfd interrupted"


def ist_ms(day: str, clock: str) -> int:
    """Unix milliseconds of a wall-clock time in IST: ('2026-09-01', '09:15:00.200')."""
    moment = datetime.fromisoformat(f"{day}T{clock}").replace(tzinfo=IST)
    return (moment - EPOCH) // timedelta(milliseconds=1)


def axis(first_rupees: int, width: int, step_rupees: int) -> list[int]:
    """An ascending strike axis in paise."""
    return [(first_rupees + k * step_rupees) * 100 for k in range(width)]


@dataclass
class Frame:
    """One data frame as written, with the reader's expected verdict on it."""

    ts: int
    seq: int
    mark: int
    strikes: list[int]
    expect: str = "kept"
    spot_zero: bool = False
    vix_zero: bool = False
    zero_cells: tuple[tuple[str, str, int], ...] = ()
    spot_base: int = SPOT_BASE

    def entry(self, ordinal: int, tag: int = 1, expect: str | None = None) -> dict:
        found = {
            "ordinal": ordinal,
            "tag": tag,
            "timestamp_ms": self.ts,
            "sequence": self.seq,
            "mark": self.mark,
            "width": len(self.strikes),
            "expect": expect or self.expect,
        }
        steps = {b - a for a, b in pairwise(self.strikes)}
        if len(steps) == 1 and min(steps) > 0 and self.strikes[0] > 0:
            found["first_strike"], found["step"] = self.strikes[0], steps.pop()
        else:
            found["strikes"] = list(self.strikes)
        if self.spot_zero:
            found["spot_zero"] = True
        if self.vix_zero:
            found["vix_zero"] = True
        if self.spot_base != SPOT_BASE:
            found["spot_base"] = self.spot_base
        if self.zero_cells:
            found["zero_cells"] = [
                {"side": side, "column": column, "position": position}
                for side, column, position in self.zero_cells
            ]
        return found


def entries(frames: list[Frame], expect: str | None = None) -> list[dict]:
    return [frame.entry(k + 1, expect=expect) for k, frame in enumerate(frames)]


def strikes_of(entry: dict) -> list[int]:
    if "strikes" in entry:
        return entry["strikes"]
    return [entry["first_strike"] + k * entry["step"] for k in range(entry["width"])]


@dataclass
class Built:
    """One fixture file: its raw bytes and what the reader must find in them."""

    root: str
    file: str
    raw: bytes
    header: dict | None
    frames: list[dict]
    records: int | None
    file_error: str | None = None
    torn_tail: dict | None = None
    cut_compressed: bool = False

    @property
    def path(self) -> str:
        return f"{self.root}/{self.file}"


def compress_all(compress, built: list[Built], raw: Path, out: Path) -> None:
    for item in built:
        src = raw / "compress" / item.path.removesuffix(".zst")
        src.parent.mkdir(parents=True, exist_ok=True)
        src.write_bytes(item.raw)
        dst = out / item.path
        compress.compress_file(src, dst)
        if item.cut_compressed:
            data = dst.read_bytes()
            dst.write_bytes(data[: len(data) // 2])


def read_back(reader, item: Built, out: Path) -> dict:
    """tickvault's reader over an archive fixture: its widths, checked against the writes."""
    with reader.IndexBinReader(out / item.path) as opened:
        frames = [opened.frame(k) for k in range(len(opened))]
        found = {
            "schema_version": opened.schema_version,
            "frames": len(opened),
            "strike_widths": [int(f.strikes.shape[0]) for f in frames],
            "column_widths": [int(f.calls.columns["ltp"].shape[0]) for f in frames],
        }
    if len(item.frames) != len(frames):
        raise SystemExit(f"{item.path}: tickvault read {len(frames)} frames")
    for entry, frame in zip(item.frames, frames):
        if int(frame.calls.columns["ltp"].shape[0]) != entry["width"]:
            raise SystemExit(f"{item.path}: frame {entry['ordinal']} width differs")
        if found["schema_version"] == 2 and frame.strikes.tolist() != strikes_of(entry):
            raise SystemExit(f"{item.path}: frame {entry['ordinal']} axis differs")
    return found


def tickvault_checks(scan, reader, built: list[Built], raw: Path, out: Path) -> dict:
    """Read every file back with tickvault's own scan, and the archive ones with its reader."""
    found = {}
    for item in built:
        result = scan.scan_frames(raw / "compress" / item.path.removesuffix(".zst"))
        scanned = {
            "frames": result.frames,
            "first_timestamp_ms": result.first_timestamp_ms,
            "last_timestamp_ms": result.last_timestamp_ms,
            "truncated": result.truncated,
        }
        found[item.path] = {
            "tickvault_scan": None if item.cut_compressed else scanned,
            "tickvault_reader": read_back(reader, item, out)
            if item.root in READ_BACK
            else None,
        }
    return found


def day_entries(built: list[Built], defs: list[dict]) -> list[dict]:
    by_path = {item.path: item for item in built}
    days = []
    for day in defs:
        segments = [by_path[f"{day['root']}/{file}"] for file in day["segments"]]
        frames = [f for s in segments for f in s.frames]
        error = day.get("day_error")
        if error is None and any(s.file_error for s in segments):
            error = "file_refused"
        kept = sorted(
            (
                {"timestamp_ms": f["timestamp_ms"], "mark": f["mark"]}
                for f in frames
                if f["expect"] == "kept"
            ),
            key=lambda k: k["timestamp_ms"],
        )
        refused = Counter(
            f["expect"] for f in frames if f["expect"] not in VALID + (NOT_VALIDATED,)
        )
        schemas = sorted({s.header["schema_version"] for s in segments if s.header})
        days.append(
            {
                **day,
                "expiry_date": None if error else segments[0].header["expiry_date"],
                "axis_untrusted": 1 in schemas,
                "schema_versions": schemas,
                "kept": [] if error else kept,
                "duplicates": 0
                if error
                else sum(f["expect"] == "duplicate" for f in frames),
                "refused": dict(sorted(refused.items())),
                "day_error": error,
            }
        )
    return days


def sequence_resets(frames: list[dict]) -> int:
    """Valid frames, in file order, whose sequence is not above the previous valid frame's."""
    valid = [f["sequence"] for f in frames if f["expect"] in VALID]
    return sum(1 for previous, current in pairwise(valid) if current <= previous)


def file_entry(item: Built, out: Path, checks: dict) -> dict:
    data = (out / item.path).read_bytes()
    return {
        "root": item.root,
        "file": item.file,
        "path": item.path,
        "sha256": hashlib.sha256(data).hexdigest(),
        "compressed_bytes": len(data),
        "raw_bytes": len(item.raw),
        "header": item.header,
        "records": item.records,
        "sequence_resets": None if item.file_error else sequence_resets(item.frames),
        "frames": item.frames,
        "file_error": item.file_error,
        "torn_tail": item.torn_tail,
        **checks[item.path],
    }


def check_tickvault(tickvault: Path) -> str:
    def git(*args: str) -> str:
        return subprocess.run(
            ["git", "--no-optional-locks", "-C", str(tickvault), *args],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()

    dirty = git(
        "status",
        "--porcelain",
        "--",
        "backend/app",
        "backend/tests/test_index_frame_axis.py",
    )
    if dirty:
        raise SystemExit(
            f"tickvault's codec has local changes; refusing to run:\n{dirty}"
        )
    return git("rev-parse", "HEAD")


def manifest(commit, layout, compress, built, days, cases, checks, out) -> dict:
    return {
        "command": COMMAND,
        "tickvault": {
            "commit": commit,
            "python": platform.python_version(),
            "numpy": np.__version__,
            "zstandard": zstandard.__version__,
            "libzstd": ".".join(str(v) for v in zstandard.ZSTD_VERSION),
            "zstd_level": compress.DEFAULT_LEVEL,
        },
        "raw_block_columns": [
            {"name": c.name, "is_price": c.is_price} for c in layout.RAW_BLOCK_COLUMNS
        ],
        "max_strikes_per_frame": layout.MAX_STRIKES_PER_FRAME,
        "values": {
            "mark": "each data frame has a mark m, 1 to 40, unique within its day",
            "strikes": "a frame's axis is first_strike + step k for k below width, or the listed strikes",
            "price": "price column p (0-6, wire order among the 7 prices) at position i, side k "
            "(0 calls, 1 puts): strike_i + 100 m + 10 p + k",
            "quantity": "quantity column q (0-7, wire order among the 8 quantities): "
            "1,000,000 (q + 1) + 10,000 m + 10 i + k",
            "spot": "spot_base + m, where spot_base is 2,456,705 unless the frame "
            "lists its own, or 0 where spot_zero",
            "vix": "1,234 + m, or 0 where vix_zero",
            "zero_cells": "each listed (side, column, position) is written as 0",
            "ordinal": "a record's position after the header, from 1",
            "expect": "kept, duplicate, a frame refusal, or not_read when the file is refused",
        },
        "files": [file_entry(item, out, checks) for item in built],
        "days": day_entries(built, days),
        "ignored": [{"root": "archive", "path": DOTFILE, "reason": "dotfile"}],
        "broken": [
            {"case": c["case"], "root": c["root"], "break": c["break"]} for c in cases
        ],
    }


def main() -> None:
    sys.dont_write_bytecode = True
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--tickvault", type=Path, required=True)
    tickvault = parser.parse_args().tickvault.resolve()
    if HERE.name != "fixtures" or HERE.parent.name != "tests":
        raise SystemExit(f"run from the repository's tests/fixtures, not {HERE}")
    commit = check_tickvault(tickvault)
    sys.path.insert(0, str(tickvault / "backend"))
    layout = importlib.import_module("app.bin_codec.layout")
    writer = importlib.import_module("app.bin_codec.writer")
    compress = importlib.import_module("app.bin_codec.compress")
    scan = importlib.import_module("app.bin_codec.scan")
    reader = importlib.import_module("app.bin_codec.reader")
    fixture_codec = importlib.import_module("fixture_codec")
    archive_days = importlib.import_module("archive_days")
    broken_cases = importlib.import_module("broken_cases")
    later_days = importlib.import_module("later_days")
    matrix_days = importlib.import_module("matrix_days")
    matrix_broken = importlib.import_module("matrix_cases")
    matrix_names = importlib.import_module("matrix_names")
    codec = fixture_codec.Codec(layout, writer)
    probe = Frame(ist_ms("2026-09-01", "09:15:00.000"), 0, 1, axis(24_500, 11, 50))
    if codec.v2_frame_unchecked(codec.index_frame(probe)) != codec.v2_frame(probe):
        raise SystemExit(
            "the unchecked port no longer matches tickvault's encode_index_frame"
        )

    with tempfile.TemporaryDirectory(prefix="ssp-fixtures-") as scratch:
        raw, out = Path(scratch) / "raw", Path(scratch) / "out"
        kit = SimpleNamespace(
            codec=codec,
            raw=raw,
            Frame=Frame,
            Built=Built,
            header=fixture_codec.header_entry,
            entries=entries,
            ist_ms=ist_ms,
            axis=axis(24_500, 11, 50),
            axis_of=axis,
        )
        built, days = archive_days.days(kit)
        cases = broken_cases.cases(kit)
        for case in cases:
            built.extend(case["files"])
            days.append(case["day"])
        later_built, later_defs = later_days.days(kit)
        built += later_built
        days += later_defs
        matrix_files, matrix_defs = matrix_days.build(kit, layout, writer)
        broken_files, broken_defs, matrix_cases = matrix_broken.cases(kit)
        matrix_files += broken_files
        matrix_defs += broken_defs
        names_files = matrix_names.build(kit)
        compress_all(compress, built + matrix_files + names_files, raw, out)
        (out / "archive" / DOTFILE).write_bytes(DOTFILE_BYTES)
        (out / matrix_days.ROOT / matrix_days.DOTFILE).write_bytes(DOTFILE_BYTES)
        checks = tickvault_checks(scan, reader, built, raw, out)
        written = manifest(commit, layout, compress, built, days, cases, checks, out)
        written["matrix"] = matrix_days.section(
            scan, reader, layout, kit, matrix_files, matrix_defs, matrix_cases, raw, out
        )
        written["matrix_names"] = matrix_names.section(reader, kit, names_files, out)
        roots = ("archive", "broken") + LATER_ROOTS + matrix_days.ROOTS + matrix_names.ROOTS
        for folder in roots:
            shutil.rmtree(HERE / folder, ignore_errors=True)
            shutil.copytree(out / folder, HERE / folder)
        text = json.dumps(written, indent=2, sort_keys=True) + "\n"
        (HERE / "manifest.json").write_text(text, encoding="utf-8")
    print(
        f"wrote {len(built)} chain files and {len(days)} days, {len(matrix_files)} matrix "
        f"files and {len(matrix_defs)} days, {len(names_files)} naming cases, "
        f"with tickvault {commit[:7]}"
    )


if __name__ == "__main__":
    main()
