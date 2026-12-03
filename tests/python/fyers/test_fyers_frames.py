import sys
from datetime import date
from pathlib import Path

import pytest
from fyers_wide import GAPPY, MASTERS, NIFTY_GAP, TODAY, world
from fyers_world import at
from tools.fyers.backfill import Backfill
from tools.fyers.candles import FLAG_OI, FLAG_PRESENT, FLAG_VOLUME, decode
from tools.fyers.client import FyersClient
from tools.fyers.credentials import Token
from tools.fyers.frames import write_frames
from tools.fyers.ladder import STEPS
from tools.fyers.rawstore import Raw

TOKEN = Token("SPXXXXE7-100", "eyJ.access", None, None)
TICKVAULT = Path.home() / "PROJECTS" / "market_data_dwndr" / "backend"


class Plain:
    suffix = ""

    def compress(self, data):
        return data

    def decompress(self, data):
        return data


class Direct:
    def run(self, call):
        return call()


@pytest.fixture
def out(tmp_path):
    client = FyersClient(world().send, TOKEN, Direct())
    Backfill(client, Raw(tmp_path, Plain()), tmp_path, MASTERS, lambda line: None).run(
        (1,), STEPS[:1], TODAY
    )
    return tmp_path


def frames_of(out, first, last):
    return write_frames(
        Raw(out, Plain()),
        out,
        MASTERS,
        (1,),
        STEPS[0],
        first,
        last,
        Plain(),
        lambda line: None,
    )


def read(path):
    return decode(path.read_bytes(), Plain())


def test_an_index_day_is_one_file_of_its_minutes(out):
    frames_of(out, date(2026, 10, 14), date(2026, 10, 14))
    header, frames = read(out / "1MIN/INDEX/NSE/NIFTY/2026/2026-10-14.bin")
    assert (
        header.timeframe,
        header.period,
        header.segment,
        header.exchange,
        header.name,
    ) == (
        "1MIN",
        "2026-10-14",
        "INDEX",
        "NSE",
        "NIFTY",
    )
    assert [i.symbol for i in header.instruments] == ["NSE:NIFTY50-INDEX"]
    assert len(frames) == 374
    assert NIFTY_GAP * 1000 not in {f.timestamp_unix_ms for f in frames}
    first = frames[0]
    assert first.timestamp_unix_ms == at(date(2026, 10, 14), 9, 15) * 1000
    assert (first.open[0], first.high[0], first.low[0], first.close[0]) == (
        1000,
        1100,
        900,
        1050,
    )
    assert first.flags[0] == FLAG_PRESENT | FLAG_VOLUME
    assert [f.sequence for f in frames[:3]] == [0, 1, 2]


def test_an_fno_day_holds_every_contract_that_traded_it(out):
    frames_of(out, date(2026, 11, 26), date(2026, 11, 26))
    header, frames = read(out / "1MIN/FNO/NSE/NIFTY/2026/2026-11-26.bin")
    by_symbol = {i.symbol: i for i in header.instruments}
    assert set(by_symbol) == {
        "NSE:NIFTY26D0125000CE",
        "NSE:NIFTY26D0125000PE",
        "NSE:NIFTY26D0125100CE",
        "NSE:NIFTY26D0125100PE",
        "NSE:NIFTY2612925000CE",
        "NSE:NIFTY2612925000PE",
        "NSE:NIFTY26DECFUT",
    }
    gappy = by_symbol[GAPPY]
    assert (gappy.kind, gappy.expiry, gappy.strike_paise, gappy.side) == (
        "option",
        "2026-12-01",
        2_510_000,
        "CE",
    )
    future = by_symbol["NSE:NIFTY26DECFUT"]
    assert (future.kind, future.expiry, future.strike_paise, future.side) == (
        "future",
        "2026-12-29",
        0,
        "",
    )
    assert len(frames) == 375
    column = [i.symbol for i in header.instruments].index(GAPPY)
    noon = next(
        f for f in frames if f.timestamp_unix_ms == at(date(2026, 11, 26), 12, 0) * 1000
    )
    assert noon.flags[column] == 0
    assert (noon.open[column], noon.close[column]) == (0, 0)
    assert frames[0].flags[column] == FLAG_PRESENT | FLAG_VOLUME | FLAG_OI
    assert frames[0].oi[column] == 1500


def test_a_day_without_any_answer_writes_no_file_and_india_vix_refused_writes_none(out):
    written = frames_of(out, date(2026, 11, 28), date(2026, 11, 29))
    assert written == 0
    frames_of(out, date(2026, 11, 26), date(2026, 11, 26))
    assert not (out / "1MIN/INDEX/NSE/INDIAVIX").exists()
    assert (out / "1MIN/INDEX/BSE/SENSEX/2026/2026-11-26.bin").is_file()


def test_writing_again_gives_the_same_bytes_and_leaves_no_spill(out):
    frames_of(out, date(2026, 11, 26), date(2026, 11, 26))
    path = out / "1MIN/FNO/NSE/NIFTY/2026/2026-11-26.bin"
    once = path.read_bytes()
    frames_of(out, date(2026, 11, 26), date(2026, 11, 26))
    assert path.read_bytes() == once
    assert not list((out / "_state").glob("spill*/**/*.jsonl"))


@pytest.mark.skipif(not TICKVAULT.is_dir(), reason="tickvault's repository is not here")
def test_tickvaults_scanner_counts_the_written_frames(out):
    sys.path.insert(0, str(TICKVAULT))
    try:
        from app.bin_codec import scan
    finally:
        sys.path.remove(str(TICKVAULT))
    frames_of(out, date(2026, 11, 26), date(2026, 11, 26))
    found = scan.scan_frames(out / "1MIN/FNO/NSE/NIFTY/2026/2026-11-26.bin")
    assert (found.frames, found.truncated) == (375, False)
