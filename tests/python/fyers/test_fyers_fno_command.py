import gc
from datetime import date, datetime

import pytest
from fyers_chains import Plain
from fyers_fno import CRUDE, MON, NEAR, TUE, bank, day_files, option
from fyers_wide import TODAY
from fyers_world import FIXTURES, at
from tools.fyers.cli import main
from tools.fyers.fno_command import part_of_run
from tools.fyers.ist import IST
from tools.fyers.masters import NAMES
from tools.fyers.rawstore import Raw

NOW = datetime(2026, 12, 25, 1, 0, tzinfo=IST)
RANGE = ("--from", f"{MON}", "--to", f"{TUE}")
BANKNIFTY = f"1MIN/FNO/NSE/BANKNIFTY/2026/{MON}.bin"


def no_network(*_):
    raise AssertionError("nothing may be called")


@pytest.fixture
def out(tmp_path):
    out = tmp_path / "data"
    raw = bank(out)
    for name in NAMES:
        path = FIXTURES / f"master_{name}.csv"
        if path.is_file():
            raw.keep_file(f"masters/{TODAY}/{name}", ".csv", path.read_bytes())
    for underlying, symbol in (
        ("NSE:RELIANCE-EQ", "NSE:RELIANCE26NOV1500CE"),
        ("BSE:RELIANCE-A", "BSE:RELIANCE26NOV1500CE"),
        (CRUDE, "MCX:CRUDEOIL26NOV5500CE"),
    ):
        option(raw, NEAR, symbol, [at(MON, 9, 15)], underlying=underlying)
    return out


def run(out, *argv):
    said, levels = [], []

    def candles(level=None):
        levels.append(level)
        return Plain()

    code = main(
        ["fno", *argv],
        environ={"FYERS_OUT": str(out)},
        now=lambda: NOW,
        send=no_network,
        write=said.append,
        codec=Plain,
        candles=candles,
    )
    return code, said, levels


def names_in(out):
    return sorted({"/".join(name.split("/")[2:4]) for name in day_files(out)})


EVERY = ("--exchange", "NSE", "--exchange", "BSE", "--exchange", "MCX")


def test_commodities_are_written_only_when_their_exchange_is_asked(out):
    code, _, _ = run(out, *RANGE)
    assert code == 0
    assert names_in(out) == ["BSE/RELIANCE", "NSE/BANKNIFTY", "NSE/RELIANCE"]


@pytest.mark.parametrize(
    ("symbol", "name", "folder"),
    [("NSE:RAYMOND-BE", "RAYMOND", "RAYMOND"), ("NSE:M&MFIN-EQ", "M&MFIN", "M_MFIN")],
)
def test_a_stock_that_left_is_asked_by_its_name_without_its_series(
    out, symbol, name, folder
):
    contract, day = f"NSE:{name}19MAY800CE", date(2019, 5, 30)
    raw, window = Raw(out, Plain()), (date(2019, 2, 20), day)
    option(raw, day, contract, [at(day, 9, 15)], window, underlying=symbol)
    argv = ("--exchange", "NSE", "--underlying", name)
    code, said, _ = run(out, *argv, "--from", "2018-10-10", "--to", "2026-12-24")
    assert code == 0 and names_in(out) == [f"NSE/{folder}"]
    assert said[-1].startswith("1 day files written")


def test_every_underlying_with_a_contract_answer_is_written(out):
    code, said, levels = run(out, *RANGE, *EVERY)
    assert code == 0 and levels == [9]
    every = ["BSE/RELIANCE", "MCX/CRUDEOIL", "NSE/BANKNIFTY", "NSE/RELIANCE"]
    assert names_in(out) == every
    assert said[-1] == f"5 day files written under {out}/1MIN, 0 left as they were"
    assert not (out / "candles.changed.json").exists()


@pytest.mark.parametrize(
    ("narrow", "found"),
    [
        (["--exchange", "BSE"], ["BSE/RELIANCE"]),
        (["--exchange", "MCX"], ["MCX/CRUDEOIL"]),
        (["--underlying", "RELIANCE"], ["BSE/RELIANCE", "NSE/RELIANCE"]),
        (["--underlying", "RELIANCE", "--exchange", "NSE"], ["NSE/RELIANCE"]),
    ],
)
def test_an_exchange_or_an_underlying_alone(out, narrow, found):
    assert run(out, *RANGE, *narrow)[0] == 0
    assert names_in(out) == found


def test_several_names_in_one_call_and_one_of_which_nothing_is_kept(out):
    names = ("RELIANCE", "NOPE", "BANKNIFTY")
    argv = [word for name in names for word in ("--underlying", name)]
    code, said, _ = run(out, *RANGE, "--exchange", "NSE", *argv)
    assert code == 0
    assert names_in(out) == ["NSE/BANKNIFTY", "NSE/RELIANCE"]
    assert said[0] == "no contract answer is kept for NOPE on NSE"


def test_another_folder_for_the_files_and_the_records(out, tmp_path):
    into = tmp_path / "staging"
    argv = ("--into", str(into), "--underlying", "BANKNIFTY", *RANGE)
    code, said, _ = run(out, *argv)
    assert code == 0 and (into / BANKNIFTY).is_file()
    assert (into / "_state/fno/NSE/BANKNIFTY/2026.json").is_file()
    assert not (out / "1MIN").exists() and not (out / "_state/fno").exists()
    assert said[-1] == f"2 day files written under {into}/1MIN, 0 left as they were"


def test_the_parts_share_the_work_out_and_leave_nothing(out):
    code = [run(out, *RANGE, *EVERY, "--part", f"{n}/3")[0] for n in (1, 2, 3)]
    assert code == [0, 0, 0]
    assert len(names_in(out)) == 4
    held = [
        part_of_run(n, 3)("NSE:SBIN-EQ", year) for n in (1, 2, 3) for year in (1, 2)
    ]
    assert sum(held) == 2 and held[0:2] != [True, True]


def test_a_part_does_not_take_what_another_part_writes(out):
    run(out, *RANGE, "--part", "1/2")
    first = set(day_files(out))
    _, said, _ = run(out, *RANGE, "--part", "2/2")
    assert first and set(day_files(out)) > first
    assert not [line for line in said if "up to date" in line]


@pytest.mark.parametrize(
    ("argv", "why"),
    [
        (["--from", "2026-11-27", "--to", "2026-11-26"], "--from must not be after"),
        (
            [*RANGE, "--underlying", "NOPE"],
            "no contract answer is kept for NOPE on NSE or BSE",
        ),
        ([*RANGE, "--part", "5/4"], "--part is K/N"),
        ([*RANGE, "--part", "half"], "--part is K/N"),
    ],
)
def test_what_cannot_be_done_is_refused_and_nothing_written(out, argv, why):
    code, said, _ = run(out, *argv)
    assert code == 1 and said[-1].startswith(why)
    assert not (out / "1MIN").exists()


def test_the_collector_works_again_when_the_run_ends(out):
    run(out, *RANGE)
    assert gc.isenabled()
