import numpy as np
import pytest
from builders import sweep_of, trial_of

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.best_two import compute as best_two
from ssp_worker.analyses.snooped import compute as snooped
from ssp_worker.analyses.sweep_charts import MOST_PAIRS, safe
from ssp_worker.analyses.sweep_charts import compute as charts
from ssp_worker.report import figure_spec

SEED = "77"


def seeded(seed=1):
    return Seeded(SEED, np.random.default_rng(seed))


def noise(index, winner=0.0, size=150):
    nets = np.random.default_rng(100 + index).normal(size=size) * 1000 + winner
    return trial_of(index, nets.round().tolist(), {"sl_pct": 10 + index})


def field(winner=0.0, count=5):
    return sweep_of([noise(0, winner)] + [noise(k) for k in range(1, count)])


def grid():
    rows = []
    for index, (sl, target) in enumerate(
        [(a, b) for a in (10, 20, 30) for b in (1, 2)]
    ):
        score = float(sl * target)
        rows.append(
            trial_of(index, [1, 2], {"sl_pct": sl, "target": target}, score=score)
        )
    return sweep_of(rows)


def test_a_real_edge_is_found_by_every_test_and_named():
    items = snooped(field(1000.0), seeded(), {"reps": 300}).items
    assert items["snooping.reality_check"]["value"] < 0.05
    assert items["snooping.spa"]["value"] < 0.05
    stepm = items["snooping.stepm"]
    assert stepm["value"] == 1
    assert stepm["params"]["superior"] == [0]
    assert 0 in items["snooping.mcs"]["params"]["included"]


def test_noise_is_found_by_none_of_them():
    items = snooped(field(), seeded(), {"reps": 300}).items
    assert items["snooping.spa"]["value"] > 0.05
    assert items["snooping.stepm"]["value"] == 0


def test_stepm_is_labelled_non_studentised_and_spa_studentised():
    items = snooped(field(), seeded(), {"reps": 50}).items
    assert "non-studentised" in items["snooping.stepm"]["method"]
    assert "unstudentised" in items["snooping.reality_check"]["method"]
    assert ", studentised" in items["snooping.spa"]["method"]


def test_each_item_names_its_seed_block_reps_and_trials():
    found = snooped(field(), seeded(), {"reps": 50}).items["snooping.spa"]
    assert found["seed"] == SEED
    assert found["n"] == 150
    assert found["params"]["reps"] == 50
    assert found["params"]["trials"] == 5
    assert found["params"]["lower"] <= found["value"] <= found["params"]["upper"]


def test_the_table_has_a_row_for_each_trial_in_the_test():
    output = snooped(field(1000.0), seeded(), {"reps": 200})
    rows = output.tables["snooping"].to_pylist()
    assert [row["trial_index"] for row in rows] == [0, 1, 2, 3, 4]
    assert rows[0]["superior"] and not rows[1]["superior"]
    assert rows[0]["in_confidence_set"]
    assert rows[0]["mean_net_pnl"] > 500


def test_the_same_seed_gives_the_same_items():
    assert (
        snooped(field(100.0), seeded(4), {"reps": 100}).items
        == snooped(field(100.0), seeded(4), {"reps": 100}).items
    )


@pytest.mark.parametrize(
    ("sweep", "reason"),
    [
        (sweep_of([trial_of(0, [1] * 20)]), "fewer than 11 days or 2 trials"),
        (
            sweep_of([trial_of(0, [1, 2]), trial_of(1, [3, 4])]),
            "fewer than 11 days or 2 trials",
        ),
        (
            sweep_of([trial_of(0, [5] * 20), trial_of(1, [5] * 20)]),
            "the trials do not vary",
        ),
    ],
)
def test_too_little_to_test_is_null_with_its_reason(sweep, reason):
    output = snooped(sweep, seeded(), {})
    assert output.items["snooping.spa"]["value"] is None
    assert output.items["snooping.mcs"]["params"]["reason"] == reason
    assert output.tables == {}


def test_the_best_two_are_taken_by_the_objective_not_by_position():
    rows = [noise(0), noise(1, 300.0), noise(2, 900.0)]
    found = best_two(sweep_of(rows), seeded(), {"reps": 99}).items[
        "sharpe_difference.best_two"
    ]
    assert found["params"]["trials"] == [2, 1]
    assert found["value"] > 0
    assert found["ci"][0] < found["value"] < found["ci"][1]
    assert 0 < found["params"]["p_value"] <= 1
    assert found["seed"] == SEED
    assert found["params"]["reading"].startswith("at this length")


def test_a_minimised_objective_takes_the_lowest_two():
    rows = [
        trial_of(
            k,
            noise(k).daily.column("net_pnl").to_pylist(),
            score=s,
            objective="max_drawdown",
        )
        for k, s in enumerate((30.0, 10.0, 20.0))
    ]
    found = best_two(sweep_of(rows, objective="max_drawdown"), seeded(), {"reps": 99})
    assert found.items["sharpe_difference.best_two"]["params"]["trials"] == [1, 2]


def test_fewer_than_two_scored_trials_has_no_comparison():
    rows = [noise(0), trial_of(1, [1, 2], score={"a": 1})]
    found = best_two(sweep_of(rows), seeded(), {}).items["sharpe_difference.best_two"]
    assert found["value"] is None
    assert found["params"]["reason"] == "fewer than 2 trials scored on net_pnl"


def test_the_best_two_making_the_same_days_are_said_to():
    nets = noise(0).daily.column("net_pnl").to_pylist()
    rows = [trial_of(0, nets), trial_of(1, nets)]
    found = best_two(sweep_of(rows), seeded(), {}).items["sharpe_difference.best_two"]
    assert found["params"]["reason"] == "the best two trials made the same days"


def test_the_best_cell_is_named_with_its_parameters():
    found = charts(grid(), seeded(), {}).items["sweep_charts.best"]
    assert found["value"] == 60.0
    assert found["params"]["parameters"] == {"sl_pct": 30, "target": 2}
    assert found["params"]["direction"] == "maximise"
    assert found["params"]["scored"] == 6


def test_the_heatmap_holds_each_score_in_its_cell():
    output = charts(grid(), seeded(), {})
    trace = figure_spec(output.figures["sweep_heatmap_sl_pct_target"])["data"][0]
    assert trace["x"] == ["10", "20", "30"]
    assert trace["y"] == ["1", "2"]
    assert trace["z"] == [[10.0, 20.0, 30.0], [20.0, 40.0, 60.0]]


def test_the_stability_view_holds_the_others_at_the_best_cell():
    output = charts(grid(), seeded(), {})
    trace = figure_spec(output.figures["sweep_stability_sl_pct"])["data"][0]
    assert trace["x"] == ["10", "20", "30"]
    assert trace["y"] == [20.0, 40.0, 60.0]
    other = figure_spec(output.figures["sweep_stability_target"])["data"][0]
    assert other["y"] == [30.0, 60.0]


def test_a_third_parameter_is_held_at_the_best_cell_in_the_heatmap():
    rows = []
    for index, (a, b, c) in enumerate(
        [(a, b, c) for a in (1, 2) for b in (1, 2) for c in (1, 9)]
    ):
        rows.append(trial_of(index, [1], {"a": a, "b": b, "c": c}, score=a + b + c))
    output = charts(sweep_of(rows), seeded(), {})
    trace = figure_spec(output.figures["sweep_heatmap_a_b"])["data"][0]
    assert trace["z"] == [[11.0, 12.0], [12.0, 13.0]]


def test_times_are_ordered_as_text_and_numbers_as_numbers():
    rows = [
        trial_of(0, [1], {"at": "09:45:00"}, score=1.0),
        trial_of(1, [1], {"at": "09:20:00"}, score=2.0),
        trial_of(2, [1], {"at": "09:30:00"}, score=3.0),
    ]
    trace = figure_spec(
        charts(sweep_of(rows), seeded(), {}).figures["sweep_stability_at"]
    )
    assert trace["data"][0]["x"] == ["09:20:00", "09:30:00", "09:45:00"]
    numbers = [
        trial_of(k, [1], {"n": v}, score=1.0) for k, v in enumerate((100, 20, 3))
    ]
    trace = figure_spec(
        charts(sweep_of(numbers), seeded(), {}).figures["sweep_stability_n"]
    )
    assert trace["data"][0]["x"] == ["3", "20", "100"]


def test_the_surface_table_lists_every_trial_even_one_not_scored():
    rows = [
        trial_of(0, [1], {"a": 1}, score=5.0),
        trial_of(1, [1], {"a": 2}, score=[1]),
    ]
    table = charts(sweep_of(rows), seeded(), {}).tables["sweep_surface"].to_pylist()
    assert [row["trial_index"] for row in table] == [0, 1]
    assert [row["objective"] for row in table] == [5.0, None]
    assert table[1]["parameter_a"] == "2"


def test_a_parameter_s_name_cannot_leave_the_figures_folder():
    assert safe("../sl pct") == "___sl_pct"
    rows = [trial_of(0, [1], {"../x": 1}, score=1.0)]
    assert set(charts(sweep_of(rows), seeded(), {}).figures) == {"sweep_stability____x"}


def test_the_heatmaps_stop_at_their_limit_and_say_how_many_pairs_there_were():
    values = {f"p{k}": 1 for k in range(8)}
    output = charts(sweep_of([trial_of(0, [1], values, score=1.0)]), seeded(), {})
    pairs = [name for name in output.figures if name.startswith("sweep_heatmap")]
    assert len(pairs) == MOST_PAIRS
    assert output.items["sweep_charts.best"]["params"]["pairs"] == 28


def test_no_scored_trial_draws_nothing_and_says_why():
    rows = [trial_of(0, [1], score={"a": 1})]
    output = charts(sweep_of(rows), seeded(), {})
    assert output.items["sweep_charts.best"]["params"]["reason"] == (
        "no trial scored on net_pnl"
    )
    assert output.figures == {} and output.tables == {}
