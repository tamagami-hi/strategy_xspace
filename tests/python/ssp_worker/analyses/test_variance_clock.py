import math
from dataclasses import replace
from datetime import date, datetime, time

import numpy as np
import pytest
from builders import day_row, market_row, trade_row, view_of, with_entry_ivs

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.options import PREMIUM_HOLD, SPREAD_HOLD, compute
from ssp_worker.hold_variance import (
    MS_PER_YEAR,
    NO_CLOCK,
    NO_CLOSED,
    NO_DTE,
    NO_SHARE,
    holds_of,
)
from ssp_worker.market_hours import IST, Session
from ssp_worker.sessions import sessions_between
from ssp_worker.trading_clock import FEWEST_NIGHTS, span

NONE = Seeded("1", np.random.default_rng(1))
OPEN, CLOSE = time(9, 15), time(15, 30)
HOURS = (
    Session("NSE", OPEN, CLOSE, date(2020, 1, 1)),
    Session("BSE", OPEN, CLOSE, date(2020, 1, 1)),
)
SESSION = 3e-5
NIGHT = 1e-5
SPOT = 10**15
DAYS = sessions_between(date(2026, 1, 5), date(2026, 2, 13), frozenset())
TUESDAY, WEDNESDAY = date(2026, 2, 3), date(2026, 2, 4)
FRIDAY, MONDAY = date(2026, 2, 6), date(2026, 2, 9)


def at(day: date, hour: int, minute: int = 0) -> int:
    moment = datetime(day.year, day.month, day.day, hour, minute, tzinfo=IST)
    return int(moment.timestamp() * 1000)


def clocked_market(days, louder_after=None):
    rows, spot = [], SPOT
    for day in days:
        rows.append(market_row(day, spot, spot_open=spot, realised_var_1s=SESSION))
        loud = louder_after is not None and day >= louder_after
        spot = round(spot * math.exp(math.sqrt(NIGHT * (25 if loud else 1))))
    return rows


def held(entry, exit, days, iv, dte, closed=frozenset(), rows=None):
    seconds = (exit - entry) // 1000
    trade = trade_row(
        days[0], 100, entry_ts=entry, exit_ts=exit, holding_seconds=seconds, dte=dte
    )
    trade |= {"entry_date": datetime.fromtimestamp(entry / 1000, IST).date()}
    rows = clocked_market(days) if rows is None else rows
    view = view_of([day_row(day, 0) for day in days], [trade], rows)
    view = replace(view, hours=HOURS, closed=closed)
    return with_entry_ivs(view, [(days[0], entry, iv)])


def fair_iv(entry, expiry, variance):
    return math.sqrt(variance / ((expiry - entry) / MS_PER_YEAR))


def test_a_fairly_priced_dte_1_intraday_hold_reads_near_zero_premium():
    entry, exit, expiry = at(TUESDAY, 9, 20), at(TUESDAY, 15, 15), at(WEDNESDAY, 15, 30)
    to_expiry = SESSION * 370 / 375 + NIGHT + SESSION
    iv = fair_iv(entry, expiry, to_expiry)
    view = held(entry, exit, DAYS, iv, dte=1)
    (hold,) = holds_of(view)
    assert hold.reason is None
    assert hold.realised == pytest.approx(SESSION * 355 / 375)
    assert hold.implied == pytest.approx(hold.realised, rel=1e-9)
    calendar = iv**2 * (exit - entry) / MS_PER_YEAR
    assert hold.implied > 2 * calendar
    found = compute(view, NONE, {}).items[PREMIUM_HOLD]
    assert abs(found["value"]) < 1e-9 * iv**2
    spread = compute(view, NONE, {}).items[SPREAD_HOLD]
    assert abs(spread["value"]) < 1e-9 * iv


def test_a_dte_0_hold_to_expiry_keeps_the_iv_s_own_variance_to_expiry():
    entry, exit = at(TUESDAY, 9, 30), at(TUESDAY, 15, 30)
    iv = 0.12
    for days in (DAYS, [TUESDAY, WEDNESDAY]):
        (hold,) = holds_of(held(entry, exit, days, iv, dte=0))
        assert hold.reason is None
        assert hold.implied == pytest.approx(iv**2 * (exit - entry) / MS_PER_YEAR)
        assert hold.years == pytest.approx((exit - entry) / MS_PER_YEAR)


def test_a_dte_0_hold_part_of_the_session_keeps_its_calendar_share():
    entry, exit = at(TUESDAY, 10), at(TUESDAY, 13)
    (hold,) = holds_of(held(entry, exit, [TUESDAY, WEDNESDAY], 0.12, dte=0))
    assert hold.implied == pytest.approx(0.12**2 * (exit - entry) / MS_PER_YEAR)


def test_the_output_names_the_clock_and_its_session_share_at_the_last_entry():
    entry, exit = at(TUESDAY, 9, 20), at(TUESDAY, 15, 15)
    view = held(entry, exit, DAYS, 0.12, dte=1)
    params = compute(view, NONE, {}).items[PREMIUM_HOLD]["params"]
    assert params["session_share"] == pytest.approx(SESSION / (SESSION + NIGHT))
    assert params["nights_measured"] == DAYS.index(TUESDAY)
    assert f"up to the last entry, {DAYS.index(TUESDAY)} nights" in params["clock"]
    assert "0.750" in params["clock"]


def test_a_hold_s_clock_reads_only_the_nights_up_to_its_entry():
    entry, exit = at(TUESDAY, 9, 20), at(TUESDAY, 15, 15)
    days = DAYS[: DAYS.index(WEDNESDAY) + 1]
    (alone,) = holds_of(held(entry, exit, days, 0.12, dte=1))
    louder = clocked_market(DAYS, louder_after=WEDNESDAY)
    (later,) = holds_of(held(entry, exit, DAYS, 0.12, dte=1, rows=louder))
    assert alone.reason is None and later.reason is None
    assert later.years == alone.years
    assert later.implied == alone.implied


def test_a_job_without_closed_days_names_that_cause_for_its_clock():
    entry, exit = at(TUESDAY, 9, 20), at(TUESDAY, 15, 15)
    view = held(entry, exit, DAYS, 0.12, dte=1, closed=None)
    params = compute(view, NONE, {}).items[PREMIUM_HOLD]["params"]
    assert params["session_share"] is None
    assert "closed days" in params["clock"]
    assert "0 nights" not in params["clock"]


def test_a_night_after_a_close_before_the_entry_is_held():
    entry, exit = at(TUESDAY, 16), at(WEDNESDAY, 10)
    after = span(HOURS, frozenset(), entry, exit)
    assert (after.sessions, after.nights) == (pytest.approx(45 / 375), 1)
    (hold,) = holds_of(held(entry, exit, DAYS, 0.12, dte=1))
    assert hold.realised == pytest.approx(SESSION * 45 / 375 + NIGHT)


def test_too_few_nights_leave_a_hold_past_its_session_unknown_and_say_so():
    entry, exit = at(TUESDAY, 9, 20), at(TUESDAY, 15, 15)
    days = DAYS[DAYS.index(TUESDAY) - FEWEST_NIGHTS + 1 : DAYS.index(TUESDAY) + 2]
    view = held(entry, exit, days, 0.12, dte=1)
    (hold,) = holds_of(view)
    said = NO_SHARE.format(FEWEST_NIGHTS - 1)
    assert hold.reason == said
    found = compute(view, NONE, {}).items[PREMIUM_HOLD]
    assert found["value"] is None
    assert found["params"]["session_share"] is None
    assert "unknown" in found["params"]["clock"]


def test_twenty_nights_are_enough_to_measure_the_share():
    entry, exit = at(TUESDAY, 9, 20), at(TUESDAY, 15, 15)
    days = DAYS[DAYS.index(TUESDAY) - FEWEST_NIGHTS : DAYS.index(TUESDAY) + 1]
    assert len(days) - 1 == FEWEST_NIGHTS
    (hold,) = holds_of(held(entry, exit, days, 0.12, dte=1))
    assert hold.reason is None


def test_an_unknown_dte_leaves_a_hold_unknown():
    entry, exit = at(TUESDAY, 9, 20), at(TUESDAY, 15, 15)
    (hold,) = holds_of(held(entry, exit, DAYS, 0.12, dte=None))
    assert hold.reason == NO_DTE


def test_a_job_that_lists_no_closed_days_cannot_count_the_sessions_to_expiry():
    entry, exit = at(TUESDAY, 9, 20), at(TUESDAY, 15, 15)
    (hold,) = holds_of(held(entry, exit, DAYS, 0.12, dte=1, closed=None))
    assert hold.reason == NO_CLOSED


def test_a_weekend_counts_as_one_night_and_a_holiday_is_no_session():
    weekend = span(HOURS, frozenset(), at(FRIDAY, 9, 15), at(MONDAY, 15, 30))
    assert (weekend.sessions, weekend.nights) == (2.0, 1)
    closed = frozenset({MONDAY})
    holiday = span(HOURS, closed, at(FRIDAY, 9, 15), at(date(2026, 2, 10), 15, 30))
    assert (holiday.sessions, holiday.nights) == (2.0, 1)


@pytest.mark.parametrize(
    ("first", "then", "dte"), [(TUESDAY, WEDNESDAY, 1), (FRIDAY, MONDAY, 3)]
)
def test_a_fairly_priced_iv_held_over_a_night_has_no_premium(first, then, dte):
    entry, exit, expiry = at(first, 9, 15), at(then, 9, 15), at(then, 15, 30)
    iv = fair_iv(entry, expiry, 2 * SESSION + NIGHT)
    view = held(entry, exit, DAYS, iv, dte=dte)
    (hold,) = holds_of(view)
    assert hold.realised == pytest.approx(SESSION + NIGHT)
    found = compute(view, NONE, {}).items[PREMIUM_HOLD]
    assert abs(found["value"]) < 1e-9 * iv**2


def test_a_hold_outside_every_session_is_unknown_and_says_so():
    entry, exit = at(TUESDAY, 6), at(TUESDAY, 7)
    (hold,) = holds_of(held(entry, exit, DAYS, 0.12, dte=0))
    assert hold.reason == NO_CLOCK
