import json
from datetime import date

import pytest
from fyers_chains import Plain, keep_contract, keep_expiries, keep_index, option_row
from fyers_fno import (
    BANK,
    FRI,
    MON,
    NEAR,
    OCTOBER,
    TUE,
    WED,
    bank,
    day_files,
    fno,
    future,
    option,
    path_of,
    read_day,
    symbols,
)
from fyers_world import at
from tools.fyers.candles import CandleError, Instrument
from tools.fyers.fnorecords import Range
from tools.fyers.rawstore import Raw


@pytest.fixture
def banked(tmp_path):
    bank(tmp_path)
    return tmp_path


def test_a_day_holds_every_expiry_and_the_futures_of_one_underlying(banked):
    outcome, said, _ = fno(banked)
    assert day_files(banked) == [
        f"1MIN/FNO/NSE/BANKNIFTY/2026/{day}.bin" for day in (MON, TUE, WED, FRI)
    ]
    header, frames = read_day(banked, TUE)
    assert (header.schema_version, header.segment, header.name) == (
        2,
        "FNO",
        "BANKNIFTY",
    )
    assert header.period == "2026-11-24" and header.source == "fyers"
    assert header.instruments == (
        Instrument(
            "NSE:BANKNIFTY26D0350000PE", "option", "2026-12-03", 5_000_000, "PE"
        ),
        Instrument(
            "NSE:BANKNIFTY26NOV50000CE", "option", "2026-11-26", 5_000_000, "CE"
        ),
        Instrument("NSE:BANKNIFTY26NOVFUT", "future", "2026-11-26", 0, ""),
    )
    assert [frame.flags for frame in frames] == [(0, 255, 7), (255, 0, 0)]
    assert frames[0].close == (0, 10_100, 500_100)
    assert frames[1].iv == (17.84, 0.0, 0.0)
    assert outcome.written == 4
    assert said[-1].startswith(
        "1MIN FNO NSE BANKNIFTY 2026: 4 day files written from 3 answers, 8 candles"
    )


def test_an_underlying_without_a_spot_or_a_place_in_the_masters_is_written(tmp_path):
    raw = Raw(tmp_path, Plain())
    for underlying, symbol in (
        ("BSE:RELIANCE-A", "BSE:RELIANCE26NOV1500CE"),
        ("NSE:ACC-EQ", "NSE:ACC26NOV1500CE"),
        ("NSE:M&M-EQ", "NSE:M&M26NOV1500CE"),
    ):
        option(raw, NEAR, symbol, [at(MON, 9, 15)], underlying=underlying)
    fno(tmp_path)
    assert day_files(tmp_path) == [
        f"1MIN/FNO/{place}/2026/{MON}.bin"
        for place in ("BSE/RELIANCE", "NSE/ACC", "NSE/M_M")
    ]
    header, _ = read_day(tmp_path, MON, "NSE/M_M")
    assert header.name == "M&M"
    assert header.instruments[0].strike_paise == 150_000


def test_two_underlyings_of_one_folder_stop_the_run_before_a_file_is_written(tmp_path):
    raw = Raw(tmp_path, Plain())
    for underlying in ("NSE:ACC-EQ", "NSE:ACC-BE"):
        option(raw, NEAR, "NSE:ACC26NOV1500CE", [at(MON, 9, 15)], underlying=underlying)
    with pytest.raises(CandleError, match="NSE:ACC-BE and NSE:ACC-EQ"):
        fno(tmp_path)
    assert day_files(tmp_path) == []


def test_a_stock_of_two_series_is_no_clash_when_one_has_no_contract(tmp_path):
    raw = Raw(tmp_path, Plain())
    keep_index(raw, "NSE:ACC-BE", MON, {at(MON, 9, 15): 1500.0})
    symbol = "NSE:ACC26NOV1500CE"
    option(raw, NEAR, symbol, [at(MON, 9, 15)], underlying="NSE:ACC-EQ")
    fno(tmp_path)
    assert day_files(tmp_path) == [f"1MIN/FNO/NSE/ACC/2026/{MON}.bin"]


def test_only_the_asked_days_are_written(banked):
    fno(banked, window=Range(TUE, WED))
    assert day_files(banked) == [
        f"1MIN/FNO/NSE/BANKNIFTY/2026/{day}.bin" for day in (TUE, WED)
    ]


def test_an_answer_across_two_years_gives_each_year_its_days(tmp_path):
    raw = Raw(tmp_path, Plain())
    old, new, expiry = date(2025, 12, 31), date(2026, 1, 1), date(2026, 1, 29)
    stamps = [at(old, 15, 29), at(new, 9, 15)]
    window = (date(2025, 11, 1), expiry)
    option(raw, expiry, "NSE:BANKNIFTY26JAN50000CE", stamps, window)
    fno(tmp_path, window=Range(date(2025, 1, 1), date(2026, 12, 31)))
    assert day_files(tmp_path) == [
        "1MIN/FNO/NSE/BANKNIFTY/2025/2025-12-31.bin",
        "1MIN/FNO/NSE/BANKNIFTY/2026/2026-01-01.bin",
    ]


def test_a_symbol_that_names_no_strike_is_kept_with_its_strike_unknown(tmp_path):
    raw = Raw(tmp_path, Plain())
    option(raw, NEAR, "NSE:BANKNIFTY26NOV50000CE_OLD", [at(MON, 9, 15)])
    fno(tmp_path)
    header, _ = read_day(tmp_path, MON)
    assert header.instruments == (
        Instrument("NSE:BANKNIFTY26NOV50000CE_OLD", "option", "2026-11-26", 0, ""),
    )


def test_a_contract_kept_under_two_expiries_is_one_instrument(tmp_path):
    raw = Raw(tmp_path, Plain())
    early, late = date(2023, 6, 28), date(2023, 6, 29)
    symbol, window = "NSE:BANKNIFTY23JUN44000CE", (date(2023, 6, 1), late)
    for expiry in (late, early):
        option(raw, expiry, symbol, [at(early, 9, 15)], (window[0], expiry))
    fno(tmp_path, window=Range(date(2023, 1, 1), date(2023, 12, 31)))
    header, frames = read_day(tmp_path, early)
    assert header.instruments == (
        Instrument(symbol, "option", "2023-06-28", 4_400_000, "CE"),
    )
    assert len(frames) == 1


def keep_live(raw, stamps, window, price):
    more = {"endpoint": "history-oi", "price": price}
    future(raw, date(2026, 12, 29), "NSE:BANKNIFTY26DECFUT", stamps, window, **more)


def test_a_live_futures_candles_before_the_last_roll_are_left_out(tmp_path):
    raw = bank(tmp_path)
    window = (date(2026, 9, 1), date(2026, 12, 2))
    keep_live(raw, [at(MON, 9, 15), at(FRI, 9, 15)], window, 4000.0)
    older = (date(2026, 5, 24), date(2026, 8, 31))
    keep_live(raw, [at(date(2026, 8, 3), 9, 15)], older, 3000.0)
    _, _, read = fno(tmp_path)
    assert "BANKNIFTY26DECFUT" not in symbols(tmp_path, MON)
    assert "BANKNIFTY26DECFUT" in symbols(tmp_path, FRI)
    assert not path_of(tmp_path, date(2026, 8, 3)).exists()
    assert len([file for file in read if "DECFUT" in file]) == 1


def test_a_kept_futures_own_expiry_is_a_roll_when_no_list_is_kept(tmp_path):
    raw = Raw(tmp_path, Plain())
    future(raw, NEAR, "NSE:BANKNIFTY26NOVFUT", [at(MON, 9, 15)])
    window = (date(2026, 9, 1), date(2026, 12, 2))
    keep_live(raw, [at(MON, 9, 15), at(FRI, 9, 15)], window, 4000.0)
    fno(tmp_path)
    assert symbols(tmp_path, MON) == ["BANKNIFTY26NOVFUT"]
    assert symbols(tmp_path, FRI) == ["BANKNIFTY26DECFUT"]


def test_an_answer_asked_again_for_its_greeks_takes_the_place_of_the_others(tmp_path):
    raw = Raw(tmp_path, Plain())
    keep_expiries(raw, BANK, [NEAR])
    first, second = "NSE:BANKNIFTY26NOV50000CE", "NSE:BANKNIFTY26NOV50000PE"
    window, stamp = (date(2026, 11, 2), NEAR), at(MON, 9, 15)
    plain = [option_row(stamp, 100.0)[:7]]
    for symbol, again in (
        (first, [option_row(stamp, 101.0)]),
        (second, [option_row(stamp, 102.0)[:7]]),
    ):
        keep_contract(raw, BANK, NEAR, symbol, window, plain, "expired")
        endpoint = "expired-greeks-again"
        keep_contract(raw, BANK, NEAR, symbol, window, again, endpoint)
    _, _, read = fno(tmp_path)
    _, (frame,) = read_day(tmp_path, MON)
    assert (frame.close, frame.iv) == ((10_100, 10_000), (17.84, 0.0))
    assert len(read) == len(set(read))


def test_where_two_answers_hold_a_minute_the_one_kept_first_is_written(tmp_path):
    raw = Raw(tmp_path, Plain())
    symbol, stamp = "NSE:BANKNIFTY26NOV50000CE", at(MON, 9, 15)
    option(raw, NEAR, symbol, [stamp], (MON, MON), price=100.0)
    option(raw, NEAR, symbol, [stamp, stamp + 60], (MON, NEAR), price=200.0)
    fno(tmp_path)
    _, frames = read_day(tmp_path, MON)
    assert [frame.close for frame in frames] == [(10_000,), (20_100,)]


def test_candles_past_the_memory_limit_give_the_same_files(banked, tmp_path):
    small, large = tmp_path / "small", tmp_path / "large"
    fno(banked, into=small, hold_bytes=1)
    fno(banked, into=large)
    assert day_files(small) == day_files(large) != []
    for name in day_files(small):
        assert (small / name).read_bytes() == (large / name).read_bytes()
    assert not list((small / "_state").rglob("*.cells"))


def test_an_answer_that_cannot_be_read_is_named_and_the_rest_written(banked):
    raw = Raw(banked, Plain())
    keys = [entry["key"] for entry in raw.entries() if entry["key"].startswith("1MIN")]
    raw.keep(keys[0], json.dumps({"s": "ok", "candles": [[1, 2]]}), "ok", 1)
    (banked / "_raw" / raw.done[keys[1]]["file"]).unlink()
    _, said, _ = fno(banked)
    assert any(line.startswith(f"refused {keys[0]}: ") for line in said)
    assert any(line.startswith(f"missing {keys[1]}: ") for line in said)
    assert symbols(banked, MON) == ["BANKNIFTY26NOVFUT"]


def test_the_expiries_fyers_lists_move_a_roll_no_kept_future_shows(tmp_path):
    raw = Raw(tmp_path, Plain())
    keep_expiries(raw, BANK, [], (OCTOBER, NEAR))
    keep_live(raw, [at(MON, 9, 15), at(FRI, 9, 15)], (MON, date(2026, 12, 2)), 4000.0)
    fno(tmp_path)
    assert day_files(tmp_path) == [f"1MIN/FNO/NSE/BANKNIFTY/2026/{FRI}.bin"]


def test_one_underlying_alone(banked):
    raw = Raw(banked, Plain())
    symbol = "NSE:ACC26NOV1500CE"
    option(raw, NEAR, symbol, [at(MON, 9, 15)], underlying="NSE:ACC-EQ")
    fno(banked, only="NSE:ACC-EQ")
    assert day_files(banked) == [f"1MIN/FNO/NSE/ACC/2026/{MON}.bin"]
