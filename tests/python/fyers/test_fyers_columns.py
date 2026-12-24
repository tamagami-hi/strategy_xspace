import math
import random

import pytest
from tools.fyers.answers import ApiError
from tools.fyers.candles import CandleError
from tools.fyers.columns import columns_of
from tools.fyers.kept import candle_rows

FULL = [
    "timestamp",
    "open",
    "high",
    "low",
    "close",
    "volume",
    "open_interest",
    "implied_volatility",
    "delta",
    "gamma",
    "theta",
    "vega",
]
START = 1_795_498_500


def full(stamp, close=250.05, volume=75, oi=1500, greeks=(17.84, 0.5, 0.1, -3.5, 4.2)):
    return [stamp, close, close + 1, close - 1, close, volume, oi, *greeks]


def body(rows, names=FULL):
    return {"s": "ok", "columns": names, "candles": rows}


def by_row(found):
    cells = [cell.tolist() for cell in found.cells]
    return [[t, *row] for t, *row in zip(found.stamps.tolist(), *cells, strict=True)]


def expected(answer):
    held = {}
    for row in candle_rows(answer):
        held.setdefault(row[0], row)
    return [held[stamp] for stamp in sorted(held)]


def test_an_answer_becomes_one_column_a_field_and_an_unknown_value_has_no_flag():
    dark = full(START + 60, greeks=(None, 0.5, None, None, None))
    found = columns_of(body([full(START), dark, full(START + 120, oi=None)]))
    assert found.stamps.tolist() == [START, START + 60, START + 120]
    flags, opened, high, low, close, volume, oi, iv, delta, *_ = found.cells
    assert flags.tolist() == [255, 1 | 2 | 4 | 16, 255 - 4]
    assert opened.tolist() == close.tolist() == [25_005] * 3
    assert (high[0], low[0]) == (25_105, 24_905)
    assert volume.tolist() == [75, 75, 75]
    assert oi.tolist() == [1500, 1500, 0]
    assert (iv.tolist(), delta.tolist()) == ([17.84, 0.0, 17.84], [0.5] * 3)


def test_a_live_answer_that_names_no_columns_gives_its_open_interest_and_no_greeks():
    live = {"s": "ok", "candles": [[START, 10, 11, 9, 10.5, 75, 900]]}
    spot = {"s": "ok", "candles": [[START, 10, 11, 9, 10.5, 75]]}
    assert by_row(columns_of(live)) == [
        [START, 7, 1000, 1100, 900, 1050, 75, 900, 0.0, 0.0, 0.0, 0.0, 0.0]
    ]
    assert by_row(columns_of(spot))[0][1] == 3


def test_a_candle_whose_price_is_not_whole_paise_is_left_out_and_the_rest_kept():
    rows = [full(START), full(START + 60, close=10.123), full(START + 120)]
    assert columns_of(body(rows)).stamps.tolist() == [START, START + 120]


def test_candles_out_of_order_are_sorted_and_the_first_of_a_minute_is_kept():
    rows = [
        full(START + 60, close=2.0),
        full(START, close=1.0),
        full(START + 60, close=3.0),
    ]
    found = columns_of(body(rows))
    assert found.stamps.tolist() == [START, START + 60]
    assert found.cells[4].tolist() == [100, 200]


@pytest.mark.parametrize(
    "answer",
    [
        body([[START, 1, 2]]),
        body([full(START), "x"]),
        body([[0, *full(START)[1:]]]),
        body([full(START)], [*FULL[:4], "close"]),
        body("rows"),
        body([full(START)], ["open", "close"]),
    ],
)
def test_a_malformed_answer_is_refused_as_every_other_writer_refuses_it(answer):
    with pytest.raises(ApiError) as theirs:
        candle_rows(answer)
    with pytest.raises(ApiError) as ours:
        columns_of(answer)
    assert str(ours.value) == str(theirs.value)


def test_an_answer_without_a_candle_gives_empty_columns():
    found = columns_of({"s": "no_data", "candles": []})
    assert len(found.stamps) == 0 and all(len(cell) == 0 for cell in found.cells)


def odd_value(chance, usual, others):
    return chance.choice(others) if chance.random() < 0.05 else usual


def random_answer(chance):
    names = chance.choice([FULL, FULL[:7], FULL[:6], None])
    width = len(names) if names else chance.choice([6, 7])
    odd = chance.random() < 0.7
    some = [None, 3, 7.0, -4, True, math.nan, math.inf, -0.0]
    rows = []
    for n in range(chance.randrange(1, 40)):
        price = chance.randrange(1, 90_000) / 20
        row = [START + 60 * n, price, price + 1, price - 1, price, 75, 1500]
        row += [chance.random() - 0.5 for _ in range(5)]
        if odd:
            row = [row[0], *(odd_value(chance, value, some) for value in row[1:])]
        rows.append(row[:width])
    if chance.random() < 0.2:
        chance.shuffle(rows)
    if chance.random() < 0.2:
        rows.append(list(rows[0]))
    if names == FULL and chance.random() < 0.3:
        rows = [[*row[:7], *[None] * 5] for row in rows]
    answer = {"s": "ok", "candles": rows}
    return answer | ({"columns": names} if names else {})


def outcome(read, answer):
    try:
        return repr(read(answer))
    except (CandleError, ValueError, OverflowError) as error:
        return type(error).__name__


def test_any_answer_gives_the_same_candles_as_the_reader_the_other_files_use():
    chance = random.Random(32)
    for _ in range(1_500):
        answer = random_answer(chance)
        ours = outcome(lambda a: by_row(columns_of(a)), answer)
        assert ours == outcome(expected, answer)
