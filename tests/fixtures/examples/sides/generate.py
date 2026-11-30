"""Write the condition-sides fixture days with tickvault's own codec (D42).

Run from the repository root, never inside tickvault's own environment:

    uv run --no-project --python 3.13 --with numpy==2.5.1 --with zstandard==0.25.0 \
        python tests/fixtures/examples/sides/generate.py --tickvault /home/nethunter07/PROJECTS/market_data_dwndr

Two NIFTY chain days written through tickvault's IndexBinWriter, compressed by
``compress.compress_file`` and read back by tickvault's ``reader`` and ``scan``,
as tests/fixtures/examples/generate.py writes example A's days. The prices are
chosen by hand for D42's worked example: the 25,000 strike's call and put LTP
are listed per frame, each bid 10 paise under its LTP and each ask 10 over, and
every other strike moves by STEP paise for each listed strike away (calls
cheaper above, puts dearer above), so the straddle is the same at every strike.
On 2026-11-04 the straddle jumps at 09:50:00 with the spot falling (a put
day); on 2026-11-05 it jumps at 09:50:00 with the spot rising (a call day).
Volume rises at every frame, by a different amount at each strike and side,
so a straddle's minute VWAP moves; open interest is 4,000 and quantities
1,800 everywhere; every other column is 0. The script replaces INDICES/ and
manifest.json beside itself, writes its scratch under .temp/onebook/tmp, and
refuses to run when tickvault's codec has local changes.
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
from datetime import UTC, datetime, timedelta, timezone
from pathlib import Path

import numpy as np
import zstandard

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
IST = timezone(timedelta(hours=5, minutes=30))
EPOCH = datetime(1970, 1, 1, tzinfo=UTC)
COMMAND = (
    "uv run --no-project --python 3.13 --with numpy==2.5.1 --with zstandard==0.25.0 "
    "python tests/fixtures/examples/sides/generate.py "
    "--tickvault /home/nethunter07/PROJECTS/market_data_dwndr"
)
RATE = 0.052603
ATM = 2_500_000
STRIKE_STEP = 5_000
WIDTH = 11
STEP = 1_500
HALF_SPREAD = 10
QTY = 1_800
OPEN_INTEREST = 4_000
VIX = 1_500
EXPIRY = "2026-11-10"

# (clock, spot, CE ltp, PE ltp) of the 25,000 strike
PUT_DAY = [
    ("09:15:00.300", 2_500_000, 10_000, 10_000),
    ("09:20:00.300", 2_500_500, 10_050, 9_950),
    ("09:25:00.300", 2_501_000, 10_050, 9_900),
    ("09:30:00.300", 2_501_000, 10_000, 9_900),
    ("09:35:00.300", 2_500_000, 9_950, 9_950),
    ("09:40:00.300", 2_499_500, 9_900, 10_000),
    ("09:45:00.300", 2_498_000, 9_800, 10_200),
    ("09:50:00.300", 2_496_000, 9_700, 12_300),
    ("09:50:01.300", 2_496_100, 9_705, 12_290),
    ("10:00:00.300", 2_497_000, 9_750, 11_500),
    ("10:05:00.300", 2_494_000, 9_600, 13_800),
    ("10:05:01.300", 2_494_100, 9_605, 13_790),
    ("10:20:00.300", 2_506_000, 11_000, 12_500),
    ("10:20:01.300", 2_506_100, 11_005, 12_495),
    ("10:30:00.300", 2_504_000, 10_300, 9_800),
    ("10:30:01.300", 2_504_100, 10_305, 9_795),
    ("15:15:00.300", 2_502_000, 9_000, 8_800),
    ("15:15:01.300", 2_502_100, 9_005, 8_795),
    ("15:39:59.300", 2_502_500, 8_900, 8_700),
]

CALL_DAY = [
    ("09:15:00.300", 2_500_000, 10_000, 10_000),
    ("09:20:00.300", 2_499_500, 9_950, 10_050),
    ("09:25:00.300", 2_499_000, 9_950, 10_000),
    ("09:30:00.300", 2_499_000, 9_900, 10_000),
    ("09:35:00.300", 2_500_000, 9_950, 9_950),
    ("09:40:00.300", 2_500_500, 10_000, 9_900),
    ("09:45:00.300", 2_502_000, 10_200, 9_800),
    ("09:50:00.300", 2_504_000, 12_200, 9_800),
    ("09:50:01.300", 2_504_100, 12_190, 9_805),
    ("10:00:00.300", 2_501_000, 11_000, 11_300),
    ("10:30:00.300", 2_503_000, 10_500, 9_700),
    ("15:15:00.300", 2_503_000, 9_500, 9_000),
    ("15:15:01.300", 2_503_100, 9_495, 9_005),
    ("15:39:59.300", 2_503_500, 9_400, 8_950),
]

DAYS = [("2026-11-04", PUT_DAY), ("2026-11-05", CALL_DAY)]

# volume at frame i, strike position p: base + i * (rise + 10 * p)
VOLUMES = {"ce": (1_000, 60), "pe": (2_000, 40)}


def ist_ms(day: str, clock: str) -> int:
    moment = datetime.fromisoformat(f"{day}T{clock}").replace(tzinfo=IST)
    return (moment - EPOCH) // timedelta(milliseconds=1)


def strikes() -> np.ndarray:
    first = ATM - STRIKE_STEP * (WIDTH // 2)
    return np.asarray([first + k * STRIKE_STEP for k in range(WIDTH)], dtype=np.int64)


def volumes(side: str, sequence: int) -> np.ndarray:
    base, rise = VOLUMES[side]
    return np.asarray(
        [base + sequence * (rise + 10 * position) for position in range(WIDTH)],
        dtype=np.uint64,
    )


def block(layout, ltp: int, sequence: int, calls: bool):
    offsets = (strikes() - ATM) // STRIKE_STEP
    moved = -offsets if calls else offsets
    columns = {c.name: np.zeros(WIDTH, dtype=c.dtype) for c in layout.RAW_BLOCK_COLUMNS}
    for name, atm in (("ltp", ltp), ("bid", ltp - HALF_SPREAD), ("ask", ltp + HALF_SPREAD)):
        columns[name] = (atm + STEP * moved).astype(np.int64)
    columns["bid_qty"] = np.full(WIDTH, QTY, dtype=np.uint64)
    columns["ask_qty"] = np.full(WIDTH, QTY, dtype=np.uint64)
    columns["oi"] = np.full(WIDTH, OPEN_INTEREST, dtype=np.uint64)
    columns["volume"] = volumes("ce" if calls else "pe", sequence)
    return layout.RawBlock(columns)


def frame(layout, day: str, sequence: int, row):
    clock, spot, ce, pe = row
    return layout.IndexFrame(
        ist_ms(day, clock),
        sequence,
        spot,
        VIX,
        block(layout, ce, sequence, True),
        strikes(),
        block(layout, pe, sequence, False),
    )


def write_day(layout, writer, raw: Path, day: str, rows) -> Path:
    path = raw / "INDICES" / "NIFTY" / f"{day}.bin"
    path.parent.mkdir(parents=True, exist_ok=True)
    out = writer.IndexBinWriter(path)
    out.open()
    out.bind_header(layout.IndexHeader(day, "NIFTY", EXPIRY, RATE))
    out.flush_header()
    for sequence, row in enumerate(rows):
        out.append_frame(frame(layout, day, sequence, row))
    out.close()
    return path


def read_back(layout, reader, scan, raw_file: Path, compressed: Path, day: str, rows) -> dict:
    with reader.IndexBinReader(compressed) as opened:
        frames = [opened.frame(k) for k in range(len(opened))]
        schema = opened.schema_version
    if len(frames) != len(rows) or schema != 2:
        raise SystemExit(f"{compressed}: tickvault read {len(frames)} frames of schema {schema}")
    for sequence, (row, found) in enumerate(zip(rows, frames)):
        wanted = frame(layout, day, sequence, row)
        same = (
            found.timestamp_unix_ms == wanted.timestamp_unix_ms
            and int(found.spot_price) == row[1]
            and found.strikes.tolist() == strikes().tolist()
            and all(
                found_block.columns[name].tolist() == wanted_block.columns[name].tolist()
                for found_block, wanted_block in ((found.calls, wanted.calls), (found.puts, wanted.puts))
                for name in wanted_block.columns
            )
        )
        if not same:
            raise SystemExit(f"{compressed}: the frame at {row[0]} reads back differently")
    scanned = scan.scan_frames(raw_file)
    return {
        "frames": scanned.frames,
        "first_timestamp_ms": scanned.first_timestamp_ms,
        "last_timestamp_ms": scanned.last_timestamp_ms,
        "truncated": scanned.truncated,
    }


def check_tickvault(tickvault: Path) -> str:
    def git(*args: str) -> str:
        return subprocess.run(
            ["git", "--no-optional-locks", "-C", str(tickvault), *args],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()

    dirty = git("status", "--porcelain", "--", "backend/app")
    if dirty:
        raise SystemExit(f"tickvault's codec has local changes; refusing to run:\n{dirty}")
    return git("rev-parse", "HEAD")


def day_entry(day: str, rows) -> dict:
    return {
        "date": day,
        "expiry_date": EXPIRY,
        "step_paise": STEP,
        "frames": [
            {
                "clock": clock,
                "timestamp_ms": ist_ms(day, clock),
                "spot": spot,
                "ce": {"ltp": ce, "bid": ce - HALF_SPREAD, "ask": ce + HALF_SPREAD},
                "pe": {"ltp": pe, "bid": pe - HALF_SPREAD, "ask": pe + HALF_SPREAD},
                "ce_volume": volumes("ce", sequence).tolist(),
                "pe_volume": volumes("pe", sequence).tolist(),
            }
            for sequence, (clock, spot, ce, pe) in enumerate(rows)
        ],
    }


def main() -> None:
    sys.dont_write_bytecode = True
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--tickvault", type=Path, required=True)
    tickvault = parser.parse_args().tickvault.resolve()
    if HERE.name != "sides" or HERE.parent.name != "examples":
        raise SystemExit(f"run from the repository's tests/fixtures/examples/sides, not {HERE}")
    commit = check_tickvault(tickvault)
    sys.path.insert(0, str(tickvault / "backend"))
    layout = importlib.import_module("app.bin_codec.layout")
    writer = importlib.import_module("app.bin_codec.writer")
    compress = importlib.import_module("app.bin_codec.compress")
    scan = importlib.import_module("app.bin_codec.scan")
    reader = importlib.import_module("app.bin_codec.reader")
    scratch_root = ROOT / ".temp" / "onebook" / "tmp"
    scratch_root.mkdir(parents=True, exist_ok=True)
    files, days = [], []
    with tempfile.TemporaryDirectory(dir=scratch_root, prefix="sides-") as scratch:
        raw, out = Path(scratch) / "raw", Path(scratch) / "out"
        for day, rows in DAYS:
            written = write_day(layout, writer, raw, day, rows)
            relative = f"INDICES/NIFTY/{day}.bin.zst"
            target = out / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            compress.compress_file(written, target)
            data = target.read_bytes()
            files.append(
                {
                    "path": relative,
                    "sha256": hashlib.sha256(data).hexdigest(),
                    "compressed_bytes": len(data),
                    "raw_bytes": written.stat().st_size,
                    "tickvault_scan": read_back(layout, reader, scan, written, target, day, rows),
                }
            )
            days.append(day_entry(day, rows))
        shutil.rmtree(HERE / "INDICES", ignore_errors=True)
        shutil.copytree(out / "INDICES", HERE / "INDICES")
    written = {
        "command": COMMAND,
        "tickvault": {
            "commit": commit,
            "python": platform.python_version(),
            "numpy": np.__version__,
            "zstandard": zstandard.__version__,
            "zstd_level": compress.DEFAULT_LEVEL,
        },
        "strikes": strikes().tolist(),
        "quantity": QTY,
        "files": files,
        "days": days,
    }
    text = json.dumps(written, indent=2, sort_keys=True) + "\n"
    (HERE / "manifest.json").write_text(text, encoding="utf-8")
    print(f"wrote {len(files)} days with tickvault {commit[:7]}")


if __name__ == "__main__":
    main()
