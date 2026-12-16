import json
import shutil
from dataclasses import replace

import numpy as np
import pyarrow as pa
import pyarrow.parquet as pq
import pytest
from builders import scored, session_dates, sweep_of, trial_of, write_sweep
from conftest import RESULTS

from ssp_worker.inputs import SUMMARY, InputRefused, Trial, parse_table
from ssp_worker.sweep_inputs import read_sweep
from ssp_worker.trials import matrix_of, ranked, score_of

WRITTEN = RESULTS.parent / "metrics" / "summary.parquet"


def trials():
    return [
        trial_of(0, [100, -50, 25], {"sl_pct": 25}),
        trial_of(1, [10, 20, 30], {"sl_pct": 30}, is_oos=True, window=2),
    ]


def test_the_summary_rust_writes_reads_with_its_nulls(tmp_path):
    rows = parse_table(WRITTEN, WRITTEN.read_bytes(), SUMMARY).to_pylist()
    assert [row["trial_index"] for row in rows] == [0, 1]
    assert (rows[0]["is_oos"], rows[0]["window_index"]) == (None, None)
    assert (rows[1]["is_oos"], rows[1]["window_index"]) == (True, 3)


def written_trial():
    row = parse_table(WRITTEN, WRITTEN.read_bytes(), SUMMARY).to_pylist()[1]
    return Trial(
        row["run_id"],
        row["trial_index"],
        row["is_oos"],
        row["window_index"],
        json.loads(row["parameters"]),
        json.loads(row["metrics"]),
        trial_of(0, [1]).daily,
        {},
    )


def test_a_trial_rust_wrote_is_scored_on_any_numeric_objective():
    trial = written_trial()
    assert score_of(trial, "net_pnl") == 1_067_500
    assert score_of(trial, "sharpe") == pytest.approx(8.006835450724727)
    assert score_of(trial, "max_drawdown") == 198_700


def test_a_metric_rust_writes_as_a_map_or_a_list_is_not_scored():
    trial = written_trial()
    assert isinstance(trial.metrics["pnl_by_week"]["value"], dict)
    assert isinstance(trial.metrics["drawdowns_top5"]["value"], list)
    assert score_of(trial, "pnl_by_week") is None
    assert score_of(trial, "drawdowns_top5") is None


def test_parameters_rust_wrote_are_plain_numbers_and_text():
    assert written_trial().parameters == {"sl_pct": 25, "entry": "09:20:00"}


def test_a_trial_keeps_its_place_its_parameters_and_its_series(tmp_path):
    folder = tmp_path / "base"
    sweep = write_sweep(folder, trials(), tmp_path / "runs", objective="net_pnl")
    found = read_sweep(folder, sweep)
    assert (found.kind, found.objective, len(found.trials)) == ("grid", "net_pnl", 2)
    second = found.trials[1]
    assert (second.index, second.is_oos, second.window) == (1, True, 2)
    assert second.parameters == {"sl_pct": 30}
    assert second.metrics == scored("net_pnl", 60)
    assert second.daily.column("net_pnl").to_pylist() == [10, 20, 30]


def test_every_series_read_is_hashed_for_the_manifest(tmp_path):
    folder = tmp_path / "base"
    sweep = write_sweep(folder, trials(), tmp_path / "runs")
    found = read_sweep(folder, sweep)
    assert set(found.hashes) == {
        "view/summary.parquet",
        "trials/run-0/daily.parquet",
        "trials/run-0/view.json",
        "trials/run-1/daily.parquet",
        "trials/run-1/view.json",
    }


def test_a_trial_keeps_its_capital_and_rates_from_its_view(tmp_path):
    folder = tmp_path / "base"
    sweep = write_sweep(folder, trials(), tmp_path / "runs")
    assert read_sweep(folder, sweep).trials[0].record["capital_paise"] == 100_000_000


def test_a_null_parameter_text_is_no_parameters(tmp_path):
    folder = tmp_path / "base"
    sweep = write_sweep(folder, trials()[:1], tmp_path / "runs")
    path = folder / "view" / "summary.parquet"
    table = pq.read_table(path)
    column = table.schema.get_field_index("parameters")
    swapped = table.set_column(column, "parameters", pa.array(["null"], pa.string()))
    pq.write_table(swapped.replace_schema_metadata({"ssp_schema": "2"}), path)
    assert read_sweep(folder, sweep).trials[0].parameters == {}


def test_a_trial_with_no_listed_series_is_refused_naming_it(tmp_path):
    folder = tmp_path / "base"
    sweep = write_sweep(folder, trials(), tmp_path / "runs")
    sweep["trials"].pop()
    with pytest.raises(InputRefused, match="no series for the trial run-1"):
        read_sweep(folder, sweep)


def test_a_listed_series_that_is_gone_is_refused_naming_it(tmp_path):
    folder = tmp_path / "base"
    sweep = write_sweep(folder, trials(), tmp_path / "runs")
    shutil.rmtree(tmp_path / "runs" / "run-1")
    with pytest.raises(InputRefused, match="run-1/daily.parquet is missing"):
        read_sweep(folder, sweep)


def test_the_sweep_s_own_count_of_trials_is_kept_beside_those_in_the_summary(tmp_path):
    folder = tmp_path / "base"
    sweep = write_sweep(folder, trials(), tmp_path / "runs")
    assert read_sweep(folder, sweep | {"trials_total": 5}).trials_total == 5


def test_the_walk_forward_s_embargo_is_read_from_the_job_and_absent_for_a_sweep(
    tmp_path,
):
    folder = tmp_path / "base"
    sweep = write_sweep(folder, trials(), tmp_path / "runs")
    assert read_sweep(folder, sweep).embargo is None
    assert read_sweep(folder, sweep | {"embargo_sessions": 2}).embargo == 2


def test_a_job_that_does_not_say_how_many_trials_there_were_is_refused(tmp_path):
    folder = tmp_path / "base"
    sweep = write_sweep(folder, trials(), tmp_path / "runs")
    sweep.pop("trials_total")
    with pytest.raises(InputRefused, match="no trials_total"):
        read_sweep(folder, sweep)


@pytest.mark.parametrize("sweep", [None, {}, {"trials": "x"}])
def test_a_job_with_no_list_of_trials_is_refused(tmp_path, sweep):
    with pytest.raises(InputRefused, match="sweep names no trials"):
        read_sweep(tmp_path, sweep)


def test_a_summary_of_other_columns_is_refused(tmp_path):
    folder = tmp_path / "base"
    sweep = write_sweep(folder, trials(), tmp_path / "runs")
    path = folder / "view" / "summary.parquet"
    table = pq.read_table(path).drop_columns(["metrics"])
    pq.write_table(table.replace_schema_metadata({"ssp_schema": "2"}), path)
    with pytest.raises(InputRefused, match="columns are not"):
        read_sweep(folder, sweep)


def test_metrics_that_are_not_json_are_refused_naming_the_trial(tmp_path):
    folder = tmp_path / "base"
    sweep = write_sweep(folder, trials()[:1], tmp_path / "runs")
    path = folder / "view" / "summary.parquet"
    table = pq.read_table(path)
    column = table.schema.get_field_index("metrics")
    broken = table.set_column(column, "metrics", pa.array(["{"], pa.string()))
    pq.write_table(broken.replace_schema_metadata({"ssp_schema": "2"}), path)
    with pytest.raises(InputRefused, match="run-0's metrics"):
        read_sweep(folder, sweep)


def test_the_matrix_is_days_by_trials_in_trial_order():
    matrix = matrix_of(sweep_of(trials()))
    assert matrix.pnl.tolist() == [[100, 10], [-50, 20], [25, 30]]
    assert matrix.dates == tuple(session_dates(3))


def test_trials_meet_on_the_days_they_share():
    late = session_dates(4)[1]
    found = sweep_of([trial_of(0, [1, 2, 3, 4]), trial_of(1, [20, 30, 40], start=late)])
    matrix = matrix_of(found)
    assert matrix.pnl.tolist() == [[2, 20], [3, 30], [4, 40]]
    assert matrix.days_not_shared == 1


def test_a_trial_with_an_unknown_day_is_left_out_and_named():
    unknown = trial_of(1, [1, 2])
    days = unknown.daily
    column = days.schema.get_field_index("net_pnl")
    nets = pa.array([1, None], pa.int64())
    broken = replace(unknown, daily=days.set_column(column, "net_pnl", nets))
    matrix = matrix_of(sweep_of([trial_of(0, [5, 6]), broken]))
    assert matrix.left_out == (1,)
    assert matrix.pnl.shape == (2, 1)


def test_no_trials_is_an_empty_matrix():
    assert matrix_of(sweep_of([])).pnl.shape == (0, 0)


@pytest.mark.parametrize(
    ("objective", "first"), [("net_pnl", 2), ("sharpe", 2), ("max_drawdown", 0)]
)
def test_the_best_trial_is_by_the_objective_s_direction(objective, first):
    rows = [
        trial_of(index, [1], score=score, objective=objective)
        for index, score in enumerate((10.0, 30.0, 50.0))
    ]
    assert ranked(rows, objective)[0].index == first


def test_a_tie_goes_to_the_earlier_trial():
    rows = [trial_of(index, [1], score=5.0) for index in (3, 1, 2)]
    assert [trial.index for trial in ranked(rows, "net_pnl")] == [1, 2, 3]


@pytest.mark.parametrize("value", [None, {"a": 1}, [1, 2], "x", True])
def test_a_value_that_is_not_a_number_is_not_scored(value):
    trial = replace(trial_of(0, [1]), metrics=scored("net_pnl", value))
    assert score_of(trial, "net_pnl") is None
    assert ranked([trial], "net_pnl") == []


def test_an_absent_objective_is_not_scored():
    assert score_of(trial_of(0, [1]), "sharpe") is None
    assert np.isfinite(score_of(trial_of(0, [1]), "net_pnl"))
