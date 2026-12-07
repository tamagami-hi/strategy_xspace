import json
from datetime import date

import pytest
from fyers_chains import keep_contract, option_row
from fyers_wide import MASTERS, NIFTY_GAP, TODAY, world
from fyers_world import FIXTURES, at
from tools.fyers.backfill import Backfill
from tools.fyers.candles import (
    FLAG_PRESENT,
    FLAG_VOLUME,
    CandleError,
    decode,
)
from tools.fyers.client import FyersClient
from tools.fyers.credentials import Token
from tools.fyers.frames import write_frames
from tools.fyers.ist import day_end, day_start
from tools.fyers.ladder import STEPS
from tools.fyers.masters import parse
from tools.fyers.rawstore import Raw

TOKEN = Token("SPXXXXE7-100", "eyJ.access", None, None)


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


def test_a_day_without_any_answer_writes_no_file_and_india_vix_refused_writes_none(out):
    written = frames_of(out, date(2026, 11, 28), date(2026, 11, 29))
    assert written == 0
    frames_of(out, date(2026, 11, 26), date(2026, 11, 26))
    assert not (out / "1MIN/INDEX/NSE/INDIAVIX").exists()
    assert (out / "1MIN/INDEX/BSE/SENSEX/2026/2026-11-26.bin").is_file()


@pytest.mark.parametrize(
    ("stage", "underlying", "folder", "options", "future"),
    [
        (
            2,
            "NSE:NIFTYBANK-INDEX",
            "BANKNIFTY",
            ["NSE:BANKNIFTY26DEC50000CE", "NSE:BANKNIFTY26DEC50100PE"],
            "NSE:BANKNIFTY26DECFUT",
        ),
        (
            4,
            "NSE:SBIN-EQ",
            "SBIN",
            ["NSE:SBIN26DEC800CE", "NSE:SBIN26DEC810PE"],
            "NSE:SBIN26DECFUT",
        ),
    ],
)
def test_every_other_underlying_still_writes_its_all_strike_fno_day(
    tmp_path, stage, underlying, folder, options, future
):
    raw = Raw(tmp_path, Plain())
    day, expiry = date(2026, 11, 26), date(2026, 12, 29)
    window = (date(2026, 11, 2), expiry)
    for n, symbol in enumerate(options):
        row = option_row(at(day, 9, 15 + n), 100 + n)
        keep_contract(raw, underlying, expiry, symbol, window, [row])
    row = option_row(at(day, 9, 17), 900)[:7]
    keep_contract(raw, underlying, expiry, future, window, [row], "expired")
    args = (tmp_path, MASTERS, (stage,), STEPS[0], day, day, Plain(), lambda line: None)
    assert write_frames(raw, *args) == 1
    header, frames = read(tmp_path / f"1MIN/FNO/NSE/{folder}/2026/2026-11-26.bin")
    assert (header.segment, header.name) == ("FNO", folder)
    assert sorted(i.symbol for i in header.instruments) == sorted([*options, future])
    assert len(frames) == 3
    assert not (tmp_path / "1MIN/CHAIN").exists()
    assert not (tmp_path / "1MIN/FUTURES").exists()


def bse_index(token, symbol, name):
    session = "0915-1530|1815-1915:"
    return f"{token},{name},10,1,0.01,,{session},2026-12-03,,{symbol},12,10,{token},{name},{token},0,XX,,,0,0"


def with_bse_indices(*lines):
    text = (FIXTURES / "master_BSE_CM.csv").read_text() + "\n".join(lines) + "\n"
    return {**MASTERS, "BSE_CM": parse(text)}


def keep_one_minute(raw, symbol, day):
    body = {"s": "ok", "candles": [[at(day, 9, 15), 10.0, 11.0, 9.0, 10.5, 7]]}
    key = f"1MIN/history/{symbol}/{day_start(day)}-{day_end(day)}"
    raw.keep(key, json.dumps(body), "ok", 1)


def test_an_index_whose_master_name_has_a_space_is_written_under_a_safe_folder(
    tmp_path,
):
    masters = with_bse_indices(bse_index(99, "BSE:SMEIPO-INDEX", "SME IPO"))
    day = date(2026, 10, 14)
    raw = Raw(tmp_path, Plain())
    keep_one_minute(raw, "BSE:SMEIPO-INDEX", day)
    args = (tmp_path, masters, (2,), STEPS[0], day, day, Plain(), lambda line: None)
    assert write_frames(raw, *args) == 1
    header, frames = read(tmp_path / "1MIN/INDEX/BSE/SME_IPO/2026/2026-10-14.bin")
    assert (header.segment, header.exchange, header.name) == ("INDEX", "BSE", "SME IPO")
    assert [i.symbol for i in header.instruments] == ["BSE:SMEIPO-INDEX"]
    assert frames[0].close[0] == 1050


def test_two_names_that_would_share_one_folder_are_refused_before_any_is_written(
    tmp_path,
):
    masters = with_bse_indices(
        bse_index(98, "BSE:SMEANDIPO-INDEX", "SME&IPO"),
        bse_index(99, "BSE:SMEIPO-INDEX", "SME IPO"),
    )
    day = date(2026, 10, 14)
    raw = Raw(tmp_path, Plain())
    for symbol in ("BSE:SMEANDIPO-INDEX", "BSE:SMEIPO-INDEX"):
        keep_one_minute(raw, symbol, day)
    args = (tmp_path, masters, (2,), STEPS[0], day, day, Plain(), lambda line: None)
    with pytest.raises(CandleError, match=r"INDEX/BSE/SME_IPO.*SME&IPO.*SME IPO"):
        write_frames(raw, *args)
    assert not (tmp_path / "1MIN").exists()
