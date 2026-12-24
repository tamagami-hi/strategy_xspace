import json
from datetime import date

import pytest
from fyers_chains import Plain, keep, span
from fyers_later import files_of
from fyers_wide import TODAY
from test_fyers_cli import Run
from tools.fyers.candles import FLAG_PRESENT, FLAG_VOLUME, decode
from tools.fyers.ist import day_start
from tools.fyers.rawstore import Raw

SBIN, RELIANCE = "NSE:SBIN-EQ", "NSE:RELIANCE-EQ"
BANK = "NSE:NIFTYBANK-INDEX"
FYERS_HOUR = 5 * 3600 + 30 * 60


def month(year, number, close=10.5, high=11.0):
    stamp = day_start(date(year, number, 1)) + FYERS_HOUR
    return [stamp, 10.0, high, 9.0, close, 75]


def keep_months(raw, symbol, first, last, rows, endpoint="history"):
    key = f"1MONTH/{endpoint}/{symbol}/{span(first, last)}"
    keep(raw, key, {"s": "ok", "candles": rows})


@pytest.fixture
def run(tmp_path):
    run = Run(tmp_path)
    run.masters()
    (run.out / "_state").mkdir()
    (run.out / "_state" / "run.json").write_text(json.dumps({"date": f"{TODAY}"}))
    return run


def read(path):
    return decode(path.read_bytes(), Plain())


def test_a_years_months_are_one_file_with_a_frame_a_month(run):
    raw = Raw(run.out, Plain())
    first, second = date(2006, 7, 20), date(2007, 7, 20)
    keep_months(raw, SBIN, first, second, [month(2006, 7), month(2006, 8, 10.25)])
    keep_months(raw, RELIANCE, first, second, [month(2006, 8), month(2007, 1)])
    assert run("months") == 0, run.text
    assert set(files_of(run.out)) == {
        "1MONTH/EQUITY/NSE/2006.bin",
        "1MONTH/EQUITY/NSE/2007.bin",
    }
    header, frames = read(run.out / "1MONTH/EQUITY/NSE/2006.bin")
    assert (header.timeframe, header.period, header.segment, header.source) == (
        "1MONTH",
        "2006",
        "EQUITY",
        "fyers 1M",
    )
    assert [i.symbol for i in header.instruments] == [RELIANCE, SBIN]
    assert [f.timestamp_unix_ms // 1000 for f in frames] == [
        day_start(date(2006, 7, 1)),
        day_start(date(2006, 8, 1)),
    ]
    known = FLAG_PRESENT | FLAG_VOLUME
    assert [f.flags for f in frames] == [(0, known), (known, known)]
    assert frames[1].close == (1050, 1025)
    assert run.lines[-1] == f"2 year files written under {run.out}/1MONTH"


def test_an_indexs_months_go_to_its_own_folder_and_a_month_kept_twice_is_one(run):
    raw = Raw(run.out, Plain())
    for first, last in ((2004, 2005), (2005, 2006)):
        window = (date(first, 7, 2), date(last, 7, 1))
        keep_months(raw, BANK, *window, [month(2005, 7)])
    assert run("months") == 0, run.text
    header, frames = read(run.out / "1MONTH/INDEX/NSE/BANKNIFTY/2005.bin")
    assert (header.name, header.instruments[0].kind, len(frames)) == (
        "BANKNIFTY",
        "index",
        1,
    )


def test_an_impossible_month_is_named_and_left_out(run):
    rows = [month(2006, 7, high=9.5), month(2006, 8)]
    raw = Raw(run.out, Plain())
    keep_months(raw, SBIN, date(2006, 1, 1), date(2006, 12, 31), rows)
    assert run("months") == 0
    _, frames = read(run.out / "1MONTH/EQUITY/NSE/2006.bin")
    assert len(frames) == 1
    assert run.lines[0] == (
        "NSE:SBIN-EQ 2006-07: FYERS' monthly bar (open 1000, high 950, low 900, "
        "close 1050 paise) is impossible; left out as unknown"
    )


def test_another_folder_for_the_files_leaves_the_downloads_own_alone(run, tmp_path):
    raw = Raw(run.out, Plain())
    window = (date(2006, 1, 1), date(2006, 12, 31))
    keep_months(raw, SBIN, *window, [month(2006, 8)])
    into = tmp_path / "trial"
    assert run("months", "--into", str(into)) == 0
    assert set(files_of(into)) == {"1MONTH/EQUITY/NSE/2006.bin"}
    assert not files_of(run.out)
    assert not (run.out / "candles.changed.json").exists()
