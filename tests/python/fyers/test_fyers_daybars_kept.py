from datetime import date

import pytest
from test_fyers_cli import Plain
from test_fyers_daybars import (
    KNOWN,
    RELIANCE,
    SBIN,
    daily_answer,
    days,
    frame,
    minutes_file,
    nifty_day,
    read,
    said,
)
from tools.fyers.candles import CandleHeader, encode
from tools.fyers.dayfile import EMPTY, frames_of, write_bytes
from tools.fyers.ist import day_start

FIRST, SECOND = date(2000, 3, 27), date(2000, 3, 28)
YEAR = (date(2000, 1, 1), date(2000, 12, 31))
STOCKS = "1DAY/EQUITY/NSE/2000.bin"
FINE = (9, 10, 8, 9.5, 7)
IMPOSSIBLE = (0, 0, 0, 10.35, 0)


def stock_days(out, symbol, rows, window=YEAR):
    daily_answer(out, symbol, *window, [(day, *row) for day, row in rows.items()])


def stored(open_, high, low, close, volume):
    prices = [round(price * 100) for price in (open_, high, low, close)]
    return [KNOWN, *prices, volume, *EMPTY[6:]]


def file_of_an_earlier_release(out, rows):
    listed = {RELIANCE.symbol: RELIANCE, SBIN.symbol: SBIN}
    order = sorted(rows)
    header = CandleHeader(
        "1DAY",
        "2000",
        "EQUITY",
        "NSE",
        "",
        "fyers 1D",
        tuple(listed[symbol] for symbol in order),
    )
    table = {
        symbol: {day_start(day): stored(*row) for day, row in rows[symbol].items()}
        for symbol in order
    }
    write_bytes(out / STOCKS, encode(header, frames_of(table, order), Plain()))


def closes(out):
    header, frames = read(out / STOCKS)
    symbols = [item.symbol for item in header.instruments]
    return [
        {s: close for s, flag, close in zip(symbols, f.flags, f.close) if flag}
        for f in frames
    ]


def unreadable(path):
    path.unlink()
    path.mkdir()


def untouched(target):
    return target.read_bytes(), target.stat().st_mtime_ns, target.stat().st_ino


def test_a_stock_whose_daily_candles_arrive_on_held_days_is_added(tmp_path):
    stock_days(tmp_path, RELIANCE.symbol, {FIRST: FINE, SECOND: FINE})
    days(tmp_path)
    stock_days(tmp_path, SBIN.symbol, {SECOND: (20, 21, 19, 20.5, 3)})

    outcome = days(tmp_path)

    assert (outcome.written, outcome.kept) == (1, 0)
    assert closes(tmp_path) == [
        {RELIANCE.symbol: 950},
        {RELIANCE.symbol: 950, SBIN.symbol: 2050},
    ]
    assert days(tmp_path).kept == 1


def test_a_stock_bar_dropped_as_impossible_on_a_held_day_leaves_the_file(tmp_path):
    rows = {
        RELIANCE.symbol: {FIRST: FINE, SECOND: FINE},
        SBIN.symbol: {FIRST: FINE, SECOND: IMPOSSIBLE},
    }
    for symbol, of_symbol in rows.items():
        stock_days(tmp_path, symbol, of_symbol)
    file_of_an_earlier_release(tmp_path, rows)

    outcome = days(tmp_path)

    assert (outcome.written, outcome.kept) == (1, 0)
    assert closes(tmp_path) == [
        {RELIANCE.symbol: 950, SBIN.symbol: 950},
        {RELIANCE.symbol: 950},
    ]
    assert days(tmp_path).kept == 1


def test_the_minutes_stand_in_for_a_bar_dropped_on_a_held_day(tmp_path):
    rows = {RELIANCE.symbol: {FIRST: FINE}, SBIN.symbol: {FIRST: IMPOSSIBLE}}
    for symbol, of_symbol in rows.items():
        stock_days(tmp_path, symbol, of_symbol)
    file_of_an_earlier_release(tmp_path, rows)
    minute = frame(FIRST, 0, (KNOWN,), (1000,), (1040,), (990,), (1030,), (5,))
    minutes_file(tmp_path, "EQUITY/NSE", FIRST, "EQUITY", "", (SBIN,), [minute])

    outcome = days(tmp_path)

    assert (outcome.written, outcome.kept) == (1, 0)
    assert closes(tmp_path) == [{RELIANCE.symbol: 950, SBIN.symbol: 1030}]
    assert read(tmp_path / STOCKS)[0].source == "fyers 1D+1MIN"


def test_a_daily_candle_answered_again_with_other_values_is_written(tmp_path):
    stock_days(tmp_path, RELIANCE.symbol, {FIRST: FINE, SECOND: FINE})
    days(tmp_path)
    later = (SECOND, date(2001, 3, 28))
    stock_days(tmp_path, RELIANCE.symbol, {SECOND: (9, 10, 8, 9.5, 8)}, later)

    outcome = days(tmp_path)

    assert (outcome.written, outcome.kept) == (1, 0)
    assert [f.volume for f in read(tmp_path / STOCKS)[1]] == [(7,), (8,)]
    assert days(tmp_path).kept == 1


def test_a_minute_day_after_the_daily_candles_is_added(tmp_path):
    stock_days(tmp_path, RELIANCE.symbol, {FIRST: FINE})
    days(tmp_path)
    minute = frame(SECOND, 0, (KNOWN,), (900,), (1000,), (800,), (910,), (5,))
    minutes_file(tmp_path, "EQUITY/NSE", SECOND, "EQUITY", "", (RELIANCE,), [minute])

    outcome = days(tmp_path)

    assert (outcome.written, outcome.kept) == (1, 0)
    assert closes(tmp_path) == [{RELIANCE.symbol: 950}, {RELIANCE.symbol: 910}]


def test_an_unchanged_year_is_kept_without_reading_a_minute_file(tmp_path):
    minute = frame(FIRST, 0, (KNOWN,), (900,), (1000,), (800,), (900,), (5,))
    stocks = minutes_file(
        tmp_path, "EQUITY/NSE", FIRST, "EQUITY", "", (RELIANCE,), [minute]
    )
    stock_days(tmp_path, RELIANCE.symbol, {FIRST: FINE, SECOND: FINE})
    index = nifty_day(tmp_path, FIRST, [(20, 20, 20, 20)])
    assert days(tmp_path).written == 2
    targets = [tmp_path / STOCKS, tmp_path / "1DAY/INDEX/NSE/NIFTY/2000.bin"]
    assert [read(t)[0].source for t in targets] == ["fyers 1D", "fyers 1MIN"]
    before = [untouched(target) for target in targets]
    unreadable(stocks)
    unreadable(index)
    lines, say = said()

    outcome = days(tmp_path, say)

    assert (outcome.written, outcome.kept, lines) == (0, 2, [])
    assert [untouched(target) for target in targets] == before
    with pytest.raises(IsADirectoryError):
        days(tmp_path, again=True)


def test_an_unchanged_year_of_both_sources_is_not_written_again(tmp_path):
    stock_days(tmp_path, RELIANCE.symbol, {FIRST: FINE})
    minute = frame(SECOND, 0, (KNOWN,), (900,), (1000,), (800,), (900,), (5,))
    minutes_file(tmp_path, "EQUITY/NSE", SECOND, "EQUITY", "", (RELIANCE,), [minute])
    days(tmp_path)
    target = tmp_path / STOCKS
    assert read(target)[0].source == "fyers 1D+1MIN"
    before = untouched(target)
    lines, say = said()

    outcome = days(tmp_path, say)

    assert (outcome.written, outcome.kept, lines) == (0, 1, [])
    assert untouched(target) == before
