import struct
import sys
from dataclasses import dataclass
from datetime import date
from pathlib import Path

import pytest
from fyers_chains import DAY, VIX, Plain, keep_contract, keep_index, option_row
from fyers_chains import read_chain_day as read_chain
from fyers_wide import MASTERS
from fyers_world import at
from tools.fyers.candles import FLAG_PRESENT, FLAG_VOLUME, decode
from tools.fyers.chainfile import Candle
from tools.fyers.frames import write_frames
from tools.fyers.ladder import STEPS
from tools.fyers.names import monthly_code
from tools.fyers.rawstore import Raw

TICKVAULT = Path.home() / "PROJECTS" / "market_data_dwndr" / "backend"
NEAR = date(2026, 12, 29)
FAR = date(2027, 1, 26)
LIFE = (date(2026, 11, 2), NEAR)
CANDLE = FLAG_PRESENT | FLAG_VOLUME
NOTHING = Candle(0, 0, 0, 0, 0, 0)
VIX_CANDLE = Candle(CANDLE, 1225, 1325, 1125, 1225, 0)
MINUTES = (15, 16, 17)


@dataclass(frozen=True)
class Case:
    stage: int
    underlying: str
    root: str
    strikes: range
    spot: float
    atm: int
    axis: range
    written: frozenset[str]

    def symbol(self, expiry: date, tail: str) -> str:
        return f"NSE:{self.root}{monthly_code(expiry)}{tail}"

    def place(self, segment: str) -> str:
        return f"{segment}/NSE/{self.root}/2026/{DAY}.bin"

    def paise_axis(self) -> tuple[int, ...]:
        return tuple(s * 100 for s in self.axis)

    def spot_paise(self) -> int:
        return round(self.spot * 100)


BANKNIFTY = Case(
    2,
    "NSE:NIFTYBANK-INDEX",
    "BANKNIFTY",
    range(49_000, 62_000, 100),
    55_040.0,
    55_000,
    range(50_000, 60_100, 100),
    frozenset({"INDEX", "CHAIN", "FUTURES"}),
)
SBIN = Case(
    4,
    "NSE:SBIN-EQ",
    "SBIN",
    range(700, 910, 10),
    812.4,
    810,
    range(700, 910, 10),
    frozenset({"CHAIN", "FUTURES"}),
)
EVERY_KIND = pytest.mark.parametrize("case", [BANKNIFTY, SBIN], ids=["index", "stock"])


def close(strike: int, side: str, n: int) -> float:
    return float(strike // 10 + (0 if side == "CE" else 2) + n)


def keep_case(out: Path, case: Case, spot: bool = True) -> None:
    raw = Raw(out, Plain())
    if spot:
        prices = {at(DAY, 9, m): case.spot + n for n, m in enumerate(MINUTES)}
        keep_index(raw, case.underlying, DAY, prices)
    keep_index(raw, VIX, DAY, {at(DAY, 9, 15): 12.25})
    for expiry, strikes in ((NEAR, case.strikes), (FAR, case.strikes[:5])):
        for strike in strikes:
            for side in ("CE", "PE"):
                rows = [
                    option_row(at(DAY, 9, 15 + n), close(strike, side, n))
                    for n in (0, 1)
                ]
                held = case.symbol(expiry, f"{strike}{side}")
                keep_contract(raw, case.underlying, expiry, held, LIFE, rows)
    future = [option_row(at(DAY, 9, 15), 900.0)[:7]]
    held = case.symbol(NEAR, "FUT")
    keep_contract(raw, case.underlying, NEAR, held, LIFE, future, "expired")


def run(out: Path, case: Case) -> tuple[int, list[str]]:
    said: list[str] = []
    raw = Raw(out, Plain())
    args = (MASTERS, (case.stage,), STEPS[0], DAY, DAY, Plain(), said.append)
    return write_frames(raw, out, *args), said


def day_files(out: Path) -> set[str]:
    return {str(p.relative_to(out / "1MIN")) for p in (out / "1MIN").rglob("*.bin")}


def held_raw(out: Path) -> dict[Path, bytes]:
    return {p: p.read_bytes() for p in sorted((out / "_raw").rglob("*")) if p.is_file()}


@EVERY_KIND
def test_every_f_and_o_underlying_is_a_chain_with_its_futures_apart_and_no_fno_file(
    tmp_path, case
):
    keep_case(tmp_path, case)
    before = held_raw(tmp_path)
    written, _ = run(tmp_path, case)
    assert day_files(tmp_path) == {case.place(s) for s in case.written}
    assert written == len(case.written)
    header, frames = read_chain(tmp_path, "NSE", case.root, DAY)
    assert (
        header.exchange,
        header.underlying,
        header.expiry_date,
        header.spot_symbol,
        header.vix_symbol,
        header.atm_strike_paise,
    ) == ("NSE", case.root, "2026-12-29", case.underlying, VIX, case.atm * 100)
    axis = case.paise_axis()
    assert all(frame.strikes == axis for frame in frames)
    stamps = [at(DAY, 9, m) * 1000 for m in MINUTES]
    assert [f.timestamp_unix_ms for f in frames] == stamps
    first, spot = frames[0], case.spot_paise()
    assert first.spot == Candle(CANDLE, spot, spot + 100, spot - 100, spot, 0)
    assert (first.vix, frames[1].vix) == (VIX_CANDLE, NOTHING)
    for i in (0, axis.index(case.atm * 100), len(axis) - 1):
        strike = axis[i] // 100
        assert first.calls.close[i] == close(strike, "CE", 0) * 100
        assert frames[1].puts.close[i] == close(strike, "PE", 1) * 100
    assert set(frames[2].calls.flags) | set(frames[2].puts.flags) == {0}
    path = tmp_path / "1MIN" / case.place("FUTURES")
    futures, bars = decode(path.read_bytes(), Plain())
    assert (futures.segment, futures.name) == ("FUTURES", case.root)
    assert [i.symbol for i in futures.instruments] == [case.symbol(NEAR, "FUT")]
    assert bars[0].close == (90_000,)
    assert held_raw(tmp_path) == before


def test_a_stock_without_its_cash_candle_gets_no_chain_and_no_fno_file_and_says_why(
    tmp_path,
):
    keep_case(tmp_path, SBIN, spot=False)
    _, said = run(tmp_path, SBIN)
    assert day_files(tmp_path) == {SBIN.place("FUTURES")}
    line = (
        f"1MIN CHAIN NSE SBIN: no chain file on 1 day from {DAY} to {DAY}:"
        " no spot candle, so no ATM"
    )
    assert [s for s in said if "no chain file" in s] == [line]


@pytest.mark.skipif(not TICKVAULT.is_dir(), reason="tickvault's repository is not here")
@EVERY_KIND
def test_tickvaults_scanner_and_cursor_read_every_underlyings_chain(tmp_path, case):
    sys.path.insert(0, str(TICKVAULT))
    try:
        import numpy as np
        from app.bin_codec import layout, scan
    finally:
        sys.path.remove(str(TICKVAULT))
    keep_case(tmp_path, case)
    run(tmp_path, case)
    path = tmp_path / "1MIN" / case.place("CHAIN")
    found = scan.scan_frames(path, collect_timestamps=True)
    assert (found.frames, found.truncated) == (3, False)
    assert found.timestamps == tuple(at(DAY, 9, m) * 1000 for m in MINUTES)
    futures = scan.scan_frames(tmp_path / "1MIN" / case.place("FUTURES"))
    assert (futures.frames, futures.truncated) == (1, False)
    data = path.read_bytes()
    (length,) = struct.unpack_from("<I", data, 0)
    cursor = layout.Cursor(data, 4)
    assert (cursor.u32(), cursor.u32(), cursor.string(), cursor.string()) == (
        0,
        1,
        "candle-chain",
        "1MIN",
    )
    assert [cursor.string() for _ in range(7)] == [
        f"{DAY}",
        "NSE",
        case.root,
        "2026-12-29",
        "fyers",
        case.underlying,
        VIX,
    ]
    assert cursor.i64() == case.atm * 100
    cursor = layout.Cursor(data, 4 + length + 4)
    assert (cursor.u32(), cursor.u64(), cursor.u64()) == (1, at(DAY, 9, 15) * 1000, 0)
    spot_flags = cursor.buf[cursor.pos]
    cursor.pos += 1
    spot = case.spot_paise()
    assert (spot_flags, cursor.i64(), cursor.i64(), cursor.i64(), cursor.i64()) == (
        CANDLE,
        spot,
        spot + 100,
        spot - 100,
        spot,
    )
    cursor.u64()
    assert cursor.buf[cursor.pos] == CANDLE
    cursor.pos += 1 + 8 * 4 + 8
    calls = [cursor.vec(np.dtype("u1"))] + [cursor.vec(layout.DT_I64) for _ in range(4)]
    calls += [cursor.vec(layout.DT_U64) for _ in range(2)]
    calls += [cursor.vec(np.dtype("<f8")) for _ in range(5)]
    strikes = cursor.vec(layout.DT_I64)
    assert strikes.tolist() == list(case.paise_axis())
    assert calls[4].tolist() == [close(s, "CE", 0) * 100 for s in case.axis]
    puts = [cursor.vec(np.dtype("u1"))] + [cursor.vec(layout.DT_I64) for _ in range(4)]
    assert puts[4].tolist() == [close(s, "PE", 0) * 100 for s in case.axis]
