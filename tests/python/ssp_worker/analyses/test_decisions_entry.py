from datetime import date, timedelta

import numpy as np
from builders import day_row, trade_row, view_of
from decision_views import positions_view, straddle

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.decisions import entry
from ssp_worker.report import figure_spec

NONE = Seeded("1", np.random.default_rng(1))
DAYS = [date(2026, 10, 12), date(2026, 10, 13), date(2026, 10, 14), date(2026, 10, 15)]


def run_of(held):
    return entry.compute(positions_view(held), NONE, {})


def rows_of(output, name):
    return output.tables[name].to_pylist()


def test_positions_fall_in_five_minute_buckets_of_their_entry():
    held = [
        straddle(DAYS[0], 1, 400, minute=20),
        straddle(DAYS[1], 2, -100, minute=22),
        straddle(DAYS[2], 3, 300, minute=30),
    ]
    rows = rows_of(run_of(held), entry.TIMES)
    assert [(row["bucket"], row["positions"], row["days"]) for row in rows] == [
        ("09:20", 2, 2),
        ("09:30", 1, 1),
    ]
    first = rows[0]
    assert first["mean_net_pnl"] == 150.0
    assert first["total_net_pnl"] == 300.0
    assert first["low"] < 150.0 < first["high"]
    assert first["small_sample"] is True


def test_dte_zero_and_one_are_compared_per_underlying():
    held = [
        straddle(DAYS[0], 1, 400, dte=0),
        straddle(DAYS[1], 2, 200, dte=0),
        straddle(DAYS[2], 3, -100, dte=1),
        straddle(DAYS[3], 4, 100, dte=1),
    ]
    output = run_of(held)
    rows = rows_of(output, entry.DTE)
    assert [(row["underlying"], row["bucket"], row["positions"]) for row in rows] == [
        ("NIFTY", "0", 2),
        ("NIFTY", "1", 2),
    ]
    (difference,) = rows_of(output, entry.DIFFERENCE)
    assert difference["difference"] == 300.0 - 0.0
    found = output.items[entry.DTE0_LESS_DTE1]
    assert found["value"] == 300.0
    assert found["n"] == 4
    assert found["ci"][0] < 300.0 < found["ci"][1]
    assert found["params"]["reading"].startswith(
        "fewer than 30 positions at DTE 0 or at DTE 1:"
    )


def test_two_underlyings_keep_their_differences_in_the_table():
    held = [
        straddle(DAYS[0], 1, 400, dte=0),
        straddle(DAYS[1], 2, 200, dte=1),
        straddle(DAYS[2], 3, -100, dte=0, underlying="SENSEX"),
        straddle(DAYS[3], 4, 100, dte=1, underlying="SENSEX"),
    ]
    output = run_of(held)
    assert [row["underlying"] for row in rows_of(output, entry.DIFFERENCE)] == [
        "NIFTY",
        "SENSEX",
    ]
    found = output.items[entry.DTE0_LESS_DTE1]
    assert found["value"] is None
    assert "2 underlyings" in found["params"]["reason"]


def test_without_a_dte_zero_position_the_difference_says_so():
    output = run_of([straddle(DAYS[0], 1, 400, dte=1)])
    found = output.items[entry.DTE0_LESS_DTE1]
    assert found["value"] is None
    assert found["params"]["reason"] == "no position entered at DTE 0"


def test_an_unknown_position_leaves_the_comparison_unknown_and_is_counted():
    legs, row = straddle(DAYS[1], 2, 200, dte=1)
    held = [straddle(DAYS[0], 1, 400, dte=0), (legs, row | {"net_pnl": None})]
    output = run_of(held)
    found = output.items[entry.DTE0_LESS_DTE1]
    assert found["value"] is None
    assert found["params"]["reason"] == "positions of unknown P&L: 1 of 2"
    times = rows_of(output, entry.TIMES)
    assert (times[0]["positions"], times[0]["unknown"]) == (1, 1)
    assert times[0]["total_net_pnl"] is None


def test_the_positions_item_says_how_they_were_counted():
    found = run_of([straddle(DAYS[0], 1, 400)]).items[entry.POSITIONS]
    assert (found["value"], found["unit"]) == (1, "positions")
    assert found["params"]["counted"] == "positions"
    assert found["params"]["legs_unmatched"] == 0
    legs = view_of([day_row(DAYS[0], 100)], [trade_row(DAYS[0], 100)])
    assert (
        entry.compute(legs, NONE, {}).items[entry.POSITIONS]["params"]["counted"]
        == "legs"
    )


def test_the_figures_draw_each_bucket_s_mean_with_its_interval():
    held = [straddle(DAYS[0], 1, 400), straddle(DAYS[1], 2, 200, minute=45)]
    figures = run_of(held).figures
    spec = figure_spec(figures[entry.TIME_FIGURE])
    bar = spec["data"][0]
    assert bar["type"] == "bar"
    assert list(bar["x"]) == ["09:20", "09:45"]
    assert sorted(figures) == [entry.DTE_FIGURE, entry.TIME_FIGURE]
    assert spec["layout"]["yaxis"]["title"]["text"] == "₹ for an average trade"
    assert bar["error_y"]["array"]


def test_an_empty_view_has_no_bucket_and_says_so():
    output = entry.compute(view_of([day_row(DAYS[0], 0)]), NONE, {})
    assert output.items[entry.POSITIONS]["value"] == 0
    assert rows_of(output, entry.TIMES) == []
    assert output.figures == {}


def test_each_entry_bucket_says_whether_its_sign_holds_in_both_halves():
    first = date(2026, 8, 3)
    held = [
        straddle(first + timedelta(days=day), day + 1, 100 if day < 5 else -40)
        for day in range(10)
    ]
    output = run_of(held)
    row = rows_of(output, entry.TIMES)[0]
    assert (row["first_half_count"], row["second_half_count"]) == (5, 5)
    assert (row["first_half_mean"], row["second_half_mean"]) == (100.0, -40.0)
    assert row["sign_holds_in_halves"] is False
    spec = figure_spec(output.figures[entry.TIME_FIGURE])
    assert spec["data"][0]["text"] == [
        "10 trades<br>differs between the halves of the run"
    ]


def test_a_dte_bucket_splits_on_the_run_s_days_not_its_underlying_s():
    first = date(2026, 8, 3)
    held = [
        straddle(first + timedelta(days=day), day + 1, 100, underlying="NIFTY")
        for day in range(10)
    ] + [
        straddle(
            first + timedelta(days=day),
            day + 11,
            100,
            minute=25,
            underlying="BANKNIFTY",
        )
        for day in range(5)
    ]
    rows = rows_of(run_of(held), entry.DTE)
    banknifty = next(row for row in rows if row["underlying"] == "BANKNIFTY")
    assert (banknifty["first_half_count"], banknifty["second_half_count"]) == (5, 0)
    assert banknifty["sign_holds_in_halves"] is None
