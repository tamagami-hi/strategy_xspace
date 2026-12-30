import json
from datetime import date

import pytest
from fyers_chains import (
    VIX,
    Plain,
    keep_contract,
    keep_expiries,
    keep_index,
    option_row,
)
from fyers_later import (
    AFTER,
    FIRST,
    NOVEMBER,
    OCTOBER,
    SECOND,
    files_of,
    keep_stock,
    written,
)
from fyers_moved import keep_masters, master_row
from fyers_wide import MASTERS
from fyers_world import at

from tools.fyers.chainfile import decode_chain
from tools.fyers.later import LEFT_STAGE, Later
from tools.fyers.rawstore import Raw

ACC, HCC = "NSE:ACC-EQ", "NSE:HCC-EQ"
LEFT = Later(MASTERS, (ACC, HCC))
CHAIN = f"1MIN/CHAIN/NSE/ACC/2018/{FIRST}.bin"


@pytest.fixture
def out(tmp_path):
    raw = Raw(tmp_path, Plain())
    for symbol, name in ((ACC, "ACC"), (HCC, "HCC")):
        keep_stock(raw, symbol, name, symbol)
    assert eight(tmp_path) == 8
    return tmp_path


def eight(out, window=(FIRST, AFTER), **options):
    return written(out, (LEFT_STAGE,), window, later=LEFT, **options)


def test_a_second_run_writes_only_what_is_new(out):
    before = files_of(out)
    lines = []
    assert eight(out, say=lines.append) == 0
    assert lines == [
        "1MIN CHAIN NSE ACC: 4 day files were up to date",
        "1MIN CHAIN NSE HCC: 4 day files were up to date",
    ]
    assert files_of(out) == before


def test_a_new_answer_writes_its_stock_again_and_no_other(out):
    rows = [option_row(at(SECOND, 9, 15), 5.0)]
    window = (FIRST, OCTOBER)
    raw = Raw(out, Plain())
    keep_contract(raw, ACC, OCTOBER, "NSE:ACC18OCT720CE", window, rows)
    lines = []
    assert eight(out, say=lines.append) == 4
    assert lines[-1] == "1MIN CHAIN NSE HCC: 4 day files were up to date"


def test_a_missing_file_is_written_again(out):
    held = (out / CHAIN).read_bytes()
    (out / CHAIN).unlink()
    assert eight(out) == 4
    assert (out / CHAIN).read_bytes() == held


def test_the_days_topped_up_after_its_last_expiry_change_nothing(out):
    raw = Raw(out, Plain())
    for symbol in (VIX, ACC, HCC):
        keep_index(raw, symbol, NOVEMBER, {at(NOVEMBER, 9, 15): 20.0})
    assert eight(out) == 0


def test_a_wider_range_than_the_one_recorded_is_written(tmp_path):
    keep_stock(Raw(tmp_path, Plain()), ACC, "ACC", ACC)
    acc = Later(MASTERS, (ACC,))
    only = (LEFT_STAGE,)
    assert written(tmp_path, only, (FIRST, FIRST), later=acc) == 2
    assert written(tmp_path, only, (FIRST, AFTER), later=acc) == 4
    assert written(tmp_path, only, (FIRST, FIRST), later=acc) == 0


def test_the_records_go_with_the_files_into_another_folder(out, tmp_path_factory):
    into = tmp_path_factory.mktemp("trial")
    assert eight(out, into=into) == 8
    record = json.loads((into / "_state/left/NSE/ACC.json").read_text())
    assert (record["from"], record["to"], record["files"]) == (
        f"{FIRST}",
        f"{OCTOBER}",
        4,
    )
    assert eight(out, into=into) == 0


def test_a_master_that_moves_its_contracts_writes_the_stock_again(out):
    before, moved = Raw(out, Plain()), date(2018, 10, 26)
    keep_masters(before, [master_row("NSE:ACC18OCT700CE", moved)])
    lines = []
    assert eight(out, say=lines.append) == 4
    assert lines[-1] == "1MIN CHAIN NSE HCC: 4 day files were up to date"
    header, _ = decode_chain((out / CHAIN).read_bytes(), Plain())
    assert header.expiry_date == f"{moved}"
    record = json.loads((out / "_state/left/NSE/ACC.json").read_text())
    assert f"{OCTOBER}" not in record["answers"]["expiries"]
    assert eight(out) == 0


def test_so_does_one_that_moves_a_single_contract(out):
    days = {"700CE": date(2018, 10, 26), "710CE": OCTOBER}
    rows = [master_row(f"NSE:ACC18OCT{name}", day) for name, day in days.items()]
    keep_masters(Raw(out, Plain()), rows)
    held = (out / CHAIN).read_bytes()
    assert eight(out) == 4
    assert (out / CHAIN).read_bytes() != held
    assert eight(out) == 0


def test_a_narrower_range_is_current_beside_a_date_that_is_no_expiry(out):
    gone = date(2018, 10, 26)
    raw = Raw(out, Plain())
    keep_expiries(raw, ACC, [OCTOBER, gone, NOVEMBER], (OCTOBER, NOVEMBER))
    window = (date(2018, 9, 1), NOVEMBER)
    for symbol, expiry, day in (
        ("NSE:ACC18O26700CE", gone, FIRST),
        ("NSE:ACC18NOV700CE", NOVEMBER, gone),
    ):
        rows = [option_row(at(day, 9, 15), 5.0)]
        keep_contract(raw, ACC, expiry, symbol, (window[0], expiry), rows)
    assert eight(out) > 0
    record = json.loads((out / "_state/left/NSE/ACC.json").read_text())
    assert f"{gone}" not in record["answers"]["expiries"]
    assert eight(out, (FIRST, SECOND)) == 0
