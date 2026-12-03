import math
import tracemalloc

import numpy as np
import pytest
from builders import daily_view, session_dates, trade_row, view_of

from ssp_worker.analyses import montecarlo
from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.montecarlo import (
    ITEMS,
    compute,
    longest_run,
    ruin_of,
    simulate,
)
from ssp_worker.headline import drawdowns
from ssp_worker.inputs import InputRefused
from ssp_worker.report import figure_spec

TRADES = [500, -200, 300, -100, -150, 700, -50, 250, -400, 100, 60, -30]
PATHS = 2000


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


def at_least_a_run(length, trades, loss):
    win = 1 - loss
    survive = [1.0] * length
    for count in range(length, trades + 1):
        terms = [loss**step * win * survive[count - step - 1] for step in range(length)]
        survive.append(sum(terms))
    return 1 - survive[trades]


def within(share, expected, paths):
    return abs(share - expected) < 4 * math.sqrt(expected * (1 - expected) / paths)


def test_the_longest_run_is_the_plain_count_in_each_row():
    rows = rng().random((50, 30)) < 0.5
    assert longest_run(rows).tolist() == [plain_streak(row) for row in rows]


def test_a_row_all_lost_runs_its_length_and_one_never_lost_runs_none():
    rows = np.array([[True] * 4, [False] * 4, [True, False, True, True]])
    assert longest_run(rows).tolist() == [4, 0, 2]
    assert longest_run(np.array([[True], [False]])).tolist() == [1, 0]


def test_two_trades_with_replacement_give_their_four_paths_in_equal_shares():
    nets = np.array([10.0, -10.0])
    simulated = simulate(nets, 40_000, rng(), True)
    for value, expected in ((0, 0.25), (10, 0.5), (20, 0.25)):
        share = (simulated.max_drawdown == value).mean()
        assert within(share, expected, 40_000)
    for value, expected in ((20, 0.25), (0, 0.5), (-20, 0.25)):
        assert within((simulated.final_pnl == value).mean(), expected, 40_000)
    for value, expected in ((0, 0.25), (1, 0.5), (2, 0.25)):
        assert within((simulated.loss_streak == value).mean(), expected, 40_000)


def test_a_streak_of_k_losses_comes_at_the_reference_s_recursion_rate():
    nets = np.array([1.0] * 6 + [-1.0] * 4)
    trades = 50
    expanded = np.tile(nets, 5)
    simulated = simulate(expanded, 30_000, rng(4), True)
    for length in (4, 6, 8):
        expected = at_least_a_run(length, trades, 0.4)
        share = (simulated.loss_streak >= length).mean()
        assert within(share, expected, 30_000)


def test_the_recursion_checks_out_at_k_trades():
    assert at_least_a_run(3, 3, 0.4) == pytest.approx(0.4**3)


def test_a_reshuffle_keeps_every_trade_and_so_the_final_p_and_l():
    nets = np.array(TRADES, dtype=float)
    simulated = simulate(nets, PATHS, rng(), False)
    assert set(simulated.final_pnl.tolist()) == {float(sum(TRADES))}
    assert len(set(simulated.max_drawdown.tolist())) > 1


def test_paths_past_a_chunk_are_all_counted():
    nets = np.ones(500)
    simulated = simulate(nets, 9_000, rng(), True)
    assert len(simulated.final_pnl) == 9_000


def traced_peak(nets, paths):
    tracemalloc.start()
    try:
        simulate(nets, paths, rng(), True)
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
    nets = np.array(TRADES, dtype=float)
    simulated = simulate(nets, 200, rng(5), True)
    again = rng(5)
    drawn = nets[montecarlo.draw_rows(len(nets), 200, again, True)]
    assert simulated.max_drawdown.tolist() == drawdowns(drawn)[0].tolist()


def test_all_winners_have_no_drawdown_and_no_streak():
    simulated = simulate(np.array([5.0, 7.0, 9.0]), 100, rng(), True)
    assert simulated.max_drawdown.max() == 0
    assert simulated.loss_streak.max() == 0


def test_a_zero_trade_is_no_loss_and_breaks_a_streak():
    simulated = simulate(np.array([0.0, 0.0, 0.0]), 50, rng(), True)
    assert simulated.loss_streak.max() == 0


def test_the_fan_s_bands_are_ordered_and_it_ends_at_the_last_trade():
    simulated = simulate(np.array(TRADES, dtype=float), PATHS, rng(), True)
    fan = simulated.fan
    assert simulated.steps[-1] == len(TRADES)
    for low, high in ((5, 25), (25, 50), (50, 75), (75, 95)):
        assert (fan[low] <= fan[high]).all()
    assert fan[50][-1] == pytest.approx(np.median(simulated.final_pnl))


def test_a_long_trade_list_samples_the_fan_at_a_hundred_steps():
    simulated = simulate(np.ones(1000), 20, rng(), True)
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


def view_with_trades(capital=None):
    return daily_view(TRADES, capital=capital, sessions=250.0)


def test_its_items_are_median_and_a_five_to_ninety_five_spread():
    output = compute(view_with_trades(), seeded(), {"reps": 500})
    found = output.items["montecarlo.resampled.max_drawdown"]
    assert found["n"] == len(TRADES)
    assert found["seed"] == "9"
    assert found["params"]["assumes"] == "exchangeable, independent trades"
    low, high = found["ci"]
    assert low <= found["value"] <= high
    assert set(output.items) == set(ITEMS)
    assert "montecarlo.reshuffled.final_pnl" not in output.items


def test_with_capital_ruin_is_measured_at_total_loss_unless_told_a_level():
    view = view_with_trades(capital=1_000)
    total = compute(view, seeded(), {"reps": 2000}).items["montecarlo.ruin"]
    half = compute(view, seeded(), {"reps": 2000, "ruin_level": 0.25}).items[
        "montecarlo.ruin"
    ]
    assert total["params"]["ruin_level"] == 1.0
    assert half["params"]["ruin_level"] == 0.25
    assert half["value"] > total["value"]
    assert total["ci"][0] <= total["value"] <= total["ci"][1]


def test_without_capital_ruin_names_what_it_needs():
    found = compute(view_with_trades(), seeded(), {"reps": 50}).items["montecarlo.ruin"]
    assert (found["value"], found["needs"]) == (None, "capital")


def test_the_tables_and_figures_are_written_and_validate():
    output = compute(view_with_trades(), seeded(), {"reps": 200})
    rows = output.tables["montecarlo"].to_pylist()
    assert {row["sampling"] for row in rows} == {"resampled", "reshuffled"}
    assert {row["percentile"] for row in rows} == {5, 25, 50, 75, 95, 99}
    fan = output.tables["montecarlo_fan"]
    assert fan.column_names == ["trade", "p5", "p25", "p50", "p75", "p95"]
    assert len(figure_spec(output.figures["montecarlo_fan"])["data"]) == 3
    figure_spec(output.figures["montecarlo_drawdown"])


def test_the_same_seed_gives_the_same_items_and_another_others():
    view = view_with_trades()
    first = compute(view, seeded(1), {"reps": 200}).items
    assert first == compute(view, seeded(1), {"reps": 200}).items
    other = compute(view, seeded(2), {"reps": 200}).items
    key = "montecarlo.resampled.final_pnl"
    assert first[key]["ci"] != other[key]["ci"]


def test_no_trades_or_an_unknown_trade_leaves_every_item_null():
    output = compute(daily_view([0, 0, 0]), seeded(), {})
    assert output.items["montecarlo.ruin"]["value"] is None
    assert output.items["montecarlo.ruin"]["params"]["reason"] == "no trades"
    when = session_dates(2)
    rows = [trade_row(when[0], 5), trade_row(when[1], 0, trade_id=2, net_pnl=None)]
    unknown = compute(view_of([], rows), seeded(), {})
    key = "montecarlo.resampled.max_drawdown"
    assert unknown.items[key]["value"] is None
    assert unknown.items[key]["n"] == 2
    assert unknown.items[key]["params"]["reason"] == "a trade of unknown P&L"
    assert unknown.tables == {}


def test_an_unknown_item_keeps_the_method_and_unit_it_has_when_known():
    known = compute(view_with_trades(capital=1_000), seeded(), {"reps": 50}).items
    rows = [trade_row(session_dates(1)[0], 0, net_pnl=None)]
    unknown = compute(view_of([], rows, capital=1_000), seeded(), {}).items
    assert set(unknown) == set(known) == set(ITEMS)
    for key in ITEMS:
        assert unknown[key]["value"] is None
        assert unknown[key]["method"] == known[key]["method"]
        assert unknown[key]["unit"] == known[key]["unit"]
        assert unknown[key]["params"]["assumes"] == known[key]["params"]["assumes"]


@pytest.mark.parametrize("level", [0, -0.5, 1.5, "0.5", True])
def test_a_ruin_level_outside_zero_to_one_is_refused(level):
    with pytest.raises(InputRefused, match="ruin_level"):
        compute(view_with_trades(), seeded(), {"ruin_level": level})
