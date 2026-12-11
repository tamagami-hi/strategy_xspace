from datetime import date

import numpy as np
import pytest
from builders import day_row, trade_row, view_of
from decision_views import positions_view, straddle

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.decisions import exits
from ssp_worker.report import figure_spec

NONE = Seeded("1", np.random.default_rng(1))
DAYS = [date(2026, 10, 12), date(2026, 10, 13), date(2026, 10, 14)]
CREDIT = 2 * 10_000 * 65


def held_view():
    first = straddle(
        DAYS[0], 1, 50_000, mae=int(-0.6 * CREDIT), mfe=int(0.5 * CREDIT), charges=0
    )
    second = straddle(
        DAYS[1], 2, -80_000, mae=int(-0.9 * CREDIT), mfe=int(0.1 * CREDIT)
    )
    third = straddle(DAYS[2], 3, 100_000, mae=int(-0.1 * CREDIT), mfe=int(0.8 * CREDIT))
    return positions_view([first, second, third])


def row_at(output, name, level):
    return next(
        row
        for row in output.tables[name].to_pylist()
        if row["level"] == pytest.approx(level)
    )


def test_a_stop_at_half_the_credit_takes_the_two_that_fell_past_it():
    output = exits.compute(held_view(), NONE, {})
    row = row_at(output, exits.STOPS, 0.5)
    assert row["stopped"] == 2
    kept = [-0.5 * CREDIT, -0.5 * CREDIT, 100_000]
    assert row["total_net_pnl"] == pytest.approx(sum(kept))
    assert row["change"] == pytest.approx(sum(kept) - (50_000 - 80_000 + 100_000))
    assert row["positions"] == 3


def test_a_stop_wider_than_every_fall_keeps_the_run_as_it_was():
    row = row_at(exits.compute(held_view(), NONE, {}), exits.STOPS, 1.0)
    assert (row["stopped"], row["change"]) == (0, 0.0)


def test_a_target_takes_each_position_whose_best_reached_it():
    row = row_at(exits.compute(held_view(), NONE, {}), exits.TARGETS, 0.5)
    assert row["stopped"] == 2
    kept = [0.5 * CREDIT, -80_000, 0.5 * CREDIT]
    assert row["total_net_pnl"] == pytest.approx(sum(kept))


def test_a_stop_keeps_the_position_s_own_costs():
    legs, entry = straddle(DAYS[0], 1, 1_000, mae=int(-0.6 * CREDIT))
    entry = entry | {"net_pnl": entry["net_pnl"] - 300 * 10**9}
    output = exits.compute(positions_view([(legs, entry)]), NONE, {})
    row = row_at(output, exits.STOPS, 0.5)
    assert row["total_net_pnl"] == pytest.approx(-0.5 * CREDIT - 300)


def test_mae_and_mfe_are_shares_of_the_credit():
    output = exits.compute(held_view(), NONE, {})
    assert output.items[exits.MAE]["value"] == pytest.approx(-0.6)
    assert output.items[exits.MFE]["value"] == pytest.approx(0.5)
    shares = {row["quantile"]: row for row in output.tables[exits.SHARES].to_pylist()}
    assert shares[0.5]["mae_share"] == pytest.approx(-0.6)


def test_the_premium_captured_is_the_gross_over_the_credit_with_an_interval():
    found = exits.compute(held_view(), NONE, {}).items[exits.CAPTURED]
    shares = [50_000 / CREDIT, -80_000 / CREDIT, 100_000 / CREDIT]
    assert found["value"] == pytest.approx(np.mean(shares))
    assert found["ci"][0] < found["value"] < found["ci"][1]
    assert found["n"] == 3


def test_the_minute_path_is_unknown_and_says_why():
    found = exits.compute(held_view(), NONE, {}).items[exits.PATH]
    assert found["value"] is None
    assert "equity.parquet" in found["params"]["reason"]


def test_a_position_without_a_credit_or_an_mae_is_left_out_and_counted():
    legs, entry = straddle(DAYS[0], 1, 1_000, mae=None)
    bought = [leg | {"side": 1} for leg in straddle(DAYS[1], 2, 500)[0]]
    second = straddle(DAYS[1], 2, 500)[1]
    output = exits.compute(
        positions_view([(legs, entry), (tuple(bought), second)]), NONE, {}
    )
    found = output.items[exits.MAE]
    assert found["value"] is None
    assert found["params"]["left_out"] == {"no MAE": 1, "no net credit": 1}
    assert found["params"]["reason"] == "no position has both a credit and an MAE"
    assert output.tables[exits.STOPS].num_rows == 0


def test_the_figures_draw_the_sweeps_against_the_run_as_it_was():
    figures = exits.compute(held_view(), NONE, {}).figures
    assert sorted(figures) == sorted(exits.ANALYSIS.figures)
    spec = figure_spec(figures[exits.STOP_FIGURE])
    assert spec["data"][0]["x"][0] == pytest.approx(10.0)


def test_an_empty_view_draws_nothing():
    output = exits.compute(view_of([day_row(DAYS[0], 0)]), NONE, {})
    assert output.figures == {}
    assert output.items[exits.CAPTURED]["value"] is None


def test_a_leg_view_counts_legs():
    view = view_of([day_row(DAYS[0], 100)], [trade_row(DAYS[0], 100)])
    found = exits.compute(view, NONE, {}).items[exits.MAE]
    assert found["params"]["counted"] == "legs"
