from dataclasses import replace

import numpy as np
import pyarrow as pa
import pytest
from builders import session_dates, sweep_of, trial_of

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.walk_forward import compute, windows_of
from ssp_worker.inputs import InputRefused
from ssp_worker.report import figure_spec

NONE = Seeded("1", np.random.default_rng(1))
DAYS = session_dates(20)


def walked():
    return sweep_of(
        [
            trial_of(0, [10, 20], {"sl": 10}, is_oos=False, window=0, start=DAYS[0]),
            trial_of(1, [30, 40], {"sl": 20}, is_oos=False, window=0, start=DAYS[0]),
            trial_of(2, [5, -15], {"sl": 20}, is_oos=True, window=0, start=DAYS[2]),
            trial_of(3, [50, 50], {"sl": 10}, is_oos=False, window=1, start=DAYS[4]),
            trial_of(4, [1, 2], {"sl": 20}, is_oos=False, window=1, start=DAYS[4]),
            trial_of(5, [20, 10], {"sl": 10}, is_oos=True, window=1, start=DAYS[6]),
        ],
        kind="walk_forward",
    )


def test_each_window_pairs_its_best_in_sample_trial_with_its_tested_one():
    windows, incomplete = windows_of(walked())
    assert incomplete == []
    assert [(w.number, w.chosen.index, w.tested.index) for w in windows] == [
        (0, 1, 2),
        (1, 3, 5),
    ]


def test_a_minimised_objective_chooses_the_lowest_in_sample():
    rows = [
        trial_of(0, [1], is_oos=False, window=0, score=9.0, objective="max_drawdown"),
        trial_of(1, [1], is_oos=False, window=0, score=2.0, objective="max_drawdown"),
        trial_of(
            2,
            [1],
            is_oos=True,
            window=0,
            score=1.0,
            objective="max_drawdown",
            start=DAYS[1],
        ),
    ]
    sweep = sweep_of(rows, kind="walk_forward", objective="max_drawdown")
    assert windows_of(sweep)[0][0].chosen.index == 1


def test_a_tie_in_sample_goes_to_the_lower_trial_as_rust_s_order_does():
    rows = [
        trial_of(4, [1], is_oos=False, window=0, score=5.0),
        trial_of(2, [1], is_oos=False, window=0, score=5.0),
        trial_of(5, [1], is_oos=True, window=0, start=DAYS[1]),
    ]
    sweep = sweep_of(rows, kind="walk_forward")
    assert windows_of(sweep)[0][0].chosen.index == 2


def test_the_stitched_p_and_l_is_only_the_out_of_sample_windows():
    items = compute(walked(), NONE, {}).items
    assert items["walk_forward.net_pnl"]["value"] == 5 - 15 + 20 + 10
    assert items["walk_forward.net_pnl"]["n"] == 4
    assert items["walk_forward.net_pnl"]["params"]["windows"] == 2


def test_an_intraday_walk_forward_says_it_had_nothing_to_purge():
    sweep = replace(walked(), embargo=0)
    params = compute(sweep, NONE, {}).items["walk_forward.net_pnl"]["params"]
    assert params["embargo_sessions"] == 0
    assert params["purge"] == "no position outlives a session, so nothing is purged"


def test_a_held_walk_forward_names_its_embargo_even_when_a_day_is_unknown():
    trials = list(walked().trials)
    days = trials[2].daily
    column = days.schema.get_field_index("net_pnl")
    unknown = days.set_column(column, "net_pnl", pa.array([5, None], pa.int64()))
    trials[2] = replace(trials[2], daily=unknown)
    sweep = replace(walked(), trials=tuple(trials), embargo=3)
    params = compute(sweep, NONE, {}).items["walk_forward.net_pnl"]["params"]
    assert params["reason"] == "a day of unknown P&L"
    assert params["embargo_sessions"] == 3
    assert params["purge"] == (
        "everything entered at or after the first spanning trade's decision is held "
        "out, companion legs and later trades too, even those closed inside the "
        "in-sample, and an embargo follows"
    )


def counted(counts):
    trials = [
        replace(trial, metrics=trial.metrics | {"trades_dropped": counts[trial.index]})
        if trial.index in counts
        else trial
        for trial in walked().trials
    ]
    return replace(walked(), trials=tuple(trials), embargo=1)


def test_the_trades_dropped_out_of_sample_are_counted_beside_each_figure():
    found = compute(counted({0: 7, 2: 2, 5: 1}), NONE, {})
    for name in ("net_pnl", "max_drawdown", "efficiency"):
        assert found.items[f"walk_forward.{name}"]["params"]["trades_dropped"] == 3
    rows = found.tables["walk_forward"].to_pylist()
    assert [row["trades_dropped"] for row in rows] == [2, 1]


def test_windows_that_dropped_nothing_count_zero():
    params = compute(counted({2: 0, 5: 0}), NONE, {}).items["walk_forward.net_pnl"]
    assert params["params"]["trades_dropped"] == 0


def test_a_tested_trial_kept_with_no_count_leaves_the_count_unknown_never_zero():
    found = compute(counted({2: 2}), NONE, {})
    item = found.items["walk_forward.net_pnl"]
    assert item["value"] == 5 - 15 + 20 + 10
    assert item["params"]["trades_dropped"] is None
    rows = found.tables["walk_forward"].to_pylist()
    assert [row["trades_dropped"] for row in rows] == [2, None]


def test_an_incomplete_window_leaves_the_count_unknown():
    swept = counted({2: 2, 5: 1})
    kept = tuple(trial for trial in swept.trials if trial.index != 5)
    params = compute(replace(swept, trials=kept), NONE, {}).items[
        "walk_forward.net_pnl"
    ]
    assert params["params"]["incomplete_windows"] == [1]
    assert params["params"]["trades_dropped"] is None


def test_a_walk_forward_kept_with_no_embargo_names_no_count():
    params = compute(walked(), NONE, {}).items["walk_forward.net_pnl"]["params"]
    assert "trades_dropped" not in params


def test_the_stitched_drawdown_runs_across_the_window_boundary():
    rows = [
        trial_of(0, [9], is_oos=False, window=0),
        trial_of(1, [10, -30], is_oos=True, window=0, start=DAYS[1]),
        trial_of(2, [9], is_oos=False, window=1),
        trial_of(3, [-40, 5], is_oos=True, window=1, start=DAYS[3]),
    ]
    found = compute(sweep_of(rows, kind="walk_forward"), NONE, {}).items
    assert found["walk_forward.max_drawdown"]["value"] == 70


def test_efficiency_is_the_mean_out_of_sample_over_the_mean_chosen_in_sample():
    found = compute(walked(), NONE, {}).items["walk_forward.efficiency"]
    inside = (30 + 40 + 50 + 50) / 4
    outside = (5 - 15 + 20 + 10) / 4
    assert found["value"] == pytest.approx(outside / inside)
    assert found["params"]["in_sample_mean"] == inside
    assert found["params"]["out_of_sample_mean"] == outside
    assert found["params"]["reading"].startswith("unstable")


def test_with_no_in_sample_profit_there_is_no_efficiency():
    rows = [
        trial_of(0, [-5, -5], is_oos=False, window=0),
        trial_of(1, [10], is_oos=True, window=0, start=DAYS[2]),
    ]
    found = compute(sweep_of(rows, kind="walk_forward"), NONE, {}).items
    assert found["walk_forward.efficiency"]["value"] is None
    assert found["walk_forward.net_pnl"]["value"] == 10


def test_the_table_has_a_row_for_each_window_with_the_frozen_parameters():
    rows = compute(walked(), NONE, {}).tables["walk_forward"].to_pylist()
    assert [row["window"] for row in rows] == [0, 1]
    assert rows[0]["chosen_trial"] == 1 and rows[0]["tested_trial"] == 2
    assert rows[0]["in_sample_objective"] == 70
    assert rows[0]["out_of_sample_objective"] == -10
    assert rows[1]["out_of_sample_net_pnl"] == 30
    assert rows[0]["parameters"] == '{"sl": 20}'


def test_with_a_window_missing_no_total_reads_as_complete():
    kept = [t for t in walked().trials if t.index != 5]
    output = compute(sweep_of(kept, kind="walk_forward"), NONE, {})
    for key in ("net_pnl", "max_drawdown", "efficiency"):
        found = output.items[f"walk_forward.{key}"]
        assert found["value"] is None
        assert found["params"]["incomplete_windows"] == [1]
        assert found["params"]["reason"] == (
            "windows [1] are incomplete, so the totals are unknown"
        )


def test_the_windows_that_are_complete_are_still_shown_without_a_stitched_curve():
    kept = [t for t in walked().trials if t.index != 5]
    output = compute(sweep_of(kept, kind="walk_forward"), NONE, {})
    rows = output.tables["walk_forward"].to_pylist()
    assert [row["window"] for row in rows] == [0]
    assert set(output.figures) == {
        "walk_forward_parameters",
        "walk_forward_scatter",
        "walk_forward_plateau_0",
    }


def test_a_window_with_two_tested_trials_is_left_out_rather_than_guessed():
    rows = [
        trial_of(0, [1], is_oos=False, window=0),
        trial_of(1, [2], is_oos=True, window=0),
        trial_of(2, [3], is_oos=True, window=0),
    ]
    windows, incomplete = windows_of(sweep_of(rows, kind="walk_forward"))
    assert (windows, incomplete) == ([], [0])


def test_a_window_with_no_scored_in_sample_trial_is_left_out_and_named():
    rows = [
        trial_of(0, [1], is_oos=False, window=0, score=[1]),
        trial_of(1, [1], is_oos=True, window=0),
    ]
    output = compute(sweep_of(rows, kind="walk_forward"), NONE, {})
    assert output.items["walk_forward.net_pnl"]["value"] is None
    assert output.items["walk_forward.net_pnl"]["params"]["incomplete_windows"] == [0]


def test_a_day_of_unknown_p_and_l_leaves_the_walk_unknown():
    trials = list(walked().trials)
    days = trials[2].daily
    column = days.schema.get_field_index("net_pnl")
    unknown = days.set_column(column, "net_pnl", pa.array([5, None], pa.int64()))
    trials[2] = replace(trials[2], daily=unknown)
    found = compute(sweep_of(trials, kind="walk_forward"), NONE, {}).items
    assert found["walk_forward.net_pnl"]["params"]["reason"] == "a day of unknown P&L"


def test_the_equity_is_stitched_in_rupees_with_each_later_window_marked():
    spec = figure_spec(compute(walked(), NONE, {}).figures["walk_forward_equity"])
    assert spec["data"][0]["y"] == [0.05, -0.1, 0.1, 0.2]
    assert [shape["x0"] for shape in spec["layout"]["shapes"]] == [DAYS[6].isoformat()]


def test_the_parameter_path_and_the_scatter_show_each_window():
    figures = compute(walked(), NONE, {}).figures
    path = figure_spec(figures["walk_forward_parameters"])["data"][0]
    assert (path["name"], path["x"], path["y"]) == ("sl", [0, 1], [20, 10])
    scatter = figure_spec(figures["walk_forward_scatter"])["data"][0]
    assert scatter["x"] == [70, 100]
    assert scatter["y"] == [-10, 30]
    assert scatter["text"] == ["window 0", "window 1"]


def test_the_windows_on_the_parameter_path_are_labels():
    figure = compute(walked(), NONE, {}).figures["walk_forward_parameters"]
    assert figure_spec(figure)["layout"]["xaxis"].get("type") == "category"


def test_a_tested_trial_with_other_parameters_than_the_chosen_is_refused():
    rows = [
        trial_of(0, [10, 20], {"sl": 10}, is_oos=False, window=0),
        trial_of(1, [5], {"sl": 99}, is_oos=True, window=0, start=DAYS[2]),
    ]
    with pytest.raises(InputRefused, match="window 0.*parameters"):
        compute(sweep_of(rows, kind="walk_forward"), NONE, {})


def test_an_in_sample_day_on_or_after_the_first_tested_day_is_refused():
    rows = [
        trial_of(0, [10, 20, 30], {"sl": 10}, is_oos=False, window=0),
        trial_of(1, [5, 6], {"sl": 10}, is_oos=True, window=0, start=DAYS[2]),
    ]
    with pytest.raises(InputRefused, match="window 0.*in-sample"):
        compute(sweep_of(rows, kind="walk_forward"), NONE, {})


def test_any_in_sample_trial_of_the_window_counts_not_only_the_chosen():
    rows = [
        trial_of(0, [50], {"sl": 10}, is_oos=False, window=0),
        trial_of(1, [1, 1, 1], {"sl": 20}, is_oos=False, window=0),
        trial_of(2, [5], {"sl": 10}, is_oos=True, window=0, start=DAYS[1]),
    ]
    with pytest.raises(InputRefused, match="window 0.*in-sample"):
        compute(sweep_of(rows, kind="walk_forward"), NONE, {})


def test_out_of_sample_windows_that_overlap_are_refused():
    rows = [
        trial_of(0, [9], {"sl": 10}, is_oos=False, window=0),
        trial_of(1, [1, 2, 3], {"sl": 10}, is_oos=True, window=0, start=DAYS[1]),
        trial_of(2, [9], {"sl": 10}, is_oos=False, window=1, start=DAYS[0]),
        trial_of(3, [4, 5], {"sl": 10}, is_oos=True, window=1, start=DAYS[3]),
    ]
    with pytest.raises(InputRefused, match="windows 0 and 1 overlap"):
        compute(sweep_of(rows, kind="walk_forward"), NONE, {})


def test_windows_are_stitched_by_date_whatever_their_numbers():
    rows = [
        trial_of(0, [9], {"sl": 10}, is_oos=False, window=7, start=DAYS[4]),
        trial_of(1, [1, 2], {"sl": 10}, is_oos=True, window=7, start=DAYS[6]),
        trial_of(2, [9], {"sl": 20}, is_oos=False, window=8, start=DAYS[0]),
        trial_of(3, [-30, 4], {"sl": 20}, is_oos=True, window=8, start=DAYS[1]),
    ]
    output = compute(sweep_of(rows, kind="walk_forward"), NONE, {})
    spec = figure_spec(output.figures["walk_forward_equity"])
    assert spec["data"][0]["x"] == [
        DAYS[1].isoformat(),
        DAYS[2].isoformat(),
        DAYS[6].isoformat(),
        DAYS[7].isoformat(),
    ]
    assert spec["data"][0]["y"] == [-0.3, -0.26, -0.25, -0.23]
    table = output.tables["walk_forward"].to_pylist()
    assert [row["window"] for row in table] == [8, 7]
    assert output.items["walk_forward.max_drawdown"]["value"] == 30


def test_a_tested_trial_with_no_session_day_is_an_incomplete_window():
    rows = [
        trial_of(0, [9], {"sl": 10}, is_oos=False, window=0),
        trial_of(1, [], {"sl": 10}, is_oos=True, window=0),
    ]
    assert windows_of(sweep_of(rows, kind="walk_forward")) == ([], [0])


def test_a_sweep_with_no_windows_says_so():
    found = compute(sweep_of([trial_of(0, [1])], kind="walk_forward"), NONE, {}).items
    assert found["walk_forward.net_pnl"]["params"]["reason"] == (
        "no window with a chosen and a tested trial"
    )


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
