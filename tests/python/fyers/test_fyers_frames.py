import json
import sys
from datetime import date
from pathlib import Path

import pytest
from fyers_wide import GAPPY, MASTERS, NIFTY_GAP, TODAY, world
from fyers_world import FIXTURES, at
from tools.fyers.backfill import Backfill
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
    decode,
)
from tools.fyers.client import FyersClient
from tools.fyers.credentials import Token
from tools.fyers.frames import write_frames
from tools.fyers.ist import day_end, day_start
from tools.fyers.ladder import SAFETY_FLOOR, STEPS, window_start
from tools.fyers.masters import parse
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
    every = FLAG_PRESENT | FLAG_VOLUME | FLAG_OI | FLAG_IV | FLAG_DELTA
    assert frames[0].flags[column] == every | FLAG_GAMMA | FLAG_THETA | FLAG_VEGA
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


def test_iv_and_the_greeks_reach_the_frames_with_their_own_flags(tmp_path):
    from fyers_world import at as minute_at
    from tools.fyers.candles import (
        FLAG_DELTA,
        FLAG_GAMMA,
        FLAG_IV,
        FLAG_THETA,
        FLAG_VEGA,
    )

    greeks = FLAG_IV | FLAG_DELTA | FLAG_GAMMA | FLAG_THETA | FLAG_VEGA
    wide = world()
    quiet = minute_at(date(2026, 11, 26), 10, 0)
    wide.greekless.add(quiet)
    client = FyersClient(wide.send, TOKEN, Direct())
    Backfill(client, Raw(tmp_path, Plain()), tmp_path, MASTERS, lambda line: None).run(
        (1,), STEPS[:1], TODAY
    )
    frames_of(tmp_path, date(2026, 11, 26), date(2026, 11, 26))
    header, frames = read(tmp_path / "1MIN/FNO/NSE/NIFTY/2026/2026-11-26.bin")
    order = [i.symbol for i in header.instruments]
    option, future = order.index(GAPPY), order.index("NSE:NIFTY26DECFUT")
    first = frames[0]
    assert first.flags[option] & greeks == greeks
    assert (first.iv[option], first.delta[option], first.gamma[option]) == (
        17.84,
        0.5127,
        0.0006,
    )
    assert (first.theta[option], first.vega[option]) == (-38.52, 4.21)
    assert first.flags[future] & greeks == 0
    still = next(f for f in frames if f.timestamp_unix_ms == quiet * 1000)
    assert still.flags[option] & FLAG_PRESENT and still.flags[option] & greeks == 0
    assert still.iv[option] == 0.0


def test_an_answer_with_greeks_is_preferred_to_one_without(out, tmp_path_factory):
    source = Raw(out, Plain())
    greek = next(
        e
        for e in source.entries()
        if f"/{GAPPY}/" in e["key"] and "expired-greeks" in e["key"]
    )
    plain = greek["key"].replace("expired-greeks", "expired")
    body = json.loads(source.text(greek["key"]))
    stripped = {
        **body,
        "columns": body["columns"][:7],
        "candles": [r[:7] for r in body["candles"]],
    }
    fresh = tmp_path_factory.mktemp("kept_before_greeks")
    raw = Raw(fresh, Plain())
    raw.keep(plain, json.dumps(stripped), "ok", len(body["candles"]))
    raw.keep(greek["key"], json.dumps(body), "ok", len(body["candles"]))
    frames_of(fresh, date(2026, 11, 26), date(2026, 11, 26))
    header, frames = read(fresh / "1MIN/FNO/NSE/NIFTY/2026/2026-11-26.bin")
    column = [i.symbol for i in header.instruments].index(GAPPY)
    assert frames[0].iv[column] == 17.84
    assert [i.symbol for i in header.instruments].count(GAPPY) == 1


def greeks_entry(raw):
    return next(
        e
        for e in raw.entries()
        if f"/{GAPPY}/" in e["key"] and "expired-greeks" in e["key"]
    )


def test_a_symbol_with_greeks_in_one_window_and_plain_in_another_writes_both(
    out, tmp_path_factory
):
    source = Raw(out, Plain())
    greek = greeks_entry(source)
    head, window = greek["key"].rsplit("/", 1)
    start = int(window.split("-")[0])
    earlier = f"{window_start(STEPS[0], start - 1, SAFETY_FLOOR)}-{start - 1}"
    august = at(date(2026, 8, 20), 10, 0)
    plain = {
        "s": "ok",
        "columns": ["timestamp", "open", "high", "low", "close", "volume"],
        "candles": [[august, 10.0, 11.0, 9.0, 10.5, 75]],
    }
    refusal = {"s": "refused", "code": -50, "message": "Invalid input"}
    fresh = tmp_path_factory.mktemp("greeks_in_one_window")
    raw = Raw(fresh, Plain())
    raw.keep(greek["key"], source.text(greek["key"]), "ok", greek["candles"])
    raw.keep(f"{head}/{earlier}", json.dumps(refusal), "refused", 0)
    plain_key = f"{head.replace('expired-greeks', 'expired')}/{earlier}"
    raw.keep(plain_key, json.dumps(plain), "ok", 1)
    frames_of(fresh, date(2026, 8, 20), date(2026, 11, 26))
    for day, iv in ((date(2026, 8, 20), 0.0), (date(2026, 11, 26), 17.84)):
        header, frames = read(fresh / f"1MIN/FNO/NSE/NIFTY/2026/{day}.bin")
        column = [i.symbol for i in header.instruments].index(GAPPY)
        assert frames[0].flags[column] & FLAG_PRESENT and frames[0].iv[column] == iv


def test_an_answer_the_frames_cannot_read_is_refused_with_a_message(out):
    raw = Raw(out, Plain())
    entry = greeks_entry(raw)
    body = json.loads(raw.text(entry["key"]))
    body["candles"][0] = body["candles"][0][:3]
    raw.keep(entry["key"], json.dumps(body), "ok", len(body["candles"]))
    said = []
    day = date(2026, 11, 26)
    args = (out, MASTERS, (1,), STEPS[0], day, day, Plain(), said.append)
    write_frames(raw, *args)
    assert any(entry["key"] in line and "refused" in line for line in said)
    header, _ = read(out / "1MIN/FNO/NSE/NIFTY/2026/2026-11-26.bin")
    assert GAPPY not in [i.symbol for i in header.instruments]
    assert "NSE:NIFTY26D0125000CE" in [i.symbol for i in header.instruments]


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
