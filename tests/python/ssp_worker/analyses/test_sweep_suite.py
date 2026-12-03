from dataclasses import replace

import numpy as np
import pyarrow as pa
import pytest
from builders import record_of, scored, sweep_of, trial_of

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.best_two import compute as best_two
from ssp_worker.analyses.snooped import compute as snooped
from ssp_worker.analyses.sweep_charts import MOST_PAIRS, safe
from ssp_worker.analyses.sweep_charts import compute as charts
from ssp_worker.report import figure_spec
from ssp_worker.trials import ranked, score_of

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
        (sweep_of([trial_of(0, [1] * 20)]), "fewer than 2 trials"),
        (
            sweep_of([trial_of(0, [1, 2]), trial_of(1, [3, 4])]),
            "fewer than 11 days: 2",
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


def with_unknown_day(trial, score=None):
    days = trial.daily
    column = days.schema.get_field_index("net_pnl")
    nets = days.column("net_pnl").to_pylist()
    nets[-1] = None
    unknown = days.set_column(column, "net_pnl", pa.array(nets, pa.int64()))
    return replace(trial, daily=unknown, metrics=scored("net_pnl", score))


def test_a_trial_left_out_leaves_every_correction_unknown_with_the_full_count():
    rows = [noise(0, 1000.0), noise(1), with_unknown_day(noise(2)), noise(3)]
    output = snooped(sweep_of(rows), seeded(), {"reps": 50})
    for key in ("reality_check", "spa", "stepm", "mcs"):
        found = output.items[f"snooping.{key}"]
        assert found["value"] is None
        assert found["params"]["trials"] == 4
        assert found["params"]["left_out"] == [2]
        assert found["params"]["reason"] == (
            "1 of the 4 trials have an unknown day, and every trial counts"
        )
    assert output.tables == {}


def test_a_trial_missing_from_the_summary_leaves_them_unknown_too():
    output = snooped(sweep_of(field(1000.0).trials, total=6), seeded(), {"reps": 50})
    found = output.items["snooping.spa"]
    assert found["value"] is None
    assert found["params"]["not_in_summary"] == 1
    assert found["params"]["reason"] == (
        "1 of the 6 trials are not in the summary, and every trial counts"
    )


def never(index, objective="net_pnl"):
    flat = trial_of(index, [0] * 150, {"sl_pct": 99})
    return replace(flat, metrics=scored(objective, None))


def test_a_trial_that_never_traded_counts_and_is_shown_beside_the_figures():
    rows = [noise(0), noise(1), trial_of(2, [0] * 150, {"sl_pct": 99})]
    items = snooped(sweep_of(rows), seeded(), {"reps": 50}).items
    found = items["snooping.spa"]
    assert found["value"] is not None
    assert found["params"]["no_variation"] == [2]
    assert found["params"]["trials"] == 3
    assert found["params"]["left_out"] == []
    for key in ("reality_check", "stepm", "mcs"):
        assert items[f"snooping.{key}"]["params"]["flat_trials"] == 1


def test_a_never_traded_trial_ranks_at_a_sharpe_of_zero_and_blocks_nothing():
    rows = [
        replace(noise(0, 900.0), metrics=scored("sharpe", 1.5)),
        replace(noise(1, 300.0), metrics=scored("sharpe", 0.5)),
        replace(noise(2), metrics=scored("sharpe", -0.5)),
        never(3, "sharpe"),
    ]
    sweep = sweep_of(rows, objective="sharpe")
    found = best_item(sweep)
    assert found["params"]["compared"] == [0, 1]
    assert found["params"]["flat_trials"] == 1
    assert [t.index for t in ranked(sweep.trials, "sharpe")] == [0, 1, 3, 2]
    assert charts(sweep, seeded(), {}).items["sweep_charts.best"]["value"] == 1.5


def test_a_flat_trial_with_no_score_on_another_objective_is_not_ranked_and_blocks_nothing():
    rows = [noise(0, 900.0), noise(1, 300.0), never(2, "sortino")]
    rows[0] = replace(rows[0], metrics=scored("sortino", 2.0))
    rows[1] = replace(rows[1], metrics=scored("sortino", 1.0))
    sweep = sweep_of(rows, objective="sortino")
    found = best_item(sweep)
    assert found["value"] is not None
    assert found["params"]["compared"] == [0, 1]
    assert [t.index for t in ranked(sweep.trials, "sortino")] == [0, 1]


def test_a_trial_that_traded_with_no_score_still_leaves_the_best_unknown():
    rows = [noise(0, 900.0), noise(1, 300.0), noise(2)]
    rows[0] = replace(rows[0], metrics=scored("sortino", 2.0))
    rows[1] = replace(rows[1], metrics=scored("sortino", 1.0))
    rows[2] = replace(rows[2], metrics=scored("sortino", None))
    found = best_item(sweep_of(rows, objective="sortino"))
    assert found["value"] is None
    assert "trials [2] have no sortino" in found["params"]["reason"]


def test_a_trial_with_an_unknown_day_is_not_flat_however_it_reads():
    rows = [noise(0), noise(1), with_unknown_day(trial_of(2, [0] * 150))]
    output = snooped(sweep_of(rows), seeded(), {"reps": 50})
    found = output.items["snooping.spa"]
    assert found["value"] is None
    assert found["params"]["left_out"] == [2]
    assert found["params"]["flat_trials"] == 0


def test_a_trial_that_traded_to_a_net_of_zero_never_traded_is_not_its_reading():
    traded = trial_of(0, [0, 0])
    days = traded.daily
    column = days.schema.get_field_index("status")
    marked = days.set_column(column, "status", pa.array(["traded", "traded"]))
    assert score_of(replace(traded, daily=marked, metrics={}), "sharpe") is None


def test_days_only_some_trials_have_are_counted_in_every_item():
    shorter = noise(1).daily.column("net_pnl").to_pylist()[:140]
    rows = [noise(0), trial_of(1, shorter), noise(2)]
    items = snooped(sweep_of(rows), seeded(), {"reps": 50}).items
    assert items["snooping.reality_check"]["params"]["days_not_shared"] == 10
    assert items["snooping.reality_check"]["n"] == 140
    assert best_item(sweep_of(rows))["params"]["days_not_shared"] == 10


def test_with_every_trial_present_each_item_says_so():
    found = snooped(field(), seeded(), {"reps": 50}).items["snooping.mcs"]
    assert found["params"]["trials"] == 5
    assert found["params"]["left_out"] == []
    assert found["params"]["not_in_summary"] == 0


def best_item(sweep):
    output = best_two(sweep, seeded(), {"reps": 99})
    return output.items["sharpe_difference.best_two"]


def test_when_the_true_best_is_left_out_the_next_two_are_not_compared():
    rows = [noise(0), noise(1, 300.0), with_unknown_day(noise(2, 900.0), 9e9)]
    found = best_item(sweep_of(rows))
    assert found["value"] is None
    assert (
        found["params"]["reason"] == "trials [2], of the best two, have an unknown day"
    )
    assert found["params"]["left_out"] == [2]
    assert found["params"]["trials"] == 3


def test_when_the_second_best_is_left_out_the_pair_is_not_the_best_two():
    rows = [noise(0, 900.0), with_unknown_day(noise(1), 9e4), noise(2)]
    rows[0] = replace(rows[0], metrics=scored("net_pnl", 9e9))
    found = best_item(sweep_of(rows))
    assert found["value"] is None
    assert (
        found["params"]["reason"] == "trials [1], of the best two, have an unknown day"
    )


def test_a_trial_left_out_below_the_best_two_does_not_stop_them_and_is_named():
    rows = [noise(0, 900.0), noise(1, 300.0), with_unknown_day(noise(2), -9e9)]
    found = best_item(sweep_of(rows))
    assert found["params"]["compared"] == [0, 1]
    assert found["value"] is not None
    assert found["params"]["left_out"] == [2]


def test_a_left_out_trial_with_no_score_could_be_the_best_so_nothing_is_compared():
    rows = [noise(0, 900.0), noise(1, 300.0), with_unknown_day(noise(2))]
    found = best_item(sweep_of(rows))
    assert found["value"] is None
    assert found["params"]["reason"] == (
        "trials [2] have no net_pnl, so any could be the best"
    )


def test_a_trial_missing_from_the_summary_could_be_the_best_too():
    found = best_item(sweep_of([noise(0), noise(1, 300.0)], total=3))
    assert found["value"] is None
    assert found["params"]["reason"] == "1 of the 3 trials are not in the summary"


def test_the_charts_and_the_comparison_name_the_same_best():
    rows = [noise(0), noise(1, 300.0), noise(2, 900.0)]
    best = charts(sweep_of(rows), seeded(), {}).items["sweep_charts.best"]
    compared = best_item(sweep_of(rows))
    assert best["params"]["trial_index"] == compared["params"]["compared"][0] == 2


def test_the_charts_will_not_call_a_trial_best_while_any_could_beat_it():
    rows = [noise(0), with_unknown_day(noise(1))]
    output = charts(sweep_of(rows), seeded(), {})
    found = output.items["sweep_charts.best"]
    assert found["value"] is None
    assert found["params"]["reason"] == (
        "trials [1] have no net_pnl, so any could be the best"
    )
    assert "sweep_surface" in output.tables


def test_the_best_two_are_taken_by_the_objective_not_by_position():
    rows = [noise(0), noise(1, 300.0), noise(2, 900.0)]
    found = best_two(sweep_of(rows), seeded(), {"reps": 99}).items[
        "sharpe_difference.best_two"
    ]
    assert found["params"]["compared"] == [2, 1]
    assert found["value"] > 0
    assert found["ci"][0] < found["value"] < found["ci"][1]
    assert 0 < found["params"]["p_value"] <= 1
    assert found["seed"] == SEED
    assert found["params"]["reading"].startswith("at this length")


def test_the_sharpe_compared_is_of_excess_returns_as_every_other_sharpe_is():
    rate = [{"id": 1, "effective_from": "2025-01-01", "rate_ppb": 2_000_000_000}]
    record = record_of(capital=1_000_000, rates=rate, sessions=250.0)
    rows = [
        replace(noise(0, 900.0), record=record),
        replace(noise(1, 300.0), record=record),
    ]
    found = best_item(sweep_of(rows))
    nets = [
        np.array(trial.daily.column("net_pnl").to_pylist(), dtype=float)
        for trial in rows
    ]
    excess = [net / 1_000_000 - 2.0 / 250 for net in nets]
    expected = excess[0].mean() / excess[0].std() - excess[1].mean() / excess[1].std()
    assert found["value"] == pytest.approx(expected, rel=1e-9)
    raw = nets[0].mean() / nets[0].std() - nets[1].mean() / nets[1].std()
    assert found["value"] != pytest.approx(raw, rel=1e-3)
    assert "label" not in found["params"]


def test_with_no_capital_the_comparison_names_what_it_needs():
    rows = [
        replace(noise(0, 900.0), record=record_of()),
        replace(noise(1, 300.0), record=record_of()),
    ]
    found = best_item(sweep_of(rows))
    assert (found["value"], found["needs"]) == (None, "capital")
    assert found["params"]["trials"] == 2


def test_with_no_rate_in_force_the_comparison_says_nothing_was_deducted():
    found = best_item(sweep_of([noise(0, 900.0), noise(1, 300.0)]))
    assert found["params"]["label"].startswith("Sharpe of P&L")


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
    assert found.items["sharpe_difference.best_two"]["params"]["compared"] == [1, 2]


def test_fewer_than_two_scored_trials_has_no_comparison():
    rows = [noise(0), trial_of(1, [1, 2], score={"a": 1})]
    found = best_two(sweep_of(rows), seeded(), {}).items["sharpe_difference.best_two"]
    assert found["value"] is None
    assert found["params"]["reason"] == (
        "trials [1] have no net_pnl, so any could be the best"
    )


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
