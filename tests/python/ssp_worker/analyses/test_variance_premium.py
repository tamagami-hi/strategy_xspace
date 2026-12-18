import math
from dataclasses import replace
from datetime import date, datetime, time

import numpy as np
import pytest
from builders import (
    day_row,
    market_row,
    trade_row,
    view_of,
    with_entry_ivs,
    with_smile_entries,
)

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.options import PREMIUM_HOLD, SPREAD_HOLD, compute
from ssp_worker.hold_variance import (
    HOURS_DIFFER,
    MS_PER_YEAR,
    NO_CANDLE_IV,
    NO_ENTRY_KEPT,
    NO_ENTRY_READ,
    NO_GAP,
    NO_HOURS,
    NO_IV,
    NO_REALISED,
    NO_ROW,
    NO_SHARE,
    NO_TRIAL_IV,
    holds_of,
)
from ssp_worker.inputs import RunKept
from ssp_worker.market_hours import IST, Session

NONE = Seeded("1", np.random.default_rng(1))
IV = 0.12
DAY = IV**2 / 365
SESSION_HOURS = 6.25
OPEN, CLOSE = time(9, 15), time(15, 30)
HOURS = (
    Session("NSE", OPEN, CLOSE, date(2020, 1, 1)),
    Session("BSE", OPEN, CLOSE, date(2020, 1, 1)),
)
MONDAY, TUESDAY = date(2026, 1, 5), date(2026, 1, 6)
FRIDAY, NEXT_MONDAY = date(2026, 1, 9), date(2026, 1, 12)
SPOT = 10**15
OPEN_IV = 3 * IV


def at(day: date, hour: int, minute: int = 0) -> int:
    moment = datetime(day.year, day.month, day.day, hour, minute, tzinfo=IST)
    return int(moment.timestamp() * 1000)


def fair_market(days, nights_hours):
    rows, spot = [], SPOT
    for place, day in enumerate(days):
        night = nights_hours[place] if place < len(nights_hours) else 0
        rows.append(
            market_row(
                day,
                spot,
                spot_open=spot,
                atm_iv_open=OPEN_IV,
                realised_var_1s=DAY * SESSION_HOURS / 24,
            )
        )
        spot = round(spot * math.exp(math.sqrt(DAY * night / 24)))
    return rows


def held(entry, exit, rows, days, iv=IV, **changed):
    seconds = (exit - entry) // 1000
    trade = trade_row(
        days[0], 100, entry_ts=entry, exit_ts=exit, holding_seconds=seconds
    )
    view = view_of([day_row(day, 0) for day in days], [trade | changed], rows)
    view = replace(view, hours=HOURS, closed=frozenset())
    return with_entry_ivs(view, [(days[0], entry, iv)])


def premium_of(view):
    return compute(view, NONE, {}).items[PREMIUM_HOLD]


def test_the_old_session_count_basis_read_those_two_holds_as_premium_and_discount():
    sessions = 252
    weekday = 1 - sessions * DAY / IV**2
    weekend = 1 - sessions * 3 * DAY / IV**2
    assert weekday == pytest.approx(0.31, abs=0.01)
    assert weekend == pytest.approx(-1.07, abs=0.01)


def test_an_intraday_hold_counts_its_share_of_the_session_and_no_night():
    days = [MONDAY, TUESDAY]
    rows = fair_market(days, [24 - SESSION_HOURS])
    view = held(at(MONDAY, 12), at(MONDAY, 15), rows, days, dte=0)
    (found,) = holds_of(view)
    assert found.realised == pytest.approx(DAY * 3 / 24)
    assert found.implied == pytest.approx(IV**2 * 3 * 3_600_000 / MS_PER_YEAR)
    assert found.realised == pytest.approx(found.implied)


def test_an_expiry_day_hold_ends_at_the_close_and_never_reaches_the_next_open():
    days = [MONDAY, TUESDAY]
    rows = fair_market(days, [100.0])
    view = held(at(MONDAY, 9, 30), at(MONDAY, 15, 30), rows, days, dte=0)
    (found,) = holds_of(view)
    assert found.realised == pytest.approx(DAY * 6 / 24)
    assert found.reason is None


def test_the_run_s_figure_weights_each_hold_by_its_length():
    days = [MONDAY, TUESDAY]
    rows = fair_market(days, [24 - SESSION_HOURS])
    rows[0]["realised_var_1s"] = 0.0
    entries = (at(MONDAY, 9, 15), at(MONDAY, 12))
    trades = [
        trade_row(MONDAY, 100, 1, entry_ts=entries[0], holding_seconds=3600, dte=0),
        trade_row(MONDAY, 100, 2, entry_ts=entries[1], holding_seconds=10800, dte=0),
    ]
    view = view_of([day_row(day, 0) for day in days], trades, rows)
    view = replace(view, hours=HOURS, closed=frozenset())
    view = with_entry_ivs(view, [(MONDAY, ts, IV) for ts in entries])
    output = compute(view, NONE, {})
    assert output.items[PREMIUM_HOLD]["value"] == pytest.approx(IV**2)
    assert output.items[SPREAD_HOLD]["value"] == pytest.approx(IV)
    rows = output.tables["options_variance_premium"].to_pylist()
    assert [row["premium"] for row in rows] == pytest.approx([IV**2, IV**2])


@pytest.mark.parametrize(
    ("change", "iv", "reason"),
    [({}, None, NO_IV), ({"realised_var_1s": None}, IV, NO_REALISED)],
)
def test_an_unknown_input_leaves_the_hold_unknown_and_says_which(change, iv, reason):
    days = [MONDAY, TUESDAY]
    rows = fair_market(days, [24 - SESSION_HOURS])
    rows[0] |= change
    view = held(at(MONDAY, 9, 15), at(TUESDAY, 9, 15), rows, days, iv=iv)
    assert holds_of(view)[0].reason == reason
    found = premium_of(view)
    assert found["value"] is None
    assert found["params"]["reason"] == f"on 1 day, 1 of 1 legs: {reason}"


def test_an_unknown_open_after_a_night_held_leaves_the_hold_unknown():
    days = [MONDAY, TUESDAY]
    rows = fair_market(days, [24 - SESSION_HOURS])
    rows[1]["spot_open"] = None
    view = held(at(MONDAY, 9, 15), at(TUESDAY, 9, 15), rows, days)
    assert holds_of(view)[0].reason == NO_GAP


def test_a_job_that_lists_no_session_hours_leaves_every_hold_unknown():
    days = [MONDAY, TUESDAY]
    rows = fair_market(days, [24 - SESSION_HOURS])
    view = held(at(MONDAY, 9, 15), at(TUESDAY, 9, 15), rows, days)
    view = replace(view, hours=None)
    assert holds_of(view)[0].reason == NO_HOURS


def test_exchanges_whose_sessions_differ_that_day_give_no_session_hours():
    days = [MONDAY, TUESDAY]
    rows = fair_market(days, [24 - SESSION_HOURS])
    view = held(at(MONDAY, 9, 15), at(TUESDAY, 9, 15), rows, days)
    special = Session("BSE", time(18, 0), time(19, 0), MONDAY, MONDAY)
    view = replace(view, hours=(*HOURS, special))
    assert holds_of(view)[0].reason == HOURS_DIFFER


def test_the_implied_side_is_the_iv_at_the_entry_second_not_at_the_open():
    days = [MONDAY, TUESDAY]
    rows = fair_market(days, [24 - SESSION_HOURS])
    view = held(at(MONDAY, 12), at(MONDAY, 15), rows, days, dte=0)
    (found,) = holds_of(view)
    assert found.iv == IV
    assert found.implied == pytest.approx(IV**2 * 3 * 3_600_000 / MS_PER_YEAR)


def test_a_run_made_before_ana_41_leaves_the_entry_iv_unknown():
    days = [MONDAY, TUESDAY]
    rows = fair_market(days, [24 - SESSION_HOURS])
    view = held(at(MONDAY, 12), at(MONDAY, 15), rows, days)
    view = replace(view, entry_iv=None)
    assert holds_of(view)[0].reason == NO_ENTRY_READ


def test_the_smile_s_atm_iv_is_never_taken_for_the_entry_s():
    days = [MONDAY, TUESDAY]
    rows = fair_market(days, [24 - SESSION_HOURS])
    entry = at(MONDAY, 12)
    view = replace(held(entry, at(MONDAY, 15), rows, days), entry_iv=None)
    view = with_smile_entries(view, [(MONDAY, entry, IV)])
    (found,) = holds_of(view)
    assert found.reason == NO_ENTRY_READ
    assert np.isnan(found.iv)


def test_each_position_reads_the_iv_kept_at_its_own_entry_second():
    days = [MONDAY, TUESDAY]
    rows = fair_market(days, [24 - SESSION_HOURS])
    entries = (at(MONDAY, 9, 15), at(MONDAY, 12))
    trades = [
        trade_row(MONDAY, 100, trade_id=1, entry_ts=entries[0], holding_seconds=3600),
        trade_row(MONDAY, 100, trade_id=2, entry_ts=entries[1], holding_seconds=3600),
    ]
    view = view_of([day_row(day, 0) for day in days], trades, rows)
    kept = [(MONDAY, entries[0], 2 * IV), (MONDAY, entries[1], IV)]
    view = with_entry_ivs(replace(view, hours=HOURS), kept)
    assert [hold.iv for hold in holds_of(view)] == [2 * IV, IV]


def test_an_entry_second_the_run_kept_no_iv_for_is_unknown():
    days = [MONDAY, TUESDAY]
    rows = fair_market(days, [24 - SESSION_HOURS])
    view = held(at(MONDAY, 12), at(MONDAY, 15), rows, days)
    view = with_entry_ivs(view, [(MONDAY, at(MONDAY, 9, 20), IV)])
    assert holds_of(view)[0].reason == NO_ENTRY_KEPT


def test_a_missing_exit_day_row_leaves_the_hold_unknown_not_its_variance_short():
    days = [MONDAY, TUESDAY]
    rows = fair_market(days, [24 - SESSION_HOURS])[:1]
    view = replace(held(at(MONDAY, 9, 15), at(TUESDAY, 12), rows, days), closed=None)
    (found,) = holds_of(view)
    assert np.isnan(found.realised)
    assert found.reason == NO_ROW


def held_two_days(iv, market=None, **daily):
    days = [MONDAY, TUESDAY]
    rows = [row | (market or {}) for row in fair_market(days, [24 - SESSION_HOURS])]
    entries = (at(MONDAY, 12), at(TUESDAY, 12))
    trades = [
        trade_row(day, 100, place + 1, entry_ts=entry, holding_seconds=3600)
        for place, (day, entry) in enumerate(zip(days, entries))
    ]
    view = view_of([day_row(day, 0, **daily) for day in days], trades, rows)
    view = replace(view, hours=HOURS, closed=frozenset())
    return with_entry_ivs(view, [(day, ts, iv) for day, ts in zip(days, entries)])


@pytest.mark.parametrize(
    ("iv", "market", "cause"),
    [
        (None, {}, NO_IV),
        (IV, {"realised_var_1s": None}, NO_REALISED),
        (IV, {}, NO_SHARE),
    ],
)
def test_one_cause_on_many_days_reads_as_one_counted_clause(iv, market, cause):
    found = premium_of(held_two_days(iv, market))
    assert found["params"]["unknown"] == {cause: 2}
    assert found["params"]["reason"] == f"on 2 days, 2 of 2 legs: {cause}"


def test_a_sweep_s_trial_that_kept_no_entry_iv_says_a_trial_keeps_none():
    kept = RunKept(trial=True, candles=False, iv=None)
    view = replace(held_two_days(IV), entry_iv=None, run_kept=kept)
    assert premium_of(view)["params"]["unknown"] == {NO_TRIAL_IV: 2}
    untold = replace(view, run_kept=None)
    assert premium_of(untold)["params"]["unknown"] == {NO_ENTRY_READ: 2}


def test_a_candle_day_of_a_run_without_candles_iv_says_the_run_reads_none():
    kept = RunKept(trial=True, candles=True, iv=None)
    view = replace(held_two_days(None, data_source="candles"), run_kept=kept)
    assert premium_of(view)["params"]["unknown"] == {NO_CANDLE_IV: 2}


def test_a_per_second_day_or_a_run_with_candles_iv_keeps_the_plain_cause():
    without = RunKept(trial=False, candles=True, iv=None)
    per_second = replace(held_two_days(None), run_kept=without)
    named = RunKept(trial=False, candles=True, iv="black76")
    on_candles = replace(held_two_days(None, data_source="candles"), run_kept=named)
    for view in (per_second, on_candles):
        assert {hold.reason for hold in holds_of(view)} == {NO_IV}
