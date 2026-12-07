import struct
import sys
from dataclasses import replace
from pathlib import Path

import pytest
from tools.fyers.candles import (
    FLAG_DELTA,
    FLAG_GAMMA,
    FLAG_IV,
    FLAG_OI,
    FLAG_PRESENT,
    FLAG_THETA,
    FLAG_VEGA,
    FLAG_VOLUME,
    CandleError,
    CandleFrame,
    CandleHeader,
    Instrument,
    decode,
    encode,
)
from tools.fyers.chainfile import (
    Candle,
    ChainFrame,
    ChainHeader,
    Side,
    decode_chain,
    encode_chain,
)

TICKVAULT = Path.home() / "PROJECTS" / "market_data_dwndr" / "backend"
EVERY = FLAG_PRESENT | FLAG_VOLUME | FLAG_OI | FLAG_IV | FLAG_DELTA
EVERY |= FLAG_GAMMA | FLAG_THETA | FLAG_VEGA
HEADER = ChainHeader(
    timeframe="1MIN",
    trading_date="2026-11-26",
    exchange="NSE",
    underlying="NIFTY",
    expiry_date="2026-12-01",
    source="fyers",
    spot_symbol="NSE:NIFTY50-INDEX",
    vix_symbol="NSE:INDIAVIX-INDEX",
    atm_strike_paise=2_500_000,
)
NOTHING = Candle(0, 0, 0, 0, 0, 0)


def side(flags, closes, greeks=(0.0, 0.0)):
    width = len(flags)
    return Side(
        flags=tuple(flags),
        open=tuple(closes),
        high=tuple(closes),
        low=tuple(closes),
        close=tuple(closes),
        volume=tuple(75 if f & FLAG_VOLUME else 0 for f in flags),
        oi=tuple(1500 if f & FLAG_OI else 0 for f in flags),
        iv=tuple(17.84 if f & FLAG_IV else 0.0 for f in flags),
        delta=tuple(g if f & FLAG_DELTA else 0.0 for f, g in zip(flags, greeks)),
        gamma=(0.0,) * width,
        theta=(0.0,) * width,
        vega=(0.0,) * width,
    )


FRAMES = (
    ChainFrame(
        1795659900000,
        0,
        Candle(
            FLAG_PRESENT | FLAG_VOLUME, 2_503_000, 2_504_000, 2_502_000, 2_503_500, 0
        ),
        Candle(FLAG_PRESENT, 1_234, 1_240, 1_230, 1_236, 0),
        side(
            (FLAG_PRESENT | FLAG_VOLUME | FLAG_OI | FLAG_IV | FLAG_DELTA, 0),
            (1_050, 0),
            (0.51, 0.0),
        ),
        (2_500_000, 2_510_000),
        side((FLAG_PRESENT, FLAG_PRESENT | FLAG_VOLUME), (980, 1_010)),
    ),
    ChainFrame(
        1795659960000,
        1,
        Candle(
            FLAG_PRESENT | FLAG_VOLUME, 2_503_500, 2_505_000, 2_503_000, 2_504_000, 0
        ),
        NOTHING,
        side((0, FLAG_PRESENT), (0, 1_100)),
        (2_500_000, 2_510_000),
        side((0, 0), (0, 0)),
    ),
)


class Plain:
    suffix = ""

    def compress(self, data):
        return data

    def decompress(self, data):
        return data


def test_a_chain_day_reads_back_frame_for_frame():
    assert decode_chain(encode_chain(HEADER, FRAMES, Plain()), Plain()) == (
        HEADER,
        FRAMES,
    )


def test_the_header_names_its_own_schema_so_neither_reader_takes_the_other():
    data = encode_chain(HEADER, FRAMES, Plain())
    tag, version = struct.unpack_from("<II", data, 4)
    (name_length,) = struct.unpack_from("<Q", data, 12)
    assert (tag, version) == (0, 1)
    assert data[20 : 20 + name_length] == b"candle-chain"
    with pytest.raises(CandleError, match="not a candles header"):
        decode(data, Plain())
    future = Instrument("NSE:NIFTY26DECFUT", "future", "2026-12-29", 0, "")
    candles = CandleHeader(
        "1MIN", "2026-11-26", "FUTURES", "NSE", "NIFTY", "fyers", (future,)
    )
    one = CandleFrame(1795659900000, 0, *(((0,),) * 7), *(((0.0,),) * 5))
    with pytest.raises(CandleError, match="not a candle-chain header"):
        decode_chain(encode(candles, (one,), Plain()), Plain())


def test_an_unknown_schema_version_is_refused():
    data = bytearray(encode_chain(HEADER, FRAMES, Plain()))
    struct.pack_into("<I", data, 8, 2)
    with pytest.raises(CandleError, match="version 2"):
        decode_chain(bytes(data), Plain())


@pytest.mark.parametrize(
    ("strikes", "fault"),
    [
        ((), "no strikes"),
        ((2_510_000, 2_500_000), "strictly ascending"),
        ((2_500_000, 2_500_000), "strictly ascending"),
        ((0, 2_500_000), "positive"),
    ],
)
def test_a_frame_whose_axis_cannot_name_each_strike_is_refused(strikes, fault):
    width = len(strikes)
    frame = replace(
        FRAMES[0],
        calls=side((0,) * width, (0,) * width),
        strikes=strikes,
        puts=side((0,) * width, (0,) * width),
    )
    with pytest.raises(CandleError, match=fault):
        encode_chain(HEADER, (frame,), Plain())


def test_more_than_a_hundred_and_one_strikes_is_refused():
    strikes = tuple(2_000_000 + 5_000 * n for n in range(102))
    frame = replace(
        FRAMES[0],
        calls=side((0,) * 102, (0,) * 102),
        strikes=strikes,
        puts=side((0,) * 102, (0,) * 102),
    )
    with pytest.raises(CandleError, match="102 strikes, above the 101"):
        encode_chain(HEADER, (frame,), Plain())


def test_a_side_of_another_length_than_the_axis_is_refused():
    frame = replace(FRAMES[0], puts=side((FLAG_PRESENT,), (980,)))
    with pytest.raises(CandleError, match="does not hold 2 strikes"):
        encode_chain(HEADER, (frame,), Plain())


@pytest.mark.parametrize(
    "broken",
    [
        lambda f: replace(f, calls=replace(f.calls, close=(1_050, 990))),
        lambda f: replace(f, puts=replace(f.puts, oi=(7, 0))),
        lambda f: replace(f, calls=replace(f.calls, gamma=(0.0, 0.1))),
        lambda f: replace(f, calls=replace(f.calls, iv=(17.84, 3.0))),
        lambda f: replace(f, vix=replace(f.vix, volume=5)),
        lambda f: replace(f, spot=Candle(0, 2_503_000, 0, 0, 0, 0)),
    ],
)
def test_a_value_whose_flag_says_unknown_is_never_written(broken):
    with pytest.raises(CandleError, match="unknown"):
        encode_chain(HEADER, (broken(FRAMES[0]),), Plain())


def test_a_torn_last_frame_and_bytes_after_a_frame_are_refused():
    data = encode_chain(HEADER, FRAMES, Plain())
    with pytest.raises(CandleError, match="torn"):
        decode_chain(data[:-3], Plain())
    body = bytearray(data)
    first = struct.unpack_from("<I", body, 0)[0]
    second = 4 + first
    length = struct.unpack_from("<I", body, second)[0]
    struct.pack_into("<I", body, second, length + 1)
    body[second + 4 + length : second + 4 + length] = b"\x00"
    with pytest.raises(CandleError, match="after its last vector"):
        decode_chain(bytes(body), Plain())


def test_zstd_carries_its_content_checksum_where_python_has_it():
    pytest.importorskip("compression.zstd")
    from tools.fyers.candles import ZstdChecked

    data = encode_chain(HEADER, FRAMES, ZstdChecked())
    assert data[:4] == b"\x28\xb5\x2f\xfd"
    assert data[4] & 0x04
    assert decode_chain(data, ZstdChecked()) == (HEADER, FRAMES)


@pytest.mark.skipif(not TICKVAULT.is_dir(), reason="tickvault's repository is not here")
def test_tickvaults_scanner_and_cursor_read_the_chain_file(tmp_path):
    sys.path.insert(0, str(TICKVAULT))
    try:
        import numpy as np
        from app.bin_codec import layout, scan
    finally:
        sys.path.remove(str(TICKVAULT))
    path = tmp_path / "2026-11-26.bin"
    path.write_bytes(encode_chain(HEADER, FRAMES, Plain()))
    found = scan.scan_frames(path, collect_timestamps=True)
    assert (found.frames, found.truncated) == (2, False)
    assert found.timestamps == (1795659900000, 1795659960000)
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
        "2026-11-26",
        "NSE",
        "NIFTY",
        "2026-12-01",
        "fyers",
        "NSE:NIFTY50-INDEX",
        "NSE:INDIAVIX-INDEX",
    ]
    assert cursor.i64() == 2_500_000
    cursor = layout.Cursor(data, 4 + length + 4)
    assert (cursor.u32(), cursor.u64(), cursor.u64()) == (1, 1795659900000, 0)
    spot_flags = cursor.buf[cursor.pos]
    cursor.pos += 1
    assert (spot_flags, cursor.i64(), cursor.i64(), cursor.i64(), cursor.i64()) == (
        FLAG_PRESENT | FLAG_VOLUME,
        2_503_000,
        2_504_000,
        2_502_000,
        2_503_500,
    )
    cursor.u64()
    cursor.pos += 1 + 8 * 4 + 8
    calls = [cursor.vec(np.dtype("u1"))] + [cursor.vec(layout.DT_I64) for _ in range(4)]
    calls += [cursor.vec(layout.DT_U64) for _ in range(2)]
    calls += [cursor.vec(np.dtype("<f8")) for _ in range(5)]
    strikes = cursor.vec(layout.DT_I64)
    assert calls[0].tolist() == list(FRAMES[0].calls.flags)
    assert calls[4].tolist() == [1_050, 0]
    assert calls[8].tolist() == [0.51, 0.0]
    assert strikes.tolist() == [2_500_000, 2_510_000]
    puts_close = [cursor.vec(np.dtype("u1"))] + [
        cursor.vec(layout.DT_I64) for _ in range(4)
    ]
    assert puts_close[4].tolist() == [980, 1_010]
