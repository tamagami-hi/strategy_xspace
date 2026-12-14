from dataclasses import replace

import numpy as np
import pyarrow as pa
import pytest
from builders import session_dates, sweep_of, trial_of

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.walk_forward import ANALYSIS, compute, windows_of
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
    for name in ("net_pnl", "max_drawdown"):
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


def test_the_efficiency_is_no_headline_item():
    found = compute(walked(), NONE, {})
    assert "walk_forward.efficiency" not in found.items
    assert "walk_forward.efficiency" not in ANALYSIS.items


def test_each_window_s_efficiency_is_its_mean_out_of_sample_over_its_chosen_in():
    rows = compute(walked(), NONE, {}).tables["walk_forward"].to_pylist()
    assert rows[0]["in_sample_mean_daily_net_pnl"] == (30 + 40) / 2
    assert rows[0]["out_of_sample_mean_daily_net_pnl"] == (5 - 15) / 2
    assert rows[0]["efficiency"] == pytest.approx(((5 - 15) / 2) / ((30 + 40) / 2))
    assert rows[1]["efficiency"] == pytest.approx(((20 + 10) / 2) / ((50 + 50) / 2))
    assert [row["out_of_sample_sessions"] for row in rows] == [2, 2]
    for row in rows:
        assert row["efficiency_reading"].startswith(
            "unstable when the in-sample P&L is small"
        )


def test_with_no_in_sample_profit_a_window_has_no_efficiency_and_says_why():
    rows = [
        trial_of(0, [-5, -5], is_oos=False, window=0),
        trial_of(1, [10], is_oos=True, window=0, start=DAYS[2]),
    ]
    found = compute(sweep_of(rows, kind="walk_forward"), NONE, {})
    row = found.tables["walk_forward"].to_pylist()[0]
    assert row["efficiency"] is None
    assert "the in-sample mean is not above zero" in row["efficiency_reading"]
    assert found.items["walk_forward.net_pnl"]["value"] == 10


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
    for key in ("net_pnl", "max_drawdown"):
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
