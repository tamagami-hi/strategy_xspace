import json
from dataclasses import replace
from datetime import date, timedelta
from pathlib import Path

import numpy as np
import pyarrow.parquet as pq
import pytest
from builders import day_row, table_of, trade_row, view_of
from decision_views import at, leg, position, positions_view, straddle

from ssp_worker.analyses.decisions.held import book_of
from ssp_worker.analyses.decisions.stats import SMALL_SAMPLE, difference, summary
from ssp_worker.position_inputs import POSITIONS

DAY = date(2026, 10, 12)
FIXTURES = Path(__file__).resolve().parents[2] / "fixtures" / "positions"
LEGS_FILE = (
    Path(__file__).resolve().parents[3]
    / "fixtures/examples/positions/run-01a239b9-trades.json"
)


def test_a_straddle_s_two_legs_are_one_position_with_their_credit():
    view = positions_view([straddle(DAY, 1, 400)])
    book = book_of(view)
    assert book.counted == "positions"
    assert book.unmatched == 0
    (held,) = book.held
    assert len(held.legs) == 2
    assert held.credit == 2 * 10_000 * 65
    assert held.underlying == "NIFTY"
    assert held.net == 400


def test_a_bought_leg_takes_its_premium_off_the_credit():
    entry, exit_ = at(DAY, 9, 20), at(DAY, 15, 0)
    sold = leg(DAY, 1, 100, entry, exit_)
    bought = leg(DAY, 2, -50, entry, exit_, side=1, entry_price=2_000)
    view = positions_view([((sold, bought), position(1, (sold, bought), 50))])
    assert book_of(view).held[0].credit == (10_000 - 2_000) * 65


def test_two_positions_at_once_are_told_apart_by_their_gross():
    entry, exit_ = at(DAY, 9, 20), at(DAY, 15, 0)
    call = leg(DAY, 1, 300, entry, exit_, entry_price=12_000)
    put = leg(DAY, 2, -100, entry, exit_, option_type="PE")
    held = [
        ((call,), position(1, (call,), 300, book=0)),
        ((put,), position(2, (put,), -100, book=1)),
    ]
    found = book_of(positions_view(held)).held
    assert [row.credit for row in found] == [12_000 * 65, 10_000 * 65]


def test_legs_that_cannot_be_told_apart_leave_the_credit_unknown():
    entry, exit_ = at(DAY, 9, 20), at(DAY, 15, 0)
    call = leg(DAY, 1, 100, entry, exit_, entry_price=12_000)
    put = leg(DAY, 2, 100, entry, exit_, option_type="PE")
    held = [
        ((call,), position(1, (call,), 100, book=0)),
        ((put,), position(2, (put,), 100, book=1)),
    ]
    book = book_of(positions_view(held))
    assert book.unmatched == 2
    assert all(np.isnan(row.credit) for row in book.held)
    assert [row.underlying for row in book.held] == [None, None]


def test_a_view_before_positions_counts_each_leg_as_its_own():
    view = view_of([day_row(DAY, 100)], [trade_row(DAY, 100)])
    book = book_of(view)
    assert book.counted == "legs"
    assert book.held[0].credit == 10_000 * 65


def test_every_operator_position_finds_its_legs():
    rows = pq.read_table(FIXTURES / "positions.parquet").to_pylist()
    kept = json.loads(LEGS_FILE.read_text())["trades"]
    legs = [
        trade_row(
            date.fromisoformat(row["entry_date"]),
            0,
            trade_id=row["trade_id"],
            leg=row["leg"],
            entry_ts=row["entry_ts"],
            exit_ts=row["exit_ts"],
            gross_pnl=row["gross_pnl"],
            net_pnl=int(row["net_pnl_nano"]),
        )
        for row in kept
    ]
    view = replace(
        view_of([day_row(DAY, 0)], legs), positions=table_of(rows, POSITIONS)
    )
    book = book_of(view)
    assert (len(book.held), book.unmatched) == (70, 0)
    assert all(len(row.legs) == 2 for row in book.held)


def test_a_mean_carries_its_count_and_an_interval_clustered_by_day():
    days = [DAY + timedelta(days=place) for place in range(4)]
    found = summary(np.array([100.0, 300.0, np.nan, 200.0]), days)
    assert (found["positions"], found["unknown"]) == (3, 1)
    assert found["mean_net_pnl"] == 200.0
    half = 4.302652729 * 100.0 / 3**0.5
    assert found["low"] == pytest.approx(200.0 - half, rel=1e-9)
    assert found["high"] == pytest.approx(200.0 + half, rel=1e-9)
    assert found["total_net_pnl"] is None
    assert found["small_sample"] is True
    assert SMALL_SAMPLE == 30


def test_one_value_has_a_mean_and_no_interval():
    found = summary(np.array([50.0]), [DAY])
    assert (found["mean_net_pnl"], found["low"], found["high"]) == (50.0, None, None)
    assert found["total_net_pnl"] == 50.0


def test_a_difference_of_means_has_a_welch_interval():
    days = [DAY + timedelta(days=place) for place in range(7)]
    value, low, high = difference(
        np.array([1.0, 2.0, 3.0]), days[:3], np.array([0.0, 0.0, 1.0, 1.0]), days[3:]
    )
    assert value == 2.0 - 0.5
    assert low < value < high
    single = difference(np.array([1.0]), days[:1], np.array([0.0, 1.0]), days[1:3])
    assert single == (0.5, None, None)
