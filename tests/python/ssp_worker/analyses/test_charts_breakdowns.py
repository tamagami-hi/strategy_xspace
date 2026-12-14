from datetime import date

import numpy as np
import pytest
from builders import day_row, trade_row, view_of
from decision_views import at, positions_view, straddle
from scipy import stats

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.charts import ANALYSIS, compute
from ssp_worker.report import figure_spec

NONE = Seeded("1", np.random.default_rng(1))
MONDAY = date(2026, 10, 12)
TUESDAY = date(2026, 10, 13)
WEDNESDAY = date(2026, 10, 14)


def rows_of(view, name):
    table = compute(view, NONE, {}).tables["charts_breakdowns"].to_pylist()
    return {row["bucket"]: row for row in table if row["breakdown"] == name}


def held(day, number, net, minutes, **changed):
    legs, position = straddle(day, number, net, **changed)
    entry = position["entry_ts"]
    exit_ = entry + minutes * 60_000
    legs = tuple(row | {"exit_ts": exit_} for row in legs)
    return legs, position | {"exit_ts": exit_}


def test_positions_break_down_by_weekday_in_the_week_s_order_with_a_day_clustered_interval():
    view = positions_view(
        [
            held(TUESDAY, 1, 300, 60),
            held(MONDAY, 2, 100, 60),
            held(date(2026, 10, 19), 3, 60, 60),
            held(WEDNESDAY, 4, -50, 60),
        ]
    )
    rows = rows_of(view, "weekday")
    assert list(rows) == ["Mon", "Tue", "Wed"]
    monday = rows["Mon"]
    assert (monday["count"], monday["days"], monday["counted"]) == (2, 2, "positions")
    assert monday["mean_net_pnl"] == 80
    half = stats.t.ppf(0.975, 1) * np.std([100, 60], ddof=1) / np.sqrt(2)
    assert (monday["ci_low"], monday["ci_high"]) == pytest.approx(
        (80 - half, 80 + half)
    )


def test_positions_break_down_by_time_held_with_overnight_apart():
    overnight = held(MONDAY, 3, 70, 60, hour=15, minute=20)
    legs, position = overnight
    late = at(TUESDAY, 9, 30)
    overnight = (
        tuple(row | {"exit_ts": late} for row in legs),
        position | {"exit_ts": late},
    )
    view = positions_view(
        [
            held(MONDAY, 1, 10, 3),
            held(MONDAY, 2, 20, 90),
            overnight,
            held(TUESDAY, 4, 40, 300),
        ]
    )
    rows = rows_of(view, "holding")
    assert list(rows) == ["under 5 min", "1 to 2 h", "4 h or more", "overnight"]
    assert rows["overnight"]["mean_net_pnl"] == 70


def test_a_position_is_sold_bought_or_both_by_its_legs_sides():
    bought = straddle(TUESDAY, 2, 50)
    legs, position = bought
    bought = (tuple(row | {"side": 1} for row in legs), position)
    spread = straddle(WEDNESDAY, 3, -20)
    legs, position = spread
    spread = ((legs[0], legs[1] | {"side": 1}), position)
    view = positions_view([straddle(MONDAY, 1, 100), bought, spread])
    rows = rows_of(view, "direction")
    assert list(rows) == ["sold", "bought", "sold and bought"]
    assert rows["bought"]["mean_net_pnl"] == 50


def test_a_per_side_strategy_breaks_down_by_its_books():
    view = positions_view(
        [
            straddle(MONDAY, 1, 100),
            straddle(TUESDAY, 2, -40, book=1),
            straddle(WEDNESDAY, 3, 60),
        ]
    )
    rows = rows_of(view, "book")
    assert list(rows) == ["side 1", "side 2"]
    assert (rows["side 1"]["count"], rows["side 1"]["mean_net_pnl"]) == (2, 80)
    spec = figure_spec(compute(view, NONE, {}).figures["charts_book_mean"])
    assert spec["layout"]["title"]["text"] == (
        "Mean net P&L per position by side of a per-side strategy, "
        "with its 95% interval clustered by day"
    )


def test_one_book_draws_no_book_breakdown():
    view = positions_view([straddle(MONDAY, 1, 100), straddle(TUESDAY, 2, 50)])
    output = compute(view, NONE, {})
    assert rows_of(view, "book") == {}
    assert "charts_book_mean" not in output.figures
    assert {"charts_weekday_mean", "charts_holding_mean"} <= set(output.figures)


def test_a_run_without_positions_breaks_its_legs_down_the_same_way():
    trades = [
        trade_row(MONDAY, 100, trade_id=1, side=1),
        trade_row(TUESDAY, -40, trade_id=2),
    ]
    view = view_of([day_row(MONDAY, 100), day_row(TUESDAY, -40)], trades)
    rows = rows_of(view, "direction")
    assert {name: row["counted"] for name, row in rows.items()} == {
        "bought": "legs",
        "sold": "legs",
    }
    assert rows_of(view, "book") == {}


def test_a_position_of_unknown_p_and_l_leaves_the_position_breakdowns_out():
    view = positions_view(
        [straddle(MONDAY, 1, 100), straddle(TUESDAY, 2, 50, net_pnl=None)],
        {MONDAY: 100, TUESDAY: 50},
    )
    output = compute(view, NONE, {})
    assert rows_of(view, "weekday") == {}
    assert "charts_weekday_mean" not in output.figures


def test_every_breakdown_figure_is_declared():
    declared = set(ANALYSIS.figures)
    assert {
        "charts_book_mean",
        "charts_direction_mean",
        "charts_holding_mean",
        "charts_weekday_mean",
    } <= declared
