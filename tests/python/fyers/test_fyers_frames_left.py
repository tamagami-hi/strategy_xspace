import pytest
from fyers_chains import Plain, keep_index, read_chain_day
from fyers_later import (
    AFTER,
    FIRST,
    OCTOBER,
    SECOND,
    cash_row,
    files_of,
    future_row,
    keep_stock,
    masters_with,
    written,
)
from fyers_wide import MASTERS
from fyers_world import at
from tools.fyers.candles import decode
from tools.fyers.later import LEFT_STAGE, Later
from tools.fyers.rawstore import Raw

ACC, SBIN = "NSE:ACC-EQ", "NSE:SBIN-EQ"
RAYMOND, RAYMOND_BE = "NSE:RAYMOND-EQ", "NSE:RAYMOND-BE"
EIGHT = (LEFT_STAGE,)
FILES = {
    f"1MIN/{segment}/NSE/ACC/2018/{day}.bin"
    for segment in ("CHAIN", "FUTURES")
    for day in (FIRST, SECOND)
}


def left(*symbols):
    return Later(MASTERS, symbols)


def said():
    lines = []
    return lines, lines.append


def test_a_stock_that_left_gets_the_files_stage_4_would_write_were_it_still_listed(
    tmp_path,
):
    out = tmp_path / "out"
    keep_stock(Raw(out, Plain()), ACC, "ACC", ACC)
    held = masters_with(
        [cash_row("22", ACC)], (future_row("90001", "NSE:ACC26DECFUT", "ACC", "22"),)
    )
    assert written(out, (4,), masters=held, into=tmp_path / "listed") == 4
    assert written(out, EIGHT, later=left(ACC), into=tmp_path / "left") == 4
    files = files_of(tmp_path / "left")
    assert set(files) == FILES
    assert files == files_of(tmp_path / "listed")


def test_its_cash_candle_is_the_spot_and_its_strikes_and_future_are_its_own(tmp_path):
    keep_stock(Raw(tmp_path, Plain()), ACC, "ACC", ACC)
    written(tmp_path, EIGHT, later=left(ACC))
    header, frames = read_chain_day(tmp_path, "NSE", "ACC", FIRST)
    assert (header.underlying, header.expiry_date) == ("ACC", f"{OCTOBER}")
    assert (header.spot_symbol, header.atm_strike_paise) == (ACC, 70_000)
    assert [f.spot.close for f in frames] == [70_000, 70_200]
    assert frames[0].strikes == (69_000, 70_000, 71_000)
    path = tmp_path / f"1MIN/FUTURES/NSE/ACC/2018/{FIRST}.bin"
    futures, _ = decode(path.read_bytes(), Plain())
    assert [i.symbol for i in futures.instruments] == ["NSE:ACC18OCTFUT"]


def test_a_stock_now_in_the_be_series_takes_the_spot_from_the_series_it_traded_in(
    tmp_path,
):
    raw = Raw(tmp_path, Plain())
    keep_stock(raw, RAYMOND_BE, "RAYMOND", RAYMOND)
    keep_index(raw, RAYMOND_BE, AFTER, {at(AFTER, 9, 15): 1.0})
    assert written(tmp_path, EIGHT, later=left(RAYMOND_BE)) == 4
    header, frames = read_chain_day(tmp_path, "NSE", "RAYMOND", FIRST)
    assert (header.underlying, header.spot_symbol) == ("RAYMOND", RAYMOND)
    assert (header.atm_strike_paise, frames[0].spot.close) == (70_000, 70_000)


def test_a_day_both_series_have_takes_the_series_its_contracts_are_kept_under(tmp_path):
    raw = Raw(tmp_path, Plain())
    keep_stock(raw, RAYMOND_BE, "RAYMOND", RAYMOND)
    keep_index(raw, RAYMOND_BE, SECOND, {at(SECOND, 9, 15): 690.0})
    written(tmp_path, EIGHT, later=left(RAYMOND_BE))
    header, frames = read_chain_day(tmp_path, "NSE", "RAYMOND", SECOND)
    assert (header.spot_symbol, header.atm_strike_paise) == (RAYMOND_BE, 69_000)
    assert frames[1].spot.flags == 0


def test_a_folder_a_stock_in_fno_today_holds_is_left_to_it_and_named(tmp_path):
    out = tmp_path / "out"
    raw = Raw(out, Plain())
    keep_stock(raw, SBIN, "SBIN", SBIN)
    keep_stock(raw, "NSE:SBIN-BE", "SBIN", SBIN)
    lines, say = said()
    both = (4, LEFT_STAGE)
    assert written(out, (4,), into=tmp_path / "before") == 4
    assert written(out, both, later=left("NSE:SBIN-BE"), into=tmp_path / "a", say=say)
    assert files_of(tmp_path / "a") == files_of(tmp_path / "before")
    assert (
        "CHAIN/NSE/SBIN holds NSE:SBIN-EQ; the files of NSE:SBIN-BE are not written"
        in lines
    )


def test_a_stock_that_came_back_has_the_same_files_from_either_stage(tmp_path):
    out = tmp_path / "out"
    keep_stock(Raw(out, Plain()), SBIN, "SBIN", SBIN)
    assert written(out, (4,), into=tmp_path / "back") == 4
    assert written(out, EIGHT, later=left(SBIN), into=tmp_path / "left") == 4
    assert files_of(tmp_path / "left") == files_of(tmp_path / "back")


def test_the_days_after_its_last_expiry_are_not_read_or_named(tmp_path):
    keep_stock(Raw(tmp_path, Plain()), ACC, "ACC", ACC)
    lines, say = said()
    written(tmp_path, EIGHT, later=left(ACC), say=say)
    assert lines == ["1MIN CHAIN NSE ACC: 11 answers"]


@pytest.mark.parametrize("numbers", [(1, 2, 3, 4), (4,)])
def test_the_other_stages_do_not_write_it(tmp_path, numbers):
    keep_stock(Raw(tmp_path, Plain()), ACC, "ACC", ACC)
    written(tmp_path, numbers, later=left(ACC))
    assert not [name for name in files_of(tmp_path) if "/ACC/" in name]
