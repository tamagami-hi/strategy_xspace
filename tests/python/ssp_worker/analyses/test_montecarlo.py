import math
import tracemalloc

import numpy as np
import pytest
from builders import daily_view, day_row, session_dates, view_of

from ssp_worker.analyses import montecarlo
from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.montecarlo import (
    ITEMS,
    block_index,
    compute,
    longest_run,
    ruin_of,
    simulate,
)
from ssp_worker.headline import drawdowns
from ssp_worker.inputs import InputRefused
from ssp_worker.report import figure_spec

DAYS = [500, -200, 300, -100, -150, 700, -50, 250, -400, 100, 60, -30, 0, 90]
PATHS = 2000
FINAL = "montecarlo.days.final_pnl"
SPREAD_KEY = "spread_of_paths"
SPLIT = 10_000_000.0


def seeded(seed=1):
    return Seeded("9", np.random.default_rng(seed))


def rng(seed=1):
    return np.random.default_rng(seed)


def plain_streak(row):
    best = run = 0
    for losing in row:
        run = run + 1 if losing else 0
        best = max(best, run)
    return best


def within(share, expected, paths):
    return abs(share - expected) < 4 * math.sqrt(expected * (1 - expected) / paths)


def test_the_longest_run_is_the_plain_count_in_each_row():
    rows = rng().random((50, 30)) < 0.5
    assert longest_run(rows).tolist() == [plain_streak(row) for row in rows]


def test_a_row_all_lost_runs_its_length_and_one_never_lost_runs_none():
    rows = np.array([[True] * 4, [False] * 4, [True, False, True, True]])
    assert longest_run(rows).tolist() == [4, 0, 2]
    assert longest_run(np.array([[True], [False]])).tolist() == [1, 0]


def test_a_path_is_whole_days_in_runs_that_follow_the_calendar_round_the_end():
    index = block_index(50, 5.0, 400, rng())
    steps = np.diff(index, axis=1) % 50
    fresh = steps != 1
    assert index.min() >= 0 and index.max() < 50
    assert fresh.sum(axis=1).mean() + 1 == pytest.approx(1 + 49 / 5, rel=0.05)


def test_with_a_block_of_one_day_each_day_is_drawn_on_its_own():
    nets = np.array([10.0, -10.0])
    simulated = simulate(nets, 1.0, 40_000, rng())
    for value, expected in ((0, 0.25), (10, 0.5), (20, 0.25)):
        assert within((simulated.max_drawdown == value).mean(), expected, 40_000)
    for value, expected in ((20, 0.25), (0, 0.5), (-20, 0.25)):
        assert within((simulated.final_pnl == value).mean(), expected, 40_000)
    for value, expected in ((0, 0.25), (1, 0.5), (2, 0.25)):
        assert within((simulated.loss_streak == value).mean(), expected, 40_000)


def test_long_blocks_keep_a_losing_streak_together_where_single_days_break_it():
    nets = np.array([5.0] * 20 + [-3.0] * 4 + [5.0] * 20)
    kept = simulate(nets, SPLIT, 4_000, rng(2))
    single = simulate(nets, 1.0, 4_000, rng(2))
    assert within((kept.loss_streak >= 4).mean(), 41 / 44, 4_000)
    assert (single.loss_streak >= 4).mean() < 0.1


def test_paths_past_a_chunk_are_all_counted():
    simulated = simulate(np.ones(500), 3.0, 9_000, rng())
    assert len(simulated.final_pnl) == 9_000


def traced_peak(nets, paths):
    tracemalloc.start()
    try:
        simulate(nets, 4.0, paths, rng())
        return tracemalloc.get_traced_memory()[1]
    finally:
        tracemalloc.stop()


def test_the_paths_hold_a_chunk_of_equity_at_a_time_never_every_path_s(monkeypatch):
    monkeypatch.setattr(montecarlo, "CHUNK_CELLS", 200_000)
    nets = rng(3).normal(0, 100, 4_000).round()
    few, many = traced_peak(nets, 100), traced_peak(nets, 2_000)
    every_path = 2_000 * 4_000 * 8
    assert many - few < every_path / 10


def test_each_path_s_deepest_drawdown_is_the_headline_s_from_a_peak_of_zero():
    nets = np.array(DAYS, dtype=float)
    simulated = simulate(nets, 3.0, 200, rng(5))
    drawn = nets[block_index(len(nets), 3.0, 200, rng(5))]
    assert simulated.max_drawdown.tolist() == drawdowns(drawn)[0].tolist()


def test_all_winning_days_have_no_drawdown_and_no_streak():
    simulated = simulate(np.array([5.0, 7.0, 9.0]), 2.0, 100, rng())
    assert simulated.max_drawdown.max() == 0
    assert simulated.loss_streak.max() == 0


def test_a_day_with_no_trade_is_no_loss_and_ends_a_streak():
    simulated = simulate(np.array([-1.0, 0.0, -1.0]), 1.0, 2_000, rng())
    assert simulated.loss_streak.max() == 3
    assert simulated.loss_streak.min() == 0


def test_the_fan_s_bands_are_ordered_and_it_ends_at_the_last_day():
    simulated = simulate(np.array(DAYS, dtype=float), 3.0, PATHS, rng())
    fan = simulated.fan
    assert simulated.steps[-1] == len(DAYS)
    for low, high in ((5, 25), (25, 50), (50, 75), (75, 95)):
        assert (fan[low] <= fan[high]).all()
    assert fan[50][-1] == pytest.approx(np.median(simulated.final_pnl))


def test_a_long_run_samples_the_fan_at_a_hundred_steps():
    simulated = simulate(np.ones(1000), 5.0, 20, rng())
    assert len(simulated.steps) == 100
    assert simulated.steps[-1] == 1000


def test_ruin_touches_the_level_and_its_interval_is_clopper_pearson():
    lowest = np.array([-100.0, -50.0, -49.0, 0.0])
    share, ci = ruin_of(lowest, 100.0, 0.5)
    assert share == 0.5
    assert ci == pytest.approx([0.0676, 0.9324], abs=1e-4)


def test_no_ruin_in_many_paths_is_bounded_at_about_three_over_the_paths():
    share, ci = ruin_of(np.zeros(10_000), 100.0, 1.0)
    assert share == 0
    assert ci[0] == 0
    assert ci[1] == pytest.approx(3 / 10_000, rel=0.25)


def view_of_days(capital=None):
    return daily_view(DAYS, capital=capital, sessions=250.0)


def test_its_items_are_a_median_and_a_five_to_ninety_five_spread_over_days():
    output = compute(view_of_days(), seeded(), {"reps": 500})
    found = output.items["montecarlo.days.max_drawdown"]
    assert found["n"] == len(DAYS)
    assert found["seed"] == "9"
    assert found["params"]["block"] >= 1
    assert "whole days" in found["params"]["sampling"]
    assert "counted" not in found["params"]
    low, high = found["ci"]
    assert low <= found["value"] <= high
    assert set(output.items) == set(ITEMS)
    assert (
        found["params"]["interval"]
        == "the 5th to the 95th percentile across the paths, a 90% range"
    )


def test_the_trade_resampling_s_keys_are_no_longer_written():
    items = compute(view_of_days(capital=1_000), seeded(), {"reps": 50}).items
    assert ITEMS == (
        "montecarlo.days.max_drawdown",
        "montecarlo.days.loss_streak",
        "montecarlo.days.final_pnl",
        "montecarlo.days.ruin",
    )
    assert not [key for key in items if key.startswith("montecarlo.resampled")]
    assert "montecarlo.ruin" not in items


def test_the_longest_losing_streak_is_counted_in_days():
    found = compute(view_of_days(), seeded(), {"reps": 50}).items
    assert found["montecarlo.days.loss_streak"]["unit"] == "days"


def test_with_capital_ruin_is_measured_at_total_loss_unless_told_a_level():
    view = view_of_days(capital=1_000)
    total = compute(view, seeded(), {"reps": 2000}).items["montecarlo.days.ruin"]
    half = compute(view, seeded(), {"reps": 2000, "ruin_level": 0.25}).items[
        "montecarlo.days.ruin"
    ]
    assert total["params"]["ruin_level"] == 1.0
    assert half["params"]["ruin_level"] == 0.25
    assert half["value"] > total["value"]
    assert total["ci"][0] <= total["value"] <= total["ci"][1]


def test_without_capital_ruin_names_what_it_needs():
    items = compute(view_of_days(), seeded(), {"reps": 50}).items
    found = items["montecarlo.days.ruin"]
    assert (found["value"], found["needs"]) == (None, "capital")


def test_the_tables_and_figures_are_written_and_validate():
    output = compute(view_of_days(), seeded(), {"reps": 200})
    rows = output.tables["montecarlo"].to_pylist()
    assert {row["sampling"] for row in rows} == {"day_blocks"}
    assert {row["percentile"] for row in rows} == {5, 25, 50, 75, 95, 99}
    fan = output.tables["montecarlo_fan"]
    assert fan.column_names == ["session", "p5", "p25", "p50", "p75", "p95"]
    assert len(figure_spec(output.figures["montecarlo_fan"])["data"]) == 3
    figure_spec(output.figures["montecarlo_drawdown"])


def test_the_same_seed_gives_the_same_items_and_another_others():
    view = view_of_days()
    first = compute(view, seeded(1), {"reps": 200}).items
    assert first == compute(view, seeded(1), {"reps": 200}).items
    other = compute(view, seeded(2), {"reps": 200}).items
    assert first[FINAL]["params"][SPREAD_KEY] != other[FINAL]["params"][SPREAD_KEY]
    fall = "montecarlo.days.max_drawdown"
    assert first[fall]["ci"] != other[fall]["ci"]


def test_the_simulated_profit_gives_the_spread_of_its_paths_and_no_likely_range():
    output = compute(view_of_days(), seeded(), {"reps": 500})
    found = output.items[FINAL]
    assert found["ci"] is None
    low, high = found["params"][SPREAD_KEY]
    assert low < found["value"] < high
    rows = {
        row["percentile"]: row["value"]
        for row in output.tables["montecarlo"].to_pylist()
        if row["measure"] == "final_pnl"
    }
    assert [rows[5], rows[50], rows[95]] == [low, found["value"], high]
    assert "simulated paths" in found["params"]["reading"]
    assert "interval" not in found["params"]


def reason(view):
    output = compute(view, seeded(), {"reps": 20})
    assert output.tables == {} and output.figures == {}
    found = {item["params"].get("reason") for item in output.items.values()}
    assert len(found) == 1
    return found.pop()


def test_too_few_days_an_unknown_day_or_days_that_do_not_vary_say_why():
    assert reason(daily_view(DAYS[:10])) == "fewer than 11 days: 10"
    assert reason(daily_view([0] * 12)) == "the days do not vary"
    when = session_dates(12)
    rows = [day_row(day, 5) for day in when[:-1]]
    rows.append(day_row(when[-1], None, net_pnl=None))
    assert reason(view_of(rows)) == "a day of unknown P&L"


def test_an_unknown_item_keeps_the_method_and_unit_it_has_when_known():
    known = compute(view_of_days(capital=1_000), seeded(), {"reps": 50}).items
    unknown = compute(daily_view(DAYS[:3], capital=1_000), seeded(), {}).items
    assert set(unknown) == set(known) == set(ITEMS)
    for key in ITEMS:
        assert unknown[key]["value"] is None
        assert unknown[key]["method"] == known[key]["method"]
        assert unknown[key]["unit"] == known[key]["unit"]
        assert unknown[key]["params"]["assumes"] == known[key]["params"]["assumes"]


@pytest.mark.parametrize("level", [0, -0.5, 1.5, "0.5", True])
def test_a_ruin_level_outside_zero_to_one_is_refused(level):
    with pytest.raises(InputRefused, match="ruin_level"):
        compute(view_of_days(), seeded(), {"ruin_level": level})
