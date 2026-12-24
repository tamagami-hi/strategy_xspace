import json

import pytest
from fyers_chains import Plain, keep_index
from fyers_later import AFTER, FIRST, OCTOBER, SECOND, files_of, keep_stock
from fyers_wide import TODAY
from fyers_world import at
from test_fyers_cli import Run
from tools.fyers.rawstore import Raw

ACC, HCC = "NSE:ACC-EQ", "NSE:HCC-EQ"
DAYS = ("--from", f"{FIRST}", "--to", f"{AFTER}")
CHANGED = "candles.changed.json"


@pytest.fixture
def run(tmp_path):
    run = Run(tmp_path)
    run.masters()
    raw = Raw(run.out, Plain())
    for symbol, name in ((ACC, "ACC"), (HCC, "HCC")):
        keep_stock(raw, symbol, name, symbol)
    state = run.out / "_state"
    (state / "run.json").write_text(json.dumps({"date": f"{TODAY}"}))
    (state / "left-fno.txt").write_text(
        f"{ACC} {OCTOBER} {OCTOBER}\n{HCC} {OCTOBER} {OCTOBER}\n"
    )
    return run


def stocks(folder):
    return {name.split("/")[3] for name in files_of(folder)}


def test_stage_8_writes_the_stocks_the_top_up_found_and_marks_the_change(run):
    assert run("frames", "--stage", "8", *DAYS) == 0, run.text
    assert stocks(run.out) == {"ACC", "HCC"}
    assert run.lines[-1] == f"8 day files written under {run.out}/1MIN"
    assert json.loads((run.out / CHANGED).read_text())["stages"] == [8]


def test_no_stage_given_leaves_the_stocks_that_left_out(run):
    assert run("frames", *DAYS) == 0, run.text
    assert "ACC" not in stocks(run.out)


def test_one_underlying_alone(run):
    assert run("frames", "--stage", "8", "--underlying", "HCC", *DAYS) == 0, run.text
    assert stocks(run.out) == {"HCC"}


def test_an_underlying_none_of_the_stages_has_is_refused(run):
    assert run("frames", "--stage", "4", "--underlying", "ACC", *DAYS) == 1
    assert run.lines == ["no F&O underlying of stage 4 is named ACC"]
    assert not files_of(run.out)


def test_another_folder_takes_the_files_and_the_downloads_own_is_left_alone(
    run, tmp_path
):
    before = {p: p.stat().st_mtime_ns for p in run.out.rglob("*")}
    into = tmp_path / "trial"
    argv = ("--stage", "8", "--stage", "3", "--into", str(into), *DAYS)
    assert run("frames", *argv) == 0, run.text
    assert stocks(into) >= {"ACC", "HCC"}
    assert run.lines[-1].endswith(f"day files written under {into}/1MIN")
    assert not (into / CHANGED).exists()
    assert {p: p.stat().st_mtime_ns for p in run.out.rglob("*")} == before


def test_stage_8_before_the_top_up_has_looked_is_refused(run):
    (run.out / "_state" / "left-fno.txt").unlink()
    assert run("frames", "--stage", "8", *DAYS) == 1
    assert run.lines == [
        "no _state/left-fno.txt: run python -m tools.fyers topup --stage 8 first"
    ]


def test_the_newest_lists_bring_the_listings_since_the_run_date(run, tmp_path):
    raw = Raw(run.out, Plain())
    keep_index(raw, "NSE:ATOMBERG-EQ", SECOND, {at(SECOND, 9, 15): 10.0})
    assert run("frames", "--stage", "3", *DAYS) == 0, run.text
    held = files_of(run.out)[f"1MIN/EQUITY/NSE/2018/{SECOND}.bin"]
    assert b"NSE:ATOMBERG-EQ" in held
