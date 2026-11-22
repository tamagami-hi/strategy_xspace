"""Write the example fixture days with tickvault's own codec (build-order A5).

Run from the repository root, never inside tickvault's own environment:

    uv run --no-project --python 3.13 --with numpy==2.5.1 --with zstandard==0.25.0 \
        python tests/fixtures/examples/generate.py --tickvault /home/nethunter07/PROJECTS/market_data_dwndr

Each day is one NIFTY chain file written through tickvault's IndexBinWriter
(open, bind, flush, append, close), as tests/fixtures/generate.py writes its
schema-2 days, compressed by ``compress.compress_file`` and read back by
tickvault's ``reader`` and ``scan``. The prices are chosen by hand for the
tests of strategy-spec-examples.md's example A and of A5's other tests: each
frame lists the ATM strike's (25,000) call and put LTP, bid and ask in paise,
and the other strikes are the ATM's prices moved by STEP paise for each
listed strike away (calls cheaper above, puts dearer above). Bid and ask
quantities are 1,800 everywhere, open interest 4,000 and the day's volume 900
(D5: an entry waits for OI and slippage is measured from a traded LTP, so a
day without either would show neither rule's ordinary case); every other
column is 0. The script replaces
INDICES/ and manifest.json beside itself, writes nothing else outside its
temporary folder, and refuses to run when tickvault's codec has local changes.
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
IST = timezone(timedelta(hours=5, minutes=30))
EPOCH = datetime(1970, 1, 1, tzinfo=UTC)
COMMAND = (
    "uv run --no-project --python 3.13 --with numpy==2.5.1 --with zstandard==0.25.0 "
    "python tests/fixtures/examples/generate.py "
    "--tickvault /home/nethunter07/PROJECTS/market_data_dwndr"
)
RATE = 0.052603
ATM = 2_500_000
STRIKE_STEP = 5_000
WIDTH = 11
QTY = 1_800
OPEN_INTEREST = 4_000
VOLUME = 900
NAMES = ("ltp", "bid", "ask")

# (clock, spot, vix, (CE ltp, bid, ask), (PE ltp, bid, ask), zeroed ATM cells)
DAY_1 = [
    ("09:15:00.300", 2_498_200, 1_500, (10_250, 10_230, 10_270), (9_800, 9_780, 9_820)),
    ("09:20:00.300", 2_498_735, 1_525, (10_170, 10_150, 10_190), (9_710, 9_700, 9_720)),
    ("09:20:01.300", 2_498_640, 1_525, (10_150, 10_140, 10_160), (9_690, 9_685, 9_700)),
    ("09:24:12.300", 2_496_000, 1_530, (9_154, 9_140, 9_170), (10_580, 10_570, 10_590)),
    ("09:24:13.300", 2_495_900, 1_530, (9_150, 9_140, 9_160), (10_600, 10_590, 10_610)),
    ("09:24:14.300", 2_495_850, 1_530, (9_140, 9_130, 9_150), (10_610, 10_600, 10_620)),
    ("09:45:00.300", 2_497_000, 1_540, (9_500, 9_490, 9_510), (10_300, 10_290, 10_310)),
    ("09:45:01.300", 2_497_050, 1_540, (9_520, 9_510, 9_530), (10_280, 10_270, 10_290)),
    ("11:42:16.300", 2_507_000, 1_560, (12_674, 12_660, 12_690), (7_600, 7_590, 7_610)),
    ("11:42:17.300", 2_507_050, 1_560, (12_675, 12_660, 12_690), (7_590, 7_580, 7_600)),
    ("11:42:18.300", 2_507_100, 1_560, (12_700, 12_690, 12_710), (7_580, 7_570, 7_590)),
    ("12:30:00.300", 2_503_000, 1_550, (11_000, 10_990, 11_010), (8_500, 8_490, 8_510)),
    ("13:05:43.300", 2_499_500, 1_540, (10_141, 10_130, 10_150), (9_400, 9_390, 9_410)),
    ("13:05:44.300", 2_499_400, 1_540, (10_135, 10_120, 10_150), (9_410, 9_400, 9_420)),
    ("13:05:45.300", 2_499_350, 1_540, (10_130, 10_125, 10_140), (9_420, 9_410, 9_430)),
    (
        "13:59:59.300",
        2_492_000,
        1_580,
        (10_700, 10_690, 10_710),
        (12_106, 12_090, 12_120),
    ),
    (
        "14:00:00.300",
        2_491_950,
        1_580,
        (10_500, 10_490, 10_510),
        (12_107, 12_095, 12_115),
    ),
    (
        "14:00:01.300",
        2_491_900,
        1_580,
        (10_480, 10_470, 10_490),
        (12_110, 12_100, 12_120),
    ),
    (
        "14:10:00.300",
        2_494_000,
        1_570,
        (10_300, 10_290, 10_310),
        (11_000, 10_990, 11_010),
    ),
    ("14:30:00.300", 2_497_500, 1_560, (9_900, 9_890, 9_910), (9_700, 9_690, 9_710)),
    ("14:31:00.300", 2_497_700, 1_560, (9_880, 9_870, 9_890), (9_680, 9_670, 9_690)),
    ("15:15:00.300", 2_498_500, 1_590, (9_000, 8_990, 9_010), (9_500, 9_490, 9_510)),
    ("15:15:01.300", 2_498_520, 1_590, (9_010, 9_000, 9_020), (9_490, 9_480, 9_500)),
    ("15:29:59.300", 2_498_900, 1_600, (8_800, 8_790, 8_810), (9_300, 9_290, 9_310)),
]

DAY_2 = [
    (
        "09:15:00.700",
        2_510_000,
        1_700,
        (40_500, 40_450, 40_550),
        (37_500, 37_450, 37_550),
    ),
    (
        "09:20:02.700",
        2_501_020,
        1_710,
        (40_000, 39_950, 40_050),
        (38_000, 37_950, 38_050),
    ),
    (
        "09:20:03.700",
        2_501_000,
        1_710,
        (39_980, 39_940, 40_020),
        (37_990, 37_960, 38_020),
    ),
    (
        "10:09:59.700",
        2_540_000,
        1_750,
        (49_924, 49_900, 49_950),
        (36_000, 35_950, 36_050),
    ),
    (
        "10:10:00.700",
        2_540_100,
        1_750,
        (49_925, 49_900, 49_950),
        (36_100, 36_050, 36_150),
    ),
    (
        "10:10:01.700",
        2_535_000,
        1_800,
        (49_950, 49_900, 50_000),
        (38_500, 38_450, 38_550),
    ),
    (
        "10:10:02.700",
        2_534_000,
        1_800,
        (49_800, 49_750, 49_850),
        (38_550, 38_500, 38_600),
    ),
    (
        "11:00:00.700",
        2_505_000,
        1_720,
        (39_900, 39_850, 39_950),
        (37_000, 36_950, 37_050),
    ),
    (
        "15:15:00.700",
        2_503_000,
        1_690,
        (38_000, 37_950, 38_050),
        (36_500, 36_450, 36_550),
    ),
    (
        "15:15:01.700",
        2_503_050,
        1_690,
        (37_990, 37_940, 38_040),
        (36_490, 36_440, 36_540),
    ),
    (
        "15:29:59.700",
        2_503_500,
        1_680,
        (37_800, 37_750, 37_850),
        (36_300, 36_250, 36_350),
    ),
]


def short_day(open_vix: int, entry_vix: int, zeroed: tuple[str, ...] = ()) -> list:
    """A day of the class test: the open, the entry and its fill, the exit and its fill."""
    return [
        (
            "09:15:00.500",
            2_498_000,
            open_vix,
            (10_300, 10_280, 10_320),
            (9_900, 9_880, 9_920),
        ),
        (
            "09:20:00.500",
            2_498_800,
            entry_vix,
            (10_200, 10_180, 10_220),
            (9_800, 9_780, 9_820),
            zeroed,
        ),
        (
            "09:20:01.500",
            2_498_700,
            entry_vix,
            (10_190, 10_170, 10_210),
            (9_810, 9_790, 9_830),
        ),
        (
            "15:15:00.500",
            2_499_500,
            1_600,
            (8_000, 7_980, 8_020),
            (9_000, 8_980, 9_020),
        ),
        (
            "15:15:01.500",
            2_499_550,
            1_600,
            (8_010, 7_990, 8_030),
            (9_010, 8_990, 9_030),
        ),
        (
            "15:29:59.500",
            2_499_900,
            1_600,
            (7_900, 7_880, 7_920),
            (8_950, 8_930, 8_970),
        ),
    ]


# (trading date, expiry, frames, STEP): example A's two days, then the class test's five
DAYS = [
    ("2026-10-19", "2026-10-20", short_day(1_550, 1_620), 1_500),
    ("2026-10-20", "2026-10-20", short_day(1_450, 1_500, ("CE ltp",)), 1_500),
    ("2026-10-21", "2026-10-27", short_day(1_400, 1_500), 1_500),
    ("2026-10-22", "2026-10-27", short_day(1_600, 0), 1_500),
    ("2026-10-23", "2026-10-27", short_day(1_500, 1_450), 1_500),
    ("2026-10-26", "2026-10-27", DAY_1, 1_500),
    ("2026-10-28", "2026-11-03", DAY_2, 2_000),
]


def ist_ms(day: str, clock: str) -> int:
    moment = datetime.fromisoformat(f"{day}T{clock}").replace(tzinfo=IST)
    return (moment - EPOCH) // timedelta(milliseconds=1)


def strikes() -> np.ndarray:
    first = ATM - STRIKE_STEP * (WIDTH // 2)
    return np.asarray([first + k * STRIKE_STEP for k in range(WIDTH)], dtype=np.int64)


def block(layout, quotes, step: int, calls: bool, zeroed: tuple[str, ...]):
    """One side's 15 columns: the ATM's LTP, bid and ask moved by step per strike away."""
    offsets = (strikes() - ATM) // STRIKE_STEP
    moved = -offsets if calls else offsets
    side = "CE" if calls else "PE"
    columns = {c.name: np.zeros(WIDTH, dtype=c.dtype) for c in layout.RAW_BLOCK_COLUMNS}
    for name, atm in zip(NAMES, quotes):
        values = atm + step * moved
        if f"{side} {name}" in zeroed:
            values[WIDTH // 2] = 0
        columns[name] = values.astype(np.int64)
    columns["bid_qty"] = np.full(WIDTH, QTY, dtype=np.uint64)
    columns["ask_qty"] = np.full(WIDTH, QTY, dtype=np.uint64)
    columns["oi"] = np.full(WIDTH, OPEN_INTEREST, dtype=np.uint64)
    columns["volume"] = np.full(WIDTH, VOLUME, dtype=np.uint64)
    return layout.RawBlock(columns)


def frame(layout, day: str, seq: int, row, step: int):
    clock, spot, vix, ce, pe = row[:5]
    zeroed = row[5] if len(row) > 5 else ()
    return layout.IndexFrame(
        ist_ms(day, clock),
        seq,
        spot,
        vix,
        block(layout, ce, step, True, zeroed),
        strikes(),
        block(layout, pe, step, False, zeroed),
    )


def write_day(
    layout, writer, raw: Path, day: str, expiry: str, rows, step: int
) -> Path:
    path = raw / "INDICES" / "NIFTY" / f"{day}.bin"
    path.parent.mkdir(parents=True, exist_ok=True)
    out = writer.IndexBinWriter(path)
    out.open()
    out.bind_header(layout.IndexHeader(day, "NIFTY", expiry, RATE))
    out.flush_header()
    for seq, row in enumerate(rows):
        out.append_frame(frame(layout, day, seq, row, step))
    out.close()
    return path


def atm_quotes(found) -> tuple:
    """The ATM call's and put's LTP, bid and ask as tickvault's reader decodes them."""
    at = WIDTH // 2
    return tuple(
        tuple(int(block.columns[name][at]) for name in ("ltp", "bid", "ask"))
        for block in (found.calls, found.puts)
    )


def read_back(reader, scan, raw_file: Path, compressed: Path, rows) -> dict:
    with reader.IndexBinReader(compressed) as opened:
        frames = [opened.frame(k) for k in range(len(opened))]
        schema = opened.schema_version
    if len(frames) != len(rows) or schema != 2:
        raise SystemExit(
            f"{compressed}: tickvault read {len(frames)} frames of schema {schema}"
        )
    for row, found in zip(rows, frames):
        zeroed = row[5] if len(row) > 5 else ()
        quotes = tuple(
            tuple(
                0 if f"{side} {name}" in zeroed else value
                for name, value in zip(names, given)
            )
            for side, given, names in (("CE", row[3], NAMES), ("PE", row[4], NAMES))
        )
        same = (int(found.spot_price), int(found.vix), atm_quotes(found)) == (
            row[1],
            row[2],
            quotes,
        )
        if not same or found.strikes.tolist() != strikes().tolist():
            raise SystemExit(
                f"{compressed}: the frame at {row[0]} reads back differently"
            )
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
        raise SystemExit(
            f"tickvault's codec has local changes; refusing to run:\n{dirty}"
        )
    return git("rev-parse", "HEAD")


def day_entry(day: str, expiry: str, rows, step: int) -> dict:
    return {
        "date": day,
        "expiry_date": expiry,
        "step_paise": step,
        "frames": [
            {
                "clock": row[0],
                "timestamp_ms": ist_ms(day, row[0]),
                "spot": row[1],
                "vix": row[2],
                "ce": dict(zip(NAMES, row[3])),
                "pe": dict(zip(NAMES, row[4])),
                "zeroed": list(row[5]) if len(row) > 5 else [],
            }
            for row in rows
        ],
    }


def main() -> None:
    sys.dont_write_bytecode = True
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--tickvault", type=Path, required=True)
    tickvault = parser.parse_args().tickvault.resolve()
    if HERE.name != "examples" or HERE.parent.name != "fixtures":
        raise SystemExit(
            f"run from the repository's tests/fixtures/examples, not {HERE}"
        )
    commit = check_tickvault(tickvault)
    sys.path.insert(0, str(tickvault / "backend"))
    layout = importlib.import_module("app.bin_codec.layout")
    writer = importlib.import_module("app.bin_codec.writer")
    compress = importlib.import_module("app.bin_codec.compress")
    scan = importlib.import_module("app.bin_codec.scan")
    reader = importlib.import_module("app.bin_codec.reader")
    files, days = [], []
    with tempfile.TemporaryDirectory(prefix="ssp-examples-") as scratch:
        raw, out = Path(scratch) / "raw", Path(scratch) / "out"
        for day, expiry, rows, step in DAYS:
            written = write_day(layout, writer, raw, day, expiry, rows, step)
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
                    "tickvault_scan": read_back(reader, scan, written, target, rows),
                }
            )
            days.append(day_entry(day, expiry, rows, step))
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
