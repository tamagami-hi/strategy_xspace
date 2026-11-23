"""Write worked example B's days, and work its fills out by hand; never rewrite a fixture.

Run from the repository root, as generate.py is:

    uv run --no-project --python 3.13 --with numpy==2.5.1 --with zstandard==0.25.0 \
        python tests/fixtures/examples/matrix-runs/example_b.py \
        --tickvault /home/nethunter07/PROJECTS/market_data_dwndr

Four INDICES_FnO days under example-b/: 2026-10-27, whole, and 2026-10-28, cut
at 10:00, are the warm-up, so 21 bars need both; 2026-10-29 and 2026-10-30 are
the run. Each 5-minute bar is four frames, one second after its start, two
minutes in, four minutes in and at its end: its low, its high, its low, its
close. A bar holds the frames after its start up to its end (BAR-3), so only the
frame stamped at its end closes it; built from its clock window instead, it would
close at its low and every cross would move. Every bar's high less low is 3,820
paise and no close moves more than half of that from the last, so every true
range is 3,820 and ATR(14) is ₹38.20 whatever its smoothing, the walkthrough's
figure. The close path is chosen to cross where the walkthrough
crosses; this file works the EMAs with exact fractions, apart from the Rust it
checks, asserts every cross, and writes the fills to example-b/worked.json.

2026-10-29 is the walkthrough: a cross at 09:20 before the range opens, the buy
at 10:35:00, the exit on the cross back at 12:10:00, a second entry at 13:05:00
held to the 15:15:00 time exit. 2026-10-30 enters at 10:45:00 and is stopped at
11:07:30 by a frame below the stop, which ends the day under square_off complete.
"""

from __future__ import annotations

import argparse
import importlib
import json
import sys
import tempfile
from fractions import Fraction
from pathlib import Path

import zstandard

HERE = Path(__file__).resolve().parent
CASE = "example-b"
WARM_WHOLE, WARM_CUT, TRADED, STOPPED = (
    "2026-10-27",
    "2026-10-28",
    "2026-10-29",
    "2026-10-30",
)
BARS = 75
CUT_BARS = 9
RANGE = 3_820
HALF = RANGE // 2
HALF_SPREAD = 50
FAST, SLOW, ATR_BARS, ATR_MULT = 9, 21, 14, 2
ENTRY_ASK = 2_506_100
ENTRY_BAR = 16
DROP_BAR = 22
DROP_FRAMES = (150, 151)
DROP_BELOW_FILL = 8_000
LOT = 65


def walkthrough_steps() -> list[int]:
    steps = []
    for bar in range(1, BARS):
        if bar == 1:
            step = -HALF
        elif 15 <= bar < 19 or 41 <= bar < 45:
            step = 1_900
        elif 31 <= bar < 36 or bar >= 73:
            step = -1_900
        elif bar < 15 or 36 <= bar < 41:
            step = -20
        else:
            step = 20
        steps.append(step)
    return steps


def stopped_steps() -> list[int]:
    return [
        1_900 if 16 <= bar < 20 else 20 if bar >= 20 else -20 for bar in range(1, BARS)
    ]


def from_steps(first: int, steps: list[int]) -> list[int]:
    closes = [first]
    for step in steps:
        closes.append(closes[-1] + step)
    return closes


def days() -> dict[str, list[int]]:
    warm = [-20 * bar for bar in range(BARS + CUT_BARS)]
    traded = from_steps(warm[-1] + HALF, walkthrough_steps())
    stopped = from_steps(traded[-1] - 20, stopped_steps())
    level = ENTRY_ASK - HALF_SPREAD + HALF - traded[ENTRY_BAR]
    return {
        WARM_WHOLE: [close + level for close in warm[:BARS]],
        WARM_CUT: [close + level for close in warm[BARS:]],
        TRADED: [close + level for close in traded],
        STOPPED: [close + level for close in stopped],
    }


def ema(closes: list[int], bars: int) -> list[Fraction | None]:
    alpha = Fraction(2, bars + 1)
    values: list[Fraction | None] = [None] * (bars - 1)
    value = Fraction(sum(closes[:bars]), bars)
    values.append(value)
    for close in closes[bars:]:
        value = alpha * close + (1 - alpha) * value
        values.append(value)
    return values


def bar_start(bar: int) -> str:
    minutes = 9 * 60 + 15 + 5 * bar
    return f"{minutes // 60:02d}:{minutes % 60:02d}:00"


def at(bar: int, offset: int) -> str:
    seconds = (9 * 60 + 15 + 5 * bar) * 60 + offset
    return f"{seconds // 3600:02d}:{seconds // 60 % 60:02d}:{seconds % 60:02d}"


def frames_of(closes: list[int], date: str, fill: int | None) -> list[tuple[str, int]]:
    frames = []
    for bar, close in enumerate(closes):
        low, high = close - HALF, close + HALF
        frames += [(at(bar, 1), low), (at(bar, 120), high)]
        if date == STOPPED and bar == DROP_BAR:
            frames += [
                (at(bar, offset), fill - DROP_BELOW_FILL) for offset in DROP_FRAMES
            ]
        frames += [(at(bar, 240), low), (at(bar, 300), close)]
    return frames


def crosses(closes: list[int], first_traded: int) -> list[tuple[str, int]]:
    window = closes[first_traded - SLOW :]
    fast, slow = ema(window, FAST), ema(window, SLOW)
    found = []
    for index in range(SLOW, len(window)):
        bar = index - SLOW
        before = fast[index - 1] - slow[index - 1]
        now = fast[index] - slow[index]
        if before <= 0 < now:
            found.append(("above", bar))
        if before >= 0 > now:
            found.append(("below", bar))
    return found


def worked(closed: dict[str, list[int]]) -> dict:
    series = closed[WARM_WHOLE] + closed[WARM_CUT] + closed[TRADED] + closed[STOPPED]
    assert all(
        abs(a - b) <= HALF
        for a, b in zip(
            series[: BARS + CUT_BARS + BARS], series[1 : BARS + CUT_BARS + BARS + 1]
        )
    )
    first = BARS + CUT_BARS
    found = crosses(series, first)
    assert found[:7] == [
        ("above", 0),
        ("below", 2),
        ("above", 15),
        ("below", 34),
        ("above", 45),
        ("below", 74),
        ("above", BARS + 17),
    ], found
    distance = ATR_MULT * RANGE
    low = lambda date, bar: closed[date][bar] - HALF
    traded_entry, traded_exit = (
        low(TRADED, 16) + HALF_SPREAD,
        low(TRADED, 35) - HALF_SPREAD,
    )
    second_entry, second_exit = (
        low(TRADED, 46) + HALF_SPREAD,
        low(TRADED, 72) - HALF_SPREAD,
    )
    stopped_entry = low(STOPPED, 18) + HALF_SPREAD
    stopped_exit = stopped_entry - DROP_BELOW_FILL - HALF_SPREAD
    assert traded_entry == ENTRY_ASK and distance == 7_640
    held = closed[TRADED][16:35]
    assert min(held) - HALF > traded_entry - distance
    held = closed[TRADED][46:73]
    assert min(held) - HALF > second_entry - distance
    held = closed[STOPPED][18 : DROP_BAR + 1]
    assert min(held) - HALF > stopped_entry - distance
    return {
        "atr_paise": RANGE,
        "stop_distance_paise": distance,
        "fills": {
            TRADED: [
                ["10:35:00", "10:35:01", "buy", traded_entry, "entry"],
                ["12:10:00", "12:10:01", "sell", traded_exit, "signal"],
                ["13:05:00", "13:05:01", "buy", second_entry, "entry"],
                ["15:15:00", "15:15:01", "sell", second_exit, "time_exit"],
            ],
            STOPPED: [
                ["10:45:00", "10:45:01", "buy", stopped_entry, "entry"],
                ["11:07:30", "11:07:31", "sell", stopped_exit, "stop_loss"],
            ],
        },
        "gross_pnl_paise": {
            TRADED: LOT * (traded_exit - traded_entry + second_exit - second_entry),
            STOPPED: LOT * (stopped_exit - stopped_entry),
        },
        "stop_paise": {
            "2026-10-29 10:35": traded_entry - distance,
            "2026-10-30 10:45": stopped_entry - distance,
        },
        "crossings": [
            [direction, bar_start(bar % BARS + 1)] for direction, bar in found[:7]
        ],
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--tickvault", type=Path, required=True)
    args = parser.parse_args()
    sys.path.insert(0, str(HERE.parents[1]))
    commit = importlib.import_module("fixture_codec").check_tickvault(args.tickvault)
    helpers = importlib.import_module("generate")
    matrix = importlib.import_module("matrix_codec")
    rows = importlib.import_module("matrix_days")
    sys.path.insert(0, str(args.tickvault / "backend"))
    layout = importlib.import_module("app.bin_codec.layout")
    writer = importlib.import_module("app.bin_codec.writer")
    reader = importlib.import_module("app.bin_codec.reader")
    codec = matrix.MatrixCodec(layout, writer)
    ref = rows.INDEX_ROWS[0]
    closed = days()
    hand = worked(closed)
    fill = hand["fills"][STOPPED][0][3]
    scratch = HERE.parents[3] / ".temp/engine/b5/exb/tmp"
    scratch.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=scratch) as temporary:
        for date, closes in closed.items():
            path = Path(temporary) / f"{date}.bin"
            out = writer.IndexFnoBinWriter(path)
            out.open()
            out.bind_header(codec.header(matrix.INDEX_FNO, date, (ref,)))
            out.flush_header()
            frames = frames_of(closes, date, fill)
            for i, (clock, ltp) in enumerate(frames):
                frame = matrix.MatrixFrame(
                    helpers.ist_ms(date, f"{clock}.400"), i, i + 1, (ref,)
                )
                built = codec.frame(matrix.INDEX_FNO, frame)
                for leg, cells in enumerate(built.legs()):
                    price = ltp + (leg - 1) * 1_000
                    cells.scalars["ltp"][0] = price
                    cells.depth[0]["bid_price"][0] = price - HALF_SPREAD
                    cells.depth[0]["ask_price"][0] = price + HALF_SPREAD
                    cells.depth[0]["bid_qty"][0] = 1_000
                    cells.depth[0]["ask_qty"][0] = 1_000
                out.append_frame(built)
            out.close()
            with reader.IndexFnoBinReader(path) as opened:
                assert len(opened) == len(frames)
                current = list(opened.frame(0).legs())[1]
                assert int(current.scalars["ltp"][0]) == frames[0][1]
            target = HERE / CASE / matrix.INDEX_FNO / (path.name + ".zst")
            target.parent.mkdir(parents=True, exist_ok=True)
            data = zstandard.ZstdCompressor(
                level=17, write_content_size=False, threads=0
            ).compress(path.read_bytes())
            if target.exists():
                assert target.read_bytes() == data
            else:
                target.write_bytes(data)
    text = (
        json.dumps({"tickvault_commit": commit, **hand}, indent=2, sort_keys=True)
        + "\n"
    )
    target = HERE / CASE / "worked.json"
    if target.exists():
        assert target.read_text() == text
    else:
        target.write_text(text)
    print(text)


if __name__ == "__main__":
    main()
