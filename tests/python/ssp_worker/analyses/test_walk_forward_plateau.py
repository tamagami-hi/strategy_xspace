import pytest
from builders import session_dates, sweep_of, trial_of
from test_walk_forward import DAYS, NONE, walked

from ssp_worker.analyses.walk_forward import compute
from ssp_worker.report import figure_spec

LONG = session_dates(130)


def long_walk(sessions):
    rows = [
        trial_of(0, [10] * 5, {"sl": 10}, is_oos=False, window=0, start=LONG[0]),
        trial_of(1, [5] * sessions, {"sl": 10}, is_oos=True, window=0, start=LONG[5]),
    ]
    return sweep_of(rows, kind="walk_forward")


def test_on_short_windows_the_efficiency_is_kept_but_marked_as_no_headline():
    found = compute(walked(), NONE, {}).items["walk_forward.efficiency"]
    assert found["value"] == pytest.approx((20 / 4) / (170 / 4))
    assert found["params"]["shortest_window_sessions"] == 2
    assert found["params"]["short_windows"] == (
        "the shortest out-of-sample window has 2 sessions, under 60: "
        "read the ratio as a note, not a headline"
    )


def test_on_windows_of_sixty_sessions_or_more_the_efficiency_carries_no_mark():
    found = compute(long_walk(60), NONE, {}).items["walk_forward.efficiency"]
    assert found["value"] == pytest.approx(0.5)
    assert found["params"]["shortest_window_sessions"] == 60
    assert "short_windows" not in found["params"]
    short = compute(long_walk(59), NONE, {}).items["walk_forward.efficiency"]
    assert short["params"]["short_windows"].startswith(
        "the shortest out-of-sample window has 59 sessions"
    )


def grid_walk():
    trained = [
        ({"sl": 10, "tp": 1}, [10]),
        ({"sl": 20, "tp": 1}, [40]),
        ({"sl": 30, "tp": 1}, [30]),
        ({"sl": 40, "tp": 1}, [0]),
        ({"sl": 20, "tp": 2}, [20]),
        ({"sl": 10, "tp": 2}, [35]),
    ]
    rows = [
        trial_of(i, nets, params, is_oos=False, window=0, start=DAYS[0])
        for i, (params, nets) in enumerate(trained)
    ]
    rows.append(
        trial_of(6, [5], {"sl": 20, "tp": 1}, is_oos=True, window=0, start=DAYS[2])
    )
    return sweep_of(rows, kind="walk_forward")


def test_the_plateau_compares_the_chosen_with_its_next_values_one_parameter_apart():
    found = compute(grid_walk(), NONE, {}).items["walk_forward.plateau"]
    assert found["value"] == pytest.approx(((10 + 30 + 20) / 3) / 40)
    assert found["unit"] == "ratio"
    assert found["n"] == 1
    window = found["params"]["windows"][0]
    assert window["chosen_trial"] == 1
    assert window["neighbours"] == [0, 2, 4]
    assert window["neighbour_mean"] == pytest.approx(20)
    assert "out-of-sample" in found["params"]["in_sample_only"]


def test_the_plateau_table_holds_every_in_sample_trial_of_each_window():
    rows = compute(grid_walk(), NONE, {}).tables["walk_forward_plateau"].to_pylist()
    assert [row["trial_index"] for row in rows] == [0, 1, 2, 3, 4, 5]
    assert [row["chosen"] for row in rows] == [False, True, False, False, False, False]
    assert [row["neighbour"] for row in rows] == [True, False, True, False, True, False]
    assert rows[1]["in_sample_objective"] == 40
    assert rows[1]["parameters"] == '{"sl": 20, "tp": 1}'


def test_two_parameters_draw_a_heatmap_with_the_chosen_cell_for_each_window():
    figures = compute(grid_walk(), NONE, {}).figures
    spec = figure_spec(figures["walk_forward_plateau_0"])["data"][0]
    assert spec["type"] == "heatmap"
    assert spec["x"] == ["10", "20", "30", "40"]
    assert spec["y"] == ["1", "2"]
    assert spec["z"] == [[10, 40, 30, 0], [35, 20, None, None]]


def test_one_parameter_draws_bars_over_its_values():
    spec = figure_spec(compute(walked(), NONE, {}).figures["walk_forward_plateau_1"])
    assert spec["data"][0]["type"] == "bar"
    assert spec["data"][0]["x"] == ["10", "20"]
    assert spec["data"][0]["y"] == [100, 3]


def test_a_chosen_trial_with_no_neighbour_leaves_the_plateau_unknown_and_says_why():
    rows = [
        trial_of(0, [10], {"sl": 10}, is_oos=False, window=0),
        trial_of(1, [10], {"sl": 10}, is_oos=True, window=0, start=DAYS[1]),
    ]
    found = compute(sweep_of(rows, kind="walk_forward"), NONE, {}).items[
        "walk_forward.plateau"
    ]
    assert found["value"] is None
    assert found["params"]["reason"] == "windows [0] have no ratio to their neighbours"
    assert found["params"]["windows"][0]["reason"] == (
        "no trial one step from the chosen in one parameter"
    )


def test_a_chosen_objective_not_above_zero_gives_no_ratio():
    rows = [
        trial_of(0, [-10], {"sl": 10}, is_oos=False, window=0),
        trial_of(1, [-20], {"sl": 20}, is_oos=False, window=0),
        trial_of(2, [10], {"sl": 10}, is_oos=True, window=0, start=DAYS[1]),
    ]
    found = compute(sweep_of(rows, kind="walk_forward"), NONE, {}).items[
        "walk_forward.plateau"
    ]
    assert found["value"] is None
    assert found["params"]["windows"][0]["reason"] == (
        "the chosen trial's net_pnl is not above zero"
    )


def test_a_minimised_objective_reads_the_chosen_over_its_neighbours():
    rows = [
        trial_of(
            0,
            [1],
            {"sl": 10},
            is_oos=False,
            window=0,
            score=4.0,
            objective="max_drawdown",
        ),
        trial_of(
            1,
            [1],
            {"sl": 20},
            is_oos=False,
            window=0,
            score=8.0,
            objective="max_drawdown",
        ),
        trial_of(
            2,
            [1],
            {"sl": 10},
            is_oos=True,
            window=0,
            score=1.0,
            objective="max_drawdown",
            start=DAYS[1],
        ),
    ]
    sweep = sweep_of(rows, kind="walk_forward", objective="max_drawdown")
    found = compute(sweep, NONE, {}).items["walk_forward.plateau"]
    assert found["value"] == pytest.approx(0.5)


def test_with_no_window_the_plateau_is_unknown():
    found = compute(sweep_of([], kind="walk_forward"), NONE, {}).items
    assert found["walk_forward.plateau"]["value"] is None
