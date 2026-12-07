import struct

import pytest
from tickvault_days import DAY, NINE_FIFTEEN, STRIKES, TICKVAULT, archive_day
from tools.fyers.archive import ArchiveError, read_chain
from tools.fyers.candles import (
    FLAG_PRESENT,
    CandleFrame,
    CandleHeader,
    Instrument,
    encode,
)
from tools.fyers.chainfile import Candle, ChainFrame, ChainHeader, Side, encode_chain
from tools.fyers.check import check_day, minute_closes

pytestmark = pytest.mark.skipif(
    not TICKVAULT.is_dir(), reason="tickvault's repository is not here"
)


class Plain:
    suffix = ""

    def compress(self, data):
        return data

    def decompress(self, data):
        return data


SECONDS = [
    (NINE_FIFTEEN + 0, 2_510_000, 12_000, 9_000),
    (NINE_FIFTEEN + 59, 2_510_500, 12_050, 9_050),
    (NINE_FIFTEEN + 60, 2_511_000, 12_100, 9_100),
    (NINE_FIFTEEN + 61, 0, 0, 9_150),
    (NINE_FIFTEEN + 180, 2_512_000, 12_200, 9_200),
]


def test_tickvaults_index_frames_are_read_without_numpy(tmp_path):
    path = tmp_path / "ARCHIVE/INDICES/NIFTY/2026-11-24.bin"
    archive_day(path, SECONDS)
    day = read_chain(path, Plain())
    assert (day.schema, day.underlying, day.expiry) == (2, "NIFTY", "2026-11-24")
    assert len(day.frames) == 5
    first = day.frames[0]
    assert (first.timestamp_ms, first.spot_paise, first.strikes) == (
        NINE_FIFTEEN * 1000,
        2_510_000,
        STRIKES,
    )
    assert (first.call_ltp, first.put_ltp) == ((12_000, 12_500), (9_000, 0))


def test_a_minutes_close_is_its_last_known_value_and_zero_is_unknown(tmp_path):
    path = tmp_path / "ARCHIVE/INDICES/NIFTY/2026-11-24.bin"
    archive_day(path, SECONDS)
    spot, options = minute_closes(read_chain(path, Plain()))
    assert spot == {
        NINE_FIFTEEN: 2_510_500,
        NINE_FIFTEEN + 60: 2_511_000,
        NINE_FIFTEEN + 180: 2_512_000,
    }
    assert options[(2_500_000, "CE")][NINE_FIFTEEN + 60] == 12_100
    assert options[(2_500_000, "PE")][NINE_FIFTEEN + 60] == 9_150
    assert (2_510_000, "PE") not in options


def test_a_schema_one_day_is_not_compared(tmp_path):
    payload = struct.pack("<II", 0, 1)
    for text in ("2026-08-27", "NIFTY", "2026-08-28"):
        payload += struct.pack("<Q", len(text)) + text.encode()
    payload += (
        struct.pack("<d", 0.05) + struct.pack("<Q", 1) + struct.pack("<q", 2_500_000)
    )
    path = tmp_path / "old.bin"
    path.write_bytes(struct.pack("<I", len(payload)) + payload)
    with pytest.raises(ArchiveError, match="schema 1"):
        read_chain(path, Plain())


SPOT = {
    NINE_FIFTEEN: 2_510_500,
    NINE_FIFTEEN + 60: 2_511_005,
    NINE_FIFTEEN + 120: 2_515_000,
}
CALL = {NINE_FIFTEEN: 12_050, NINE_FIFTEEN + 60: 12_300, NINE_FIFTEEN + 180: 12_200}
CALLS = {
    "compared": 3,
    "equal": 2,
    "within_tick": 0,
    "apart": 1,
    "fyers_only": 0,
    "archive_only": 0,
    "worst_paise": 200,
}


def candle_file(out, segment, name, instrument, closes):
    frames = tuple(
        CandleFrame(
            t * 1000,
            n,
            (FLAG_PRESENT,),
            *(((closes[t],),) * 4),
            (0,),
            (0,),
            *(((0.0,),) * 5),
        )
        for n, t in enumerate(sorted(closes))
    )
    header = CandleHeader(
        "1MIN", DAY.isoformat(), segment, "NSE", name, "fyers", (instrument,)
    )
    path = out / f"1MIN/{segment}/NSE/{name}/2026/2026-11-24.bin"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(encode(header, frames, Plain()))


def index_file(out, name, symbol, spot):
    candle_file(out, "INDEX", name, Instrument(symbol, "index", "", 0, ""), spot)


def fno_file(out, name, call):
    symbol = f"NSE:{name}26N2425000CE"
    option = Instrument(symbol, "option", "2026-11-24", 2_500_000, "CE")
    candle_file(out, "FNO", name, option, call)


def chain_file(out, call):
    nothing = Candle(0, 0, 0, 0, 0, 0)
    empty = Side(*(((0,),) * 7), *(((0.0,),) * 5))
    frames = tuple(
        ChainFrame(
            t * 1000,
            n,
            nothing,
            nothing,
            Side(
                (FLAG_PRESENT,),
                *(((call[t],),) * 4),
                (0,),
                (0,),
                *(((0.0,),) * 5),
            ),
            (2_500_000,),
            empty,
        )
        for n, t in enumerate(sorted(call))
    )
    header = ChainHeader(
        "1MIN",
        DAY.isoformat(),
        "NSE",
        "NIFTY",
        "2026-11-24",
        "fyers",
        "NSE:NIFTY50-INDEX",
        "NSE:INDIAVIX-INDEX",
        2_500_000,
    )
    path = out / "1MIN/CHAIN/NSE/NIFTY/2026/2026-11-24.bin"
    path.parent.mkdir(parents=True)
    path.write_bytes(encode_chain(header, frames, Plain()))


def test_the_checker_reports_minute_by_minute_agreement(tmp_path):
    archive = tmp_path / "ARCHIVE"
    archive_day(archive / "INDICES/NIFTY/2026-11-24.bin", SECONDS)
    out = tmp_path / "OHLC"
    index_file(out, "NIFTY", "NSE:NIFTY50-INDEX", SPOT)
    chain_file(out, CALL)
    fno_file(out, "NIFTY", {t: close + 1_000 for t, close in CALL.items()})
    report = check_day(out, archive, "NIFTY", DAY, Plain(), Plain())
    assert report["schema"] == 2 and report["expiry"] == "2026-11-24"
    assert report["fyers_expiry"] == "2026-11-24"
    assert report["spot"] == {
        "compared": 2,
        "equal": 1,
        "within_tick": 1,
        "apart": 0,
        "fyers_only": 1,
        "archive_only": 1,
        "worst_paise": 5,
    }
    assert report["options"]["2500000CE"] == CALLS
    assert report["options"]["2510000CE"]["fyers_only"] == 0
    assert report["options"]["2510000CE"]["archive_only"] == 3
    assert report["options_from"] == "CHAIN"


def test_an_underlying_not_written_as_a_chain_is_checked_from_its_fno_file(
    tmp_path,
):
    archive = tmp_path / "ARCHIVE"
    archive_day(archive / "INDICES/BANKNIFTY/2026-11-24.bin", SECONDS)
    out = tmp_path / "OHLC"
    index_file(out, "BANKNIFTY", "NSE:NIFTYBANK-INDEX", SPOT)
    fno_file(out, "BANKNIFTY", CALL)
    report = check_day(out, archive, "BANKNIFTY", DAY, Plain(), Plain())
    assert report["options"]["2500000CE"] == CALLS
    assert report["options"]["2510000CE"]["archive_only"] == 3
    assert (report["options_from"], report["fyers_expiry"]) == ("FNO", "2026-11-24")


def test_a_day_missing_on_either_side_is_named(tmp_path):
    with pytest.raises(ArchiveError, match="no archive day"):
        check_day(
            tmp_path / "OHLC", tmp_path / "ARCHIVE", "NIFTY", DAY, Plain(), Plain()
        )


def test_a_frame_that_does_not_decode_is_refused_and_counted(tmp_path):
    path = tmp_path / "ARCHIVE/INDICES/NIFTY/2026-11-24.bin"
    archive_day(path, SECONDS)
    data = path.read_bytes()
    bad = struct.pack("<I", 12) + struct.pack("<IQ", 1, NINE_FIFTEEN * 1000)
    path.write_bytes(data + bad)
    day = read_chain(path, Plain())
    assert (len(day.frames), day.refused) == (5, 1)


def test_a_corrupt_archive_file_is_named_not_a_crash(tmp_path):
    pytest.importorskip("compression.zstd")
    from tools.fyers.rawstore import Zstd

    path = tmp_path / "ARCHIVE/INDICES/NIFTY/2026-11-24.bin.zst"
    path.parent.mkdir(parents=True)
    path.write_bytes(b"\x28\xb5\x2f\xfd" + b"not zstd at all")
    with pytest.raises(ArchiveError, match="2026-11-24.bin.zst"):
        read_chain(path, Zstd())
