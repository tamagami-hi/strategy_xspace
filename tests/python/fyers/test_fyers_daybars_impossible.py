from datetime import date

import pytest
from test_fyers_cli import Plain
from test_fyers_daybars import (
    ACC,
    KNOWN,
    NIFTY,
    SBIN,
    TCS,
    daily_answer,
    days,
    frame,
    minutes_file,
    nifty_day,
    read,
    said,
)
from tools.fyers.candles import CandleHeader, encode
from tools.fyers.daybars import FROM_MINUTES
from tools.fyers.dayfile import EMPTY, frames_of, write_bytes
from tools.fyers.ist import day_start

FIRST, SECOND = date(2024, 3, 27), date(2024, 3, 28)
YEAR = (date(2024, 1, 1), date(2024, 12, 31))
STOCKS = "1DAY/EQUITY/NSE/2024.bin"
INDEX = "1DAY/INDEX/NSE/NIFTY/2024.bin"
GOOD = (1000, 1040, 990, 1030)


def stocks_day(out, day, rows, listed=(ACC, TCS)):
    instruments = listed[: len(rows[0])]
    frames = [
        frame(
            day,
            n,
            (KNOWN,) * len(cells),
            *(tuple(cell[part] for cell in cells) for part in range(4)),
            (5,) * len(cells),
        )
        for n, cells in enumerate(rows)
    ]
    return minutes_file(out, "EQUITY/NSE", day, "EQUITY", "", instruments, frames)


def held_flags(out, name=STOCKS):
    header, frames = read(out / name)
    symbols = [item.symbol for item in header.instruments]
    return [dict(zip(symbols, f.flags)) for f in frames]


def left_out(symbol, day, prices, *faults):
    words = ", ".join(faults)
    return (
        f"{symbol} {day}: the bar built from its minutes ({prices} paise) is"
        f" impossible ({words}); left out as unknown"
    )


@pytest.mark.parametrize(
    ("minute", "faults"),
    [
        ((1000, 990, 980, 985), ["the high is below the open"]),
        ((985, 990, 980, 1000), ["the high is below the close"]),
        ((1000, 1040, 1010, 1030), ["the low is above the open"]),
        ((1030, 1040, 1010, 1000), ["the low is above the close"]),
        ((1000, 1040, -5, 1030), ["the low is below 0"]),
        (
            (1000, 990, 1010, 1000),
            [
                "the high is below the open",
                "the high is below the close",
                "the low is above the open",
                "the low is above the close",
            ],
        ),
    ],
)
def test_a_bar_of_impossible_minutes_is_left_out_and_named_with_its_reason(
    tmp_path, minute, faults
):
    stocks_day(tmp_path, FIRST, [(GOOD, GOOD)])
    stocks_day(tmp_path, SECOND, [(minute, GOOD)])
    lines, say = said()

    days(tmp_path, say)

    assert held_flags(tmp_path) == [
        {ACC.symbol: KNOWN, TCS.symbol: KNOWN},
        {ACC.symbol: 0, TCS.symbol: KNOWN},
    ]
    _, frames = read(tmp_path / STOCKS)
    assert (frames[1].open[0], frames[1].high[0], frames[1].volume[0]) == (0, 0, 0)
    open_, high, low, close = minute
    prices = f"open {open_}, high {high}, low {low}, close {close}"
    assert lines[0] == left_out(ACC.symbol, SECOND, prices, *faults)
    assert len(lines) == 2


def test_an_impossible_minute_inside_a_possible_day_leaves_the_day(tmp_path):
    stocks_day(tmp_path, FIRST, [(GOOD,), ((1000, 990, 985, 995),), (GOOD,)])
    lines, say = said()

    days(tmp_path, say)

    _, (bar,) = read(tmp_path / STOCKS)
    assert (bar.open, bar.high, bar.low, bar.close) == (
        (1000,),
        (1040,),
        (985,),
        (1030,),
    )
    assert lines == [f"{STOCKS}: 1 days, fyers 1MIN"]


def test_an_index_day_left_out_is_a_gap_in_its_year(tmp_path):
    nifty_day(tmp_path, FIRST, [GOOD])
    nifty_day(tmp_path, SECOND, [(1000, 990, 980, 985)])

    days(tmp_path)

    _, frames = read(tmp_path / INDEX)
    assert [f.timestamp_unix_ms for f in frames] == [day_start(FIRST) * 1000]


def test_a_year_whose_only_bar_is_impossible_is_not_written(tmp_path):
    nifty_day(tmp_path, FIRST, [(1000, 990, 980, 985)])
    lines, say = said()

    assert days(tmp_path, say).written == 0

    assert not (tmp_path / INDEX).exists()
    assert [line.split(":")[1] for line in lines] == ["NIFTY50-INDEX 2024-03-27"]


def test_neither_source_possible_leaves_the_day_unknown_and_says_both(tmp_path):
    impossible = (1000, 990, 980, 985)
    stocks_day(tmp_path, FIRST, [(impossible, GOOD)], (SBIN, TCS))
    daily_answer(tmp_path, SBIN.symbol, *YEAR, [(FIRST, 0, 0, 0, 10.35, 0)])
    lines, say = said()

    days(tmp_path, say)

    assert held_flags(tmp_path) == [{TCS.symbol: KNOWN}]
    named = [line for line in lines if line.startswith(SBIN.symbol)]
    assert ["FYERS' daily bar" in line for line in named] == [True, False]


def test_a_year_file_of_an_earlier_release_loses_its_impossible_bar(tmp_path):
    impossible = (1000, 990, 980, 985)
    stocks_day(tmp_path, FIRST, [(impossible, GOOD)])
    bars = {ACC.symbol: impossible, TCS.symbol: GOOD}
    order = sorted(bars)
    header = CandleHeader("1DAY", "2024", "EQUITY", "NSE", "", FROM_MINUTES, (ACC, TCS))
    table = {
        symbol: {day_start(FIRST): [KNOWN, *cell, 5, *EMPTY[6:]]}
        for symbol, cell in bars.items()
    }
    write_bytes(tmp_path / STOCKS, encode(header, frames_of(table, order), Plain()))

    outcome = days(tmp_path)

    assert (outcome.written, outcome.kept) == (1, 0)
    assert held_flags(tmp_path) == [{TCS.symbol: KNOWN}]
    assert days(tmp_path).kept == 1


def test_a_year_with_a_bar_left_out_is_not_written_again(tmp_path):
    nifty_day(tmp_path, FIRST, [GOOD])
    nifty_day(tmp_path, SECOND, [(1000, 990, 980, 985)])
    days(tmp_path)
    target = tmp_path / INDEX
    before = target.stat().st_mtime_ns

    outcome = days(tmp_path)

    assert (outcome.written, outcome.kept) == (0, 1)
    assert target.stat().st_mtime_ns == before
    assert read(target)[0].instruments == (NIFTY,)
