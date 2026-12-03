from datetime import date
from decimal import Decimal

import pytest
from tools.fyers.ist import windows
from tools.fyers.planner import (
    NIFTY,
    SENSEX,
    active_future,
    estimate,
    expiry_windows,
    future_windows,
    monthly_code,
    option_parts,
    option_windows,
    pick_contracts,
    spot_windows,
    vix_windows,
    weekly_code,
)

SEP_1 = date(2026, 9, 1)
NOV_30 = date(2026, 11, 30)


def test_windows_cover_the_range_in_spans_of_whole_days_without_overlap():
    assert windows(date(2026, 8, 18), NOV_30, 100) == [
        (date(2026, 8, 18), date(2026, 11, 25)),
        (date(2026, 11, 26), NOV_30),
    ]
    assert windows(SEP_1, SEP_1, 100) == [(SEP_1, SEP_1)]


def test_the_spot_starts_two_weeks_early_so_the_first_expiry_has_a_close_before_it():
    assert spot_windows(SEP_1, NOV_30) == [
        (date(2026, 8, 18), date(2026, 11, 25)),
        (date(2026, 11, 26), NOV_30),
    ]
    assert vix_windows(SEP_1, NOV_30) == [(SEP_1, NOV_30)]


def test_expiry_dates_are_asked_beyond_the_range_to_find_the_next_future():
    assert expiry_windows(SEP_1, NOV_30) == [(date(2026, 8, 18), date(2027, 1, 4))]


@pytest.mark.parametrize(
    ("day", "code"),
    [
        (date(2020, 1, 8), "20108"),
        (date(2020, 10, 8), "20O08"),
        (date(2020, 11, 5), "20N05"),
        (date(2020, 12, 10), "20D10"),
        (date(2023, 8, 11), "23811"),
    ],
)
def test_weekly_codes_follow_fyers_symbology(day, code):
    assert weekly_code(day) == code


def test_monthly_codes_follow_fyers_symbology():
    assert monthly_code(date(2025, 3, 27)) == "25MAR"
    assert monthly_code(date(2023, 8, 31)) == "23AUG"


@pytest.mark.parametrize(
    ("symbol", "underlying", "expiry", "parts"),
    [
        ("NSE:NIFTY2010811000CE", NIFTY, date(2020, 1, 8), (Decimal(11000), "CE")),
        ("NSE:NIFTY20O0811000CE", NIFTY, date(2020, 10, 8), (Decimal(11000), "CE")),
        ("NSE:NIFTY20D1025000CE", NIFTY, date(2020, 12, 10), (Decimal(25000), "CE")),
        ("BSE:SENSEX2381161000CE", SENSEX, date(2023, 8, 11), (Decimal(61000), "CE")),
        ("NSE:NIFTY25MAR23000CE", NIFTY, date(2025, 3, 27), (Decimal(23000), "CE")),
        ("NSE:NIFTY20OCT11000PE", NIFTY, date(2020, 10, 29), (Decimal(11000), "PE")),
    ],
)
def test_option_symbols_from_the_docs_give_their_strike_and_side(
    symbol, underlying, expiry, parts
):
    assert option_parts(symbol, underlying, expiry) == parts


@pytest.mark.parametrize(
    "symbol",
    [
        "NSE:NIFTYNXT502010811000CE",
        "NSE:NIFTY2011511000CE",
        "BSE:NIFTY2010811000CE",
        "NSE:NIFTY20108NaNCE",
        "NSE:NIFTY2010811000XX",
        "NSE:NIFTY20JANFUT",
    ],
)
def test_other_symbols_are_not_taken_for_the_expirys_options(symbol):
    assert option_parts(symbol, NIFTY, date(2020, 1, 8)) is None


def chain(strikes, expiry_code="26901"):
    return [
        f"NSE:NIFTY{expiry_code}{s}{side}" for s in strikes for side in ("PE", "CE")
    ]


def test_the_strikes_nearest_the_reference_are_picked_by_listed_order():
    strikes = [24800, 24900, 24950, 25000, 25050, 25100, 25200, 25400]
    picked = pick_contracts(
        chain(strikes), NIFTY, date(2026, 9, 1), Decimal("25012.4"), 2
    )
    assert picked == [
        f"NSE:NIFTY26901{s}{side}"
        for s in (24900, 24950, 25000, 25050, 25100)
        for side in ("CE", "PE")
    ]


def test_a_reference_between_two_strikes_takes_the_lower_on_a_tie():
    picked = pick_contracts(
        chain([24950, 25000, 25050]), NIFTY, date(2026, 9, 1), Decimal(25025), 0
    )
    assert picked == ["NSE:NIFTY2690125000CE", "NSE:NIFTY2690125000PE"]


def test_near_the_end_of_the_listed_strikes_fewer_are_picked():
    picked = pick_contracts(
        chain([25000, 25050]), NIFTY, date(2026, 9, 1), Decimal(25000), 15
    )
    assert len(picked) == 4


def test_a_strike_listed_on_one_side_only_gives_that_side():
    symbols = [
        "NSE:NIFTY2690125000CE",
        "NSE:NIFTY2690125000PE",
        "NSE:NIFTY2690125050CE",
    ]
    picked = pick_contracts(symbols, NIFTY, date(2026, 9, 1), Decimal(25040), 1)
    assert picked == [
        "NSE:NIFTY2690125000CE",
        "NSE:NIFTY2690125000PE",
        "NSE:NIFTY2690125050CE",
    ]


def test_each_options_expiry_covers_the_days_it_is_the_nearest_from_the_last_expiry():
    expiries = [
        date(2026, 8, 25),
        date(2026, 9, 1),
        date(2026, 9, 8),
        date(2026, 9, 15),
    ]
    assert option_windows(expiries, SEP_1, date(2026, 9, 10)) == [
        (date(2026, 9, 1), (SEP_1, date(2026, 9, 1))),
        (date(2026, 9, 8), (SEP_1, date(2026, 9, 8))),
        (date(2026, 9, 15), (date(2026, 9, 8), date(2026, 9, 10))),
    ]


def test_the_near_month_future_covers_the_days_after_the_last_futures_expiry():
    expiries = [
        date(2026, 8, 25),
        date(2026, 9, 29),
        date(2026, 10, 27),
        date(2026, 11, 24),
    ]
    assert future_windows(expiries, SEP_1, NOV_30) == [
        (date(2026, 9, 29), (SEP_1, date(2026, 9, 29))),
        (date(2026, 10, 27), (date(2026, 9, 30), date(2026, 10, 27))),
        (date(2026, 11, 24), (date(2026, 10, 28), date(2026, 11, 24))),
    ]
    assert active_future(NIFTY, expiries, SEP_1, NOV_30) == (
        "NSE:NIFTY26DECFUT",
        (date(2026, 11, 25), NOV_30),
    )


def test_no_active_future_is_needed_when_an_expired_one_covers_the_range_end():
    expiries = [date(2026, 9, 29), date(2026, 10, 27)]
    assert active_future(NIFTY, expiries, SEP_1, date(2026, 10, 15)) is None


def test_a_december_expiry_rolls_the_active_future_into_the_next_year():
    expiries = [date(2026, 12, 29)]
    assert active_future(SENSEX, expiries, date(2026, 12, 1), date(2027, 1, 5)) == (
        "BSE:SENSEX27JANFUT",
        (date(2026, 12, 30), date(2027, 1, 5)),
    )


def test_without_any_expired_future_no_active_future_is_guessed():
    assert active_future(NIFTY, [], SEP_1, NOV_30) is None


def test_the_first_slice_needs_888_requests_for_each_underlying():
    plan = estimate(NIFTY, SEP_1, NOV_30, 15)
    assert (plan.spot, plan.expiry_lists, plan.expiries) == (2, 1, 14)
    assert (plan.contract_lists, plan.options, plan.futures) == (14, 868, 3)
    assert plan.total == 888
