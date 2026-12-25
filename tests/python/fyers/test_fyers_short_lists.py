from datetime import date

import pytest
from fyers_short import MONTHS, OCT, SBIN, keep_list, short, whole
from test_fyers_cli import Plain
from tools.fyers.listed import Short, short_lists, sizes
from tools.fyers.rawstore import Raw


def lists_of(count: int, futures: int = 0) -> dict:
    options = [f"NSE:SBIN26OCT{700 + n}CE" for n in range(count)]
    return {"options": options, "futures": ["NSE:SBIN26OCTFUT"][:futures]}


def found(tmp_path, october: dict, stock: str = SBIN, others=whole) -> list[Short]:
    raw = Raw(tmp_path, Plain())
    for day in MONTHS:
        keep_list(raw, stock, day, october if day == OCT else others(stock, day))
    return short_lists(raw, sizes(raw))


def test_a_list_with_no_future_and_under_a_quarter_of_its_neighbours_is_short(tmp_path):
    assert found(tmp_path, short(SBIN, OCT)) == [Short(SBIN, OCT, 2, 13)]


@pytest.mark.parametrize(
    ("options", "futures", "is_short"),
    [(3, 0, True), (4, 0, False), (2, 1, False), (0, 1, False), (12, 0, False)],
)
def test_a_few_contracts_with_their_future_or_many_without_it_are_not_short(
    tmp_path, options, futures, is_short
):
    assert bool(found(tmp_path, lists_of(options, futures))) == is_short


@pytest.mark.parametrize("stock", ["NSE:NIFTYBANK-INDEX", "MCX:GOLD"])
def test_only_a_stock_s_lists_are_compared(tmp_path, stock):
    assert found(tmp_path, lists_of(1), stock) == []


def test_a_stock_with_one_list_alone_has_nothing_to_be_compared_with(tmp_path):
    raw = Raw(tmp_path, Plain())
    keep_list(raw, SBIN, OCT, lists_of(1))
    assert short_lists(raw, sizes(raw)) == []


def test_three_lists_on_each_side_are_the_neighbours_and_no_more(tmp_path):
    raw = Raw(tmp_path, Plain())
    days = [date(2026, month, 24) for month in range(1, 12)]
    for day in days:
        far = abs(day.month - 6) > 3
        keep_list(raw, SBIN, day, lists_of(400 if far else 20, 1))
    keep_list(raw, SBIN, days[5], lists_of(4))
    assert short_lists(raw, sizes(raw)) == [Short(SBIN, days[5], 4, 21)]


def test_a_short_neighbour_does_not_hide_a_short_list(tmp_path):
    raw = Raw(tmp_path, Plain())
    for day in MONTHS:
        lists = short(SBIN, day) if day in MONTHS[2:4] else whole(SBIN, day)
        keep_list(raw, SBIN, day, lists)
    assert [s.expiry for s in short_lists(raw, sizes(raw))] == list(MONTHS[2:4])


def test_the_first_list_is_the_one_judged_after_a_fuller_one_is_kept(tmp_path):
    raw = Raw(tmp_path, Plain())
    for day in MONTHS:
        lists = short(SBIN, day) if day == OCT else whole(SBIN, day)
        keep_list(raw, SBIN, day, lists)
    keep_list(raw, SBIN, OCT, whole(SBIN, OCT), "contracts-again")
    assert short_lists(raw, sizes(raw)) == [Short(SBIN, OCT, 2, 13)]
