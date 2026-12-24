from datetime import date, datetime

import pytest
from fyers_chains import DAY, NEAR, NIFTY, Plain, keep_chain, keep_expiries, keep_index
from fyers_wide import TODAY
from fyers_world import FIXTURES, at
from tools.fyers.cli import main
from tools.fyers.ist import IST
from tools.fyers.masters import NAMES
from tools.fyers.rawstore import Raw

NOW = datetime(2026, 12, 3, 9, 5, tzinfo=IST)
FAR = date(2026, 12, 8)
RANGE = ("--from", str(DAY), "--to", str(DAY))
FILE = f"1MIN/EXPIRY/NSE/NIFTY/2026/{DAY}/{FAR}.bin"


def no_network(*_):
    raise AssertionError("nothing may be called")


@pytest.fixture
def out(tmp_path):
    out = tmp_path / "data"
    raw = Raw(out, Plain())
    for name in NAMES:
        data = (FIXTURES / f"master_{name}.csv").read_bytes()
        raw.keep_file(f"masters/{TODAY}/{name}", ".csv", data)
    keep_index(raw, NIFTY, DAY, {at(DAY, 9, 15): 25_040.0})
    for expiry in (NEAR, FAR):
        keep_chain(raw, NIFTY, "NIFTY", expiry, [25_000, 25_050])
    keep_expiries(raw, NIFTY, [NEAR, FAR])
    return out


def run(out, *argv):
    said = []
    code = main(
        ["expiries", *argv],
        environ={"FYERS_OUT": str(out)},
        now=lambda: NOW,
        send=no_network,
        write=said.append,
        codec=Plain,
        candles=Plain,
    )
    return code, said


def test_the_command_writes_both_indices_and_asks_for_no_new_market_scan(out):
    code, said = run(out, *RANGE)
    assert code == 0
    assert (out / FILE).is_file()
    assert [line.split(":")[0] for line in said[:-1]] == [
        "1MIN EXPIRY NSE NIFTY",
        "1MIN EXPIRY BSE SENSEX",
    ]
    assert said[-1] == f"1 day files written under {out}/1MIN/EXPIRY"
    assert not (out / "candles.changed.json").exists()
    assert not (out / "1MIN/CHAIN").exists()


def test_one_underlying_alone_and_another_folder_for_the_files(out, tmp_path):
    into = tmp_path / "trial"
    argv = ("--underlying", "NIFTY", "--into", str(into), *RANGE)
    code, said = run(out, *argv)
    assert code == 0 and len(said) == 2
    assert (into / FILE).is_file()
    assert not (out / "1MIN").exists()


@pytest.mark.parametrize("name", ["BANKNIFTY", "RELIANCE", "nifty"])
def test_any_other_underlying_is_refused(out, name):
    code, said = run(out, "--underlying", name, *RANGE)
    assert code == 1
    assert said == [
        f"every expiry is kept for NIFTY and SENSEX alone (SRC-26), not {name}"
    ]
    assert not (out / "1MIN").exists()


def test_a_range_that_ends_before_it_begins_is_refused(out):
    code, said = run(out, "--from", "2026-11-27", "--to", "2026-11-26")
    assert (code, said) == (1, ["--from must not be after --to"])
