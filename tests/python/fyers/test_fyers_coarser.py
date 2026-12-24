import json
from datetime import date

import pytest
from fyers_chains import NIFTY, Plain, keep
from fyers_later import files_of, written
from fyers_wide import TODAY
from fyers_world import at
from test_fyers_cli import Run
from tools.fyers.candles import decode
from tools.fyers.ist import day_start
from tools.fyers.ladder import STEPS
from tools.fyers.rawstore import Raw

SBIN, RELIANCE = "NSE:SBIN-EQ", "NSE:RELIANCE-EQ"
DAY = date(2020, 8, 10)
FIRST_MINUTE = at(DAY, 9, 38)
WINDOW = (date(2020, 8, 1), date(2020, 8, 31))
RANGE = ("--from", f"{WINDOW[0]}", "--to", f"{WINDOW[1]}")
THREE = next(s for s in STEPS if s.name == "3MIN")


def keep_coarse(raw, step, symbol, stamps, end=FIRST_MINUTE - 1, endpoint="history"):
    rows = [[t, 10.0, 11.0, 9.0, 10.5, 75] for t in stamps]
    key = f"{step}/{endpoint}/{symbol}/{day_start(date(2020, 5, 3))}-{end}"
    keep(raw, key, {"s": "ok", "candles": rows})


def read(path):
    return decode(path.read_bytes(), Plain())


def test_a_coarser_cash_day_holds_the_candles_before_the_minutes_begin(tmp_path):
    raw = Raw(tmp_path, Plain())
    stamps = [at(DAY, 9, 30), at(DAY, 9, 33), at(DAY, 9, 36)]
    keep_coarse(raw, "3MIN", SBIN, stamps)
    assert written(tmp_path, (3,), WINDOW, step=THREE) == 1
    header, frames = read(tmp_path / f"3MIN/EQUITY/NSE/2020/{DAY}.bin")
    assert (header.timeframe, header.segment, header.period) == (
        "3MIN",
        "EQUITY",
        f"{DAY}",
    )
    assert [i.symbol for i in header.instruments] == [SBIN]
    assert [f.timestamp_unix_ms // 1000 for f in frames] == stamps[:2]
    assert (frames[0].open, frames[0].volume) == ((1000,), (75,))


def test_a_candle_that_ends_as_the_minutes_begin_is_kept(tmp_path):
    raw = Raw(tmp_path, Plain())
    keep_coarse(raw, "3MIN", SBIN, [at(DAY, 9, 33)], end=at(DAY, 9, 36) - 1)
    keep_coarse(raw, "3MIN", RELIANCE, [at(DAY, 9, 33)], end=at(DAY, 9, 35) - 1)
    assert written(tmp_path, (3,), WINDOW, step=THREE) == 1
    header, _ = read(tmp_path / f"3MIN/EQUITY/NSE/2020/{DAY}.bin")
    assert [i.symbol for i in header.instruments] == [SBIN]


def test_an_answer_that_only_repeats_the_first_minute_writes_no_file(tmp_path):
    raw = Raw(tmp_path, Plain())
    keep_coarse(raw, "3MIN", SBIN, [at(DAY, 9, 36)])
    assert written(tmp_path, (3,), WINDOW, step=THREE) == 0
    assert not files_of(tmp_path)


@pytest.fixture
def run(tmp_path):
    run = Run(tmp_path)
    run.masters()
    raw = Raw(run.out, Plain())
    for symbol in (SBIN, NIFTY):
        keep_coarse(raw, "3MIN", symbol, [at(DAY, 9, 30)])
    state = run.out / "_state"
    (state / "run.json").write_text(json.dumps({"date": f"{TODAY}"}))
    return run


def test_a_coarser_step_writes_cash_alone_when_no_stage_is_given(run):
    assert run("frames", "--step", "3MIN", *RANGE) == 0, run.text
    assert set(files_of(run.out)) == {f"3MIN/EQUITY/NSE/2020/{DAY}.bin"}


@pytest.mark.parametrize("stage", ["1", "2", "4"])
def test_a_coarser_step_of_an_index_a_chain_or_a_future_is_refused(run, stage):
    argv = ("--step", "3MIN", "--stage", "3", "--stage", stage, *RANGE)
    assert run("frames", *argv) == 1
    said = (
        "a coarser step is written for stage 3 alone: a run would take a coarser CHAIN "
        "file, and a coarser INDEX file would add its days to a run's list"
    )
    assert run.lines == [said]
    assert not files_of(run.out)
