from dataclasses import replace
from datetime import date

import numpy as np
import pytest
from decision_views import position, positions_view, straddle

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.decisions import exits, exits_sweep
from ssp_worker.report import figure_spec

NONE = Seeded("1", np.random.default_rng(1))
DAYS = [date(2026, 10, 12), date(2026, 10, 13), date(2026, 10, 14), date(2026, 10, 15)]
CREDIT = 2 * 10_000 * 65
EXIT_VALUE = 2 * 9_000 * 65
ONE_PCT = 10_000_000


def with_slippage(view, ppb, scope=None):
    settings = {"slippage_pct_ppb": ppb}
    if scope is not None:
        settings["slippage_scope"] = scope
    return replace(view, record=view.record | {"settings": settings})


def one_stopped(costs=0, **changed):
    legs, entry = straddle(DAYS[0], 1, 1_000, mae=int(-0.6 * CREDIT), **changed)
    entry = entry | {"net_pnl": entry["net_pnl"] - costs * 10**9}
    return positions_view([(legs, entry)])


def row_at(output, name, level):
    return next(
        row
        for row in output.tables[name].to_pylist()
        if row["level"] == pytest.approx(level)
    )


def test_a_stop_pays_the_view_s_slippage_on_its_closing_value_at_the_level():
    view = with_slippage(one_stopped(costs=300), ONE_PCT)
    row = row_at(exits.compute(view, NONE, {}), exits.STOPS, 0.5)
    closing = 1.5 * CREDIT
    own_exit = 0.01 * EXIT_VALUE
    costs = 300 - own_exit + 0.01 * closing
    assert row["total_net_pnl"] == pytest.approx(-0.5 * CREDIT - costs)


def test_a_view_slipping_its_exits_only_charges_the_stop_alike():
    view = with_slippage(one_stopped(costs=300), ONE_PCT, "exit_only")
    row = row_at(exits.compute(view, NONE, {}), exits.STOPS, 0.5)
    costs = 300 - 0.01 * EXIT_VALUE + 0.01 * 1.5 * CREDIT
    assert row["total_net_pnl"] == pytest.approx(-0.5 * CREDIT - costs)


def test_a_view_slipping_its_entries_only_leaves_the_stop_at_its_own_costs():
    view = with_slippage(one_stopped(costs=300), ONE_PCT, "entry_only")
    row = row_at(exits.compute(view, NONE, {}), exits.STOPS, 0.5)
    assert row["total_net_pnl"] == pytest.approx(-0.5 * CREDIT - 300)


def test_an_exit_settled_at_expiry_paid_no_slippage_but_the_stop_does():
    legs, entry = straddle(DAYS[0], 1, 1_000, mae=int(-0.6 * CREDIT))
    legs = tuple(leg | {"exit_reason": "expiry"} for leg in legs)
    view = with_slippage(positions_view([(legs, entry)]), ONE_PCT)
    row = row_at(exits.compute(view, NONE, {}), exits.STOPS, 0.5)
    assert row["total_net_pnl"] == pytest.approx(-0.5 * CREDIT - 0.015 * CREDIT)


def test_a_target_pays_the_view_s_slippage_on_its_closing_value_too():
    legs, entry = straddle(DAYS[0], 1, 1_000, mae=-1, mfe=int(0.6 * CREDIT))
    view = with_slippage(positions_view([(legs, entry)]), ONE_PCT)
    row = row_at(exits.compute(view, NONE, {}), exits.TARGETS, 0.5)
    costs = -0.01 * EXIT_VALUE + 0.01 * 0.5 * CREDIT
    assert row["total_net_pnl"] == pytest.approx(0.5 * CREDIT - costs)


def winged():
    legs = straddle(DAYS[1], 2, 500)[0]
    wing = legs[1] | {"side": 1, "entry_price": 1_000, "trade_id": 9}
    legs = (*legs, wing)
    return legs, position(2, legs, 500, mae=int(-0.6 * CREDIT))


def test_a_bought_leg_is_left_out_when_the_view_slips_the_stop():
    calls = straddle(DAYS[0], 1, 1_000, mae=int(-0.6 * CREDIT))
    view = with_slippage(positions_view([calls, winged()]), ONE_PCT)
    output = exits.compute(view, NONE, {})
    assert row_at(output, exits.STOPS, 0.5)["positions"] == 1
    found = output.items[exits.STOP_IN_SAMPLE]
    assert found["params"]["left_out"] == {exits_sweep.BOUGHT: 1}


def test_a_bought_leg_is_swept_at_the_level_when_the_view_sets_no_slippage():
    output = exits.compute(positions_view([winged()]), NONE, {})
    assert row_at(output, exits.STOPS, 0.5)["positions"] == 1


def test_the_best_level_is_marked_in_sample_once():
    held = [
        straddle(DAYS[0], 1, -0.9 * CREDIT, mae=int(-0.95 * CREDIT)),
        straddle(DAYS[1], 2, 0.5 * CREDIT, mae=int(-0.25 * CREDIT)),
    ]
    output = exits.compute(positions_view(held), NONE, {})
    rows = output.tables[exits.STOPS].to_pylist()
    marked = [row for row in rows if row["best_in_sample"]]
    assert len(marked) == 1
    assert marked[0]["total_net_pnl"] == max(row["total_net_pnl"] for row in rows)
    assert marked[0]["level"] == pytest.approx(0.3)


def test_the_in_sample_item_is_the_best_level_s_change_and_says_it_is_in_sample():
    held = [
        straddle(DAYS[0], 1, -0.9 * CREDIT, mae=int(-0.95 * CREDIT)),
        straddle(DAYS[1], 2, 0.5 * CREDIT, mae=int(-0.25 * CREDIT)),
    ]
    found = exits.compute(positions_view(held), NONE, {}).items[exits.STOP_IN_SAMPLE]
    assert found["value"] == pytest.approx(0.6 * CREDIT)
    assert found["unit"] == "paise"
    assert found["params"]["level"] == pytest.approx(0.3)
    assert found["params"]["in_sample"] is True
    assert "30% of the credit" in found["params"]["reading"]
    assert "the view sets no slippage percentage" in found["params"]["reading"]


def split_view():
    held = [
        straddle(DAYS[0], 1, -0.9 * CREDIT, mae=int(-0.95 * CREDIT)),
        straddle(DAYS[1], 2, 0.5 * CREDIT, mae=int(-0.25 * CREDIT)),
        straddle(DAYS[2], 3, 80_000, mae=int(-0.35 * CREDIT)),
        straddle(DAYS[3], 4, -0.5 * CREDIT, mae=int(-0.6 * CREDIT)),
    ]
    return positions_view(held)


def test_the_split_half_picks_on_the_first_half_and_scores_on_the_second():
    found = exits.compute(split_view(), NONE, {}).items[exits.STOP_SPLIT_HALF]
    assert found["params"]["level"] == pytest.approx(0.3)
    second = (-0.3 * CREDIT - 80_000) + (-0.3 * CREDIT + 0.5 * CREDIT)
    assert found["value"] == pytest.approx(second)
    assert found["params"]["first_half_change"] == pytest.approx(0.6 * CREDIT)
    assert found["params"]["first_days"] == 2
    assert found["params"]["second_days"] == 2
    assert "first 2 of 4 days" in found["params"]["reading"]


def test_the_in_sample_best_beside_the_split_half_reads_better():
    items = exits.compute(split_view(), NONE, {}).items
    assert items[exits.STOP_IN_SAMPLE]["value"] > items[exits.STOP_SPLIT_HALF]["value"]


def test_the_split_half_needs_positions_in_both_halves():
    held = [
        straddle(DAYS[0], 1, 1_000, mae=int(-0.6 * CREDIT)),
        straddle(DAYS[0], 2, 1_000, mae=int(-0.6 * CREDIT), hour=10),
    ]
    view = positions_view(held, {DAYS[0]: 2_000, DAYS[1]: 0})
    found = exits.compute(view, NONE, {}).items[exits.STOP_SPLIT_HALF]
    assert found["value"] is None
    assert found["params"]["reason"] == exits_sweep.NO_HALF


def test_the_split_half_needs_two_days():
    view = positions_view([straddle(DAYS[0], 1, 1_000, mae=int(-0.6 * CREDIT))])
    found = exits.compute(view, NONE, {}).items[exits.TARGET_SPLIT_HALF]
    assert found["value"] is None
    assert found["params"]["reason"] == exits_sweep.NO_HALVES


def test_a_position_of_unknown_net_leaves_the_picks_unknown_and_counted():
    known = [straddle(DAYS[0], 1, 1_000, mae=int(-0.6 * CREDIT))]
    legs, entry = straddle(DAYS[1], 2, 1_000, mae=int(-0.6 * CREDIT))
    unknown = (legs, entry | {"net_pnl": None})
    view = positions_view(known + [unknown], {DAYS[0]: 1_000, DAYS[1]: None})
    items = exits.compute(view, NONE, {}).items
    for name in (exits.STOP_IN_SAMPLE, exits.STOP_SPLIT_HALF):
        assert items[name]["value"] is None
        assert items[name]["params"]["reason"] == "positions of unknown P&L: 1 of 2"
    assert items[exits.STOP_IN_SAMPLE]["params"]["left_out"] == {
        exits_sweep.UNKNOWN_NET: 1
    }


def test_the_target_items_pick_among_the_target_levels():
    held = [
        straddle(day, place + 1, 1_000, mae=-1, mfe=int(0.6 * CREDIT))
        for place, day in enumerate(DAYS)
    ]
    items = exits.compute(positions_view(held), NONE, {}).items
    assert items[exits.TARGET_IN_SAMPLE]["params"]["level"] in exits.TARGET_LEVELS
    assert items[exits.TARGET_SPLIT_HALF]["params"]["level"] in exits.TARGET_LEVELS


def test_when_no_level_fires_the_items_say_so_and_nothing_is_marked_or_picked():
    output = exits.compute(split_view(), NONE, {})
    found = output.items[exits.TARGET_IN_SAMPLE]
    assert found["value"] is None
    assert found["params"]["reason"] == exits_sweep.NO_FIRED
    assert "level" not in found["params"]
    split = output.items[exits.TARGET_SPLIT_HALF]
    assert split["value"] is None
    assert split["params"]["reason"] == exits_sweep.NO_FIRED_FIRST
    rows = output.tables[exits.TARGETS].to_pylist()
    assert {row["stopped"] for row in rows} == {0}
    assert not any(row["best_in_sample"] for row in rows)
    assert "best in sample" not in str(figure_spec(output.figures[exits.TARGET_FIGURE]))


def test_a_level_no_position_reached_is_never_the_pick():
    held = [straddle(DAYS[0], 1, 0.5 * CREDIT, mae=int(-0.25 * CREDIT))]
    output = exits.compute(positions_view(held), NONE, {})
    found = output.items[exits.STOP_IN_SAMPLE]
    assert found["params"]["level"] == pytest.approx(0.1)
    assert found["value"] == pytest.approx(-0.6 * CREDIT)
    marked = [r for r in output.tables[exits.STOPS].to_pylist() if r["best_in_sample"]]
    assert [row["level"] for row in marked] == [pytest.approx(0.1)]


def test_the_sweep_figure_marks_the_best_level_in_sample():
    figure = exits.compute(split_view(), NONE, {}).figures[exits.STOP_FIGURE]
    spec = figure_spec(figure)
    marked = [
        trace for trace in spec["data"] if trace["name"] == "best on these same trades"
    ]
    assert marked[0]["x"] == [pytest.approx(40.0)]


def test_the_items_keep_one_method_and_unit_whether_known_or_not():
    known = exits.compute(split_view(), NONE, {}).items
    empty = exits.compute(positions_view([], {DAYS[0]: 0}), NONE, {}).items
    for name in exits.SWEEP_ITEMS:
        assert known[name]["method"] == empty[name]["method"]
        assert known[name]["unit"] == empty[name]["unit"]
        assert empty[name]["params"]["reason"]
