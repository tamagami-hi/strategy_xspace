import struct
import sys
from decimal import Decimal
from pathlib import Path

import pytest
from tools.fyers.candles import (
    FLAG_OI,
    FLAG_PRESENT,
    FLAG_VOLUME,
    CandleError,
    CandleFrame,
    CandleHeader,
    Instrument,
    decode,
    encode,
    paise,
)

TICKVAULT = Path.home() / "PROJECTS" / "market_data_dwndr" / "backend"
NO_GREEKS = {name: (0.0, 0.0) for name in ("iv", "delta", "gamma", "theta", "vega")}
HEADER = CandleHeader(
    timeframe="1MIN",
    period="2026-11-24",
    segment="FNO",
    exchange="NSE",
    name="NIFTY",
    source="fyers",
    instruments=(
        Instrument("NSE:NIFTY26NOVFUT", "future", "2026-11-24", 0, ""),
        Instrument("NSE:NIFTY26N2425000CE", "option", "2026-11-24", 2_500_000, "CE"),
    ),
)
FRAMES = (
    CandleFrame(
        1795498500000,
        0,
        (FLAG_PRESENT | FLAG_VOLUME | FLAG_OI, FLAG_PRESENT | FLAG_VOLUME),
        (2_510_050, 1_205),
        (2_512_000, 1_300),
        (2_509_900, 1_150),
        (2_511_000, 1_250),
        (75_000, 3_000),
        (12_345_600, 0),
        **NO_GREEKS,
    ),
    CandleFrame(
        1795498560000,
        1,
        (0, FLAG_PRESENT | FLAG_VOLUME | FLAG_OI),
        (0, 1_250),
        (0, 1_260),
        (0, 1_240),
        (0, 1_255),
        (0, 1_500),
        (0, 98_000),
        **NO_GREEKS,
    ),
)


class Plain:
    suffix = ""

    def compress(self, data):
        return data

    def decompress(self, data):
        return data


def test_a_written_day_reads_back_frame_for_frame():
    header, frames = decode(encode(HEADER, FRAMES, Plain()), Plain())
    assert header == HEADER
    assert frames == FRAMES


def test_the_header_names_the_schema_and_the_timeframe():
    data = encode(HEADER, FRAMES, Plain())
    (length,) = struct.unpack_from("<I", data, 0)
    tag, version = struct.unpack_from("<II", data, 4)
    (name_length,) = struct.unpack_from("<Q", data, 12)
    assert (tag, version) == (0, 2)
    assert data[20 : 20 + name_length] == b"candles"
    assert b"1MIN" in data[4 : 4 + length]


def test_a_candle_without_a_value_carries_no_price():
    _, frames = decode(encode(HEADER, FRAMES, Plain()), Plain())
    assert frames[1].flags[0] & FLAG_PRESENT == 0
    assert frames[0].flags[1] & FLAG_OI == 0


def test_a_frame_whose_vectors_differ_from_the_header_is_refused():
    short = CandleFrame(1, 0, (1,), (1,), (1,), (1,), (1,), (1,), (1,))
    with pytest.raises(CandleError, match="2 instruments"):
        encode(HEADER, (short,), Plain())


def test_a_price_is_exact_paise_or_refused():
    assert paise(25100.05) == 2_510_005
    assert paise(1080.5) == 108_050
    assert paise(706) == 70_600
    with pytest.raises(CandleError):
        paise(10.001)
    with pytest.raises(CandleError):
        paise(None)


def spelled(value):
    scaled = Decimal(str(value)) * 100
    return int(scaled) if scaled == scaled.to_integral_value() else None


def read_paise(value):
    try:
        return paise(value)
    except CandleError:
        return None


def test_a_price_is_read_as_its_decimal_spelling_whatever_its_binary_rounding():
    fine = [n / 100 for n in range(0, 9_000_000, 37)]
    coarse = [n / 1000 for n in range(1, 900_000, 7)]
    beyond = [0.1 + 0.2, 1.005, 2.675, 10.0000001, 4e13 + 0.25, 1e300, -12.35]
    for value in (*fine, *coarse, *beyond):
        assert read_paise(value) == spelled(value), value
    assert [read_paise(v) for v in (float("nan"), True)] == [None, None]


def test_a_torn_last_frame_is_refused_and_named():
    data = encode(HEADER, FRAMES, Plain())
    with pytest.raises(CandleError, match="torn"):
        decode(data[:-3], Plain())


def test_zstd_carries_its_content_checksum_where_python_has_it():
    pytest.importorskip("compression.zstd")
    from tools.fyers.candles import ZstdChecked

    data = encode(HEADER, FRAMES, ZstdChecked())
    assert data[:4] == b"\x28\xb5\x2f\xfd"
    assert data[4] & 0x04
    assert decode(data, ZstdChecked()) == (HEADER, FRAMES)


@pytest.mark.skipif(not TICKVAULT.is_dir(), reason="tickvault's repository is not here")
def test_tickvaults_own_scanner_and_cursor_read_the_file(tmp_path):
    sys.path.insert(0, str(TICKVAULT))
    try:
        import numpy as np
        from app.bin_codec import layout, scan
    finally:
        sys.path.remove(str(TICKVAULT))
    path = tmp_path / "2026-11-24.bin"
    path.write_bytes(encode(HEADER, FRAMES, Plain()))
    found = scan.scan_frames(path, collect_timestamps=True)
    assert (found.frames, found.truncated) == (2, False)
    assert found.timestamps == (1795498500000, 1795498560000)
    data = path.read_bytes()
    (length,) = struct.unpack_from("<I", data, 0)
    cursor = layout.Cursor(data, 4)
    assert (cursor.u32(), cursor.u32(), cursor.string(), cursor.string()) == (
        0,
        2,
        "candles",
        "1MIN",
    )
    cursor = layout.Cursor(data, 4 + length + 4)
    assert (cursor.u32(), cursor.u64(), cursor.u64()) == (1, 1795498500000, 0)
    flags = cursor.vec(np.dtype("u1"))
    opens = cursor.vec(layout.DT_I64)
    assert flags.tolist() == list(FRAMES[0].flags)
    assert opens.tolist() == list(FRAMES[0].open)


def test_a_corrupt_candle_file_is_a_candle_error():
    pytest.importorskip("compression.zstd")
    from tools.fyers.candles import ZstdChecked

    data = encode(HEADER, FRAMES, ZstdChecked())
    broken = data[:-6] + bytes(6)
    with pytest.raises(CandleError, match="unreadable"):
        decode(broken, ZstdChecked())


def test_iv_and_the_greeks_travel_with_their_own_flags():
    from tools.fyers.candles import (
        FLAG_DELTA,
        FLAG_GAMMA,
        FLAG_IV,
        FLAG_THETA,
        FLAG_VEGA,
    )

    known = FLAG_PRESENT | FLAG_IV | FLAG_DELTA | FLAG_GAMMA | FLAG_THETA | FLAG_VEGA
    frame = CandleFrame(
        1795498500000,
        0,
        (known, FLAG_PRESENT),
        (1, 2),
        (1, 2),
        (1, 2),
        (1, 2),
        (0, 0),
        (0, 0),
        iv=(17.84, 0.0),
        delta=(0.5127, 0.0),
        gamma=(0.0006, 0.0),
        theta=(-38.52, 0.0),
        vega=(4.21, 0.0),
    )
    header, frames = decode(encode(HEADER, (frame,), Plain()), Plain())
    assert header.schema_version == 2
    assert frames == (frame,)
    assert frames[0].flags[1] & FLAG_IV == 0


def test_a_schema_one_file_still_reads_without_greeks():
    from dataclasses import replace

    old = replace(HEADER, schema_version=1)
    plain = tuple(
        replace(f, iv=(), delta=(), gamma=(), theta=(), vega=()) for f in FRAMES
    )
    header, frames = decode(encode(old, plain, Plain()), Plain())
    assert header.schema_version == 1
    assert frames == plain
    assert frames[0].iv == ()
