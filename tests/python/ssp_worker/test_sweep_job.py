import json
import uuid
from dataclasses import replace

import numpy as np
import psycopg
import pyarrow as pa
import pyarrow.parquet as pq
from builders import (
    known_paths,
    known_pbo,
    session_dates,
    trial_of,
    typed_values,
    write_cscv,
    write_paths,
    write_sweep,
    write_validation,
)
from conftest import SEED, analysis_row, job_row, owner_of, set_limit
from psycopg.types.json import Jsonb
from test_supervisor import drive, ended, supervisor

from ssp_worker.analyses import SWEEP_FULL, WALK_FORWARD_FULL

NETS = np.random.default_rng(5).normal(size=(40, 3)) * 1000


def seed_sweep(connection, owner, sweep, kind="grid", objective="net_pnl"):
    strategy = uuid.uuid4()
    connection.execute(
        "insert into strategies (id, owner_id, name, latest_version, archived) "
        "values (%s, %s, 'straddle', 1, false)",
        (strategy, owner),
    )
    connection.execute(
        "insert into strategy_versions (strategy_id, version, owner_id, created_by, "
        "spec, schema_version) values (%s, 1, %s, %s, %s, 1)",
        (strategy, owner, owner, Jsonb({})),
    )
    connection.execute(
        "insert into sweeps (id, owner_id, strategy_id, strategy_version, kind, search, "
        "parameters, objective, run_fields, trials_total, trials_done, status) values "
        "(%s, %s, %s, 1, %s, 'grid', %s, %s, %s, 3, 3, 'done')",
        (sweep, owner, strategy, kind, Jsonb({}), objective, Jsonb({})),
    )
    return strategy


def ledger(connection, owner, strategy, sweep, index, run, daily):
    connection.execute(
        "insert into trial_ledger (id, owner_id, strategy_id, from_date, to_date, "
        "data_mode, source, run_id, sweep_id, trial_index, daily_path) values (%s, %s, "
        "%s, '2026-01-05', '2026-03-01', 'per_second', 'sweep_trial', %s, %s, %s, %s)",
        (uuid.uuid4(), owner, strategy, run, sweep, index, daily),
    )


def grid_trials(count=3):
    return [
        trial_of(
            index,
            NETS[:, index].round().tolist(),
            {"sl_pct": 10 * (index + 1)},
        )
        for index in range(count)
    ]


def walked_trials():
    return [
        trial_of(0, [10, 20], {"sl_pct": 10}, is_oos=False, window=0),
        trial_of(1, [30, 40], {"sl_pct": 20}, is_oos=False, window=0),
        trial_of(
            2,
            [5, -15],
            {"sl_pct": 20},
            is_oos=True,
            window=0,
            start=session_dates(3)[2],
        ),
    ]


def queued_sweep(url, data, trials=None, kind="grid"):
    with psycopg.connect(url, autocommit=True) as connection:
        owner = owner_of(connection)
        sweep, analysis, job = uuid.uuid4(), uuid.uuid4(), uuid.uuid4()
        strategy = seed_sweep(connection, owner, sweep, kind)
        output = f"users/{owner}/sweeps/{sweep}/analysis/base"
        trials = trials or grid_trials()
        root = data / "users" / str(owner) / "runs"
        listed = write_sweep(data / output, trials, root, kind)
        runs = {}
        for index, entry in enumerate(listed["trials"]):
            run = uuid.uuid4()
            runs[entry["run_id"]] = str(run)
            relative = str(root.relative_to(data) / entry["run_id"] / "daily.parquet")
            ledger(connection, owner, strategy, sweep, index, run, relative)
        connection.execute(
            "insert into analyses (id, owner_id, subject_kind, subject_ids, kind, "
            "automatic, parameters, seed, status, output_path) values (%s, %s, "
            "'sweep', array[%s], 'full', true, %s, %s, 'queued', %s)",
            (analysis, owner, sweep, Jsonb({}), SEED, output),
        )
        connection.execute(
            "insert into jobs (id, owner_id, kind, target, status) "
            "values (%s, %s, 'analysis', %s, 'queued')",
            (job, owner, Jsonb({"analysis_id": str(analysis)})),
        )
    return data / output, analysis, job, sweep, runs


def rewrite_summary_ids(folder, runs):
    path = folder / "view" / "summary.parquet"
    table = pq.read_table(path)
    column = table.schema.get_field_index("run_id")
    ids = [runs[value] for value in table.column("run_id").to_pylist()]
    swapped = table.set_column(column, "run_id", pa.array(ids, pa.string()))
    pq.write_table(swapped.replace_schema_metadata({"ssp_schema": "2"}), path)


def finished(url, data, trials=None, kind="grid"):
    set_limit(url, 2)
    folder, analysis, job, sweep, runs = queued_sweep(url, data, trials, kind)
    rewrite_summary_ids(folder, runs)
    worker = supervisor(url, data)
    worker.prepare()
    drive(worker, ended(url, job))
    return folder, analysis, job, sweep


def test_a_finished_sweep_is_analysed_from_the_series_the_ledger_lists(
    database, tmp_path
):
    folder, analysis, job, sweep = finished(database, tmp_path)
    row = job_row(database, job)
    assert (row["status"], row["error"]) == ("done", None)
    record = json.loads((folder / "job.json").read_text())
    assert record["analyses"] == list(SWEEP_FULL)
    assert record["scope"] == {"subject_kind": "sweep", "subject_ids": [str(sweep)]}
    assert record["sweep"]["kind"] == "grid"
    assert record["sweep"]["objective"] == "net_pnl"
    assert record["sweep"]["trials_total"] == 3
    assert record["sweep"]["embargo_sessions"] is None
    assert len(record["sweep"]["trials"]) == 3
    trial = record["sweep"]["trials"][0]
    assert trial["daily"].startswith(str(tmp_path))
    assert trial["view"] == trial["daily"].replace("daily.parquet", "view.json")
    assert analysis_row(database, analysis)["status"] == "done"


def test_its_report_counts_the_trials_that_left_positions_out(database, tmp_path):
    said = {"labels": ["2 positions left out: an exit had no price"]}
    trials = [
        replace(trial, metrics=trial.metrics | (said if trial.index in (0, 2) else {}))
        for trial in grid_trials()
    ]
    folder, _, _, _ = finished(database, tmp_path, trials)
    report = json.loads((folder / "report.json").read_text())
    wanted = f"2 of {len(trials)} trials have positions left out: an exit had no price"
    assert report["scope"]["left_out"] == wanted


def test_its_report_names_the_sweep_and_holds_every_analysis(database, tmp_path):
    folder, _, _, sweep = finished(database, tmp_path)
    report = json.loads((folder / "report.json").read_text())
    assert report["status"] == "complete"
    assert report["scope"] == {
        "subject_kind": "sweep",
        "subject_ids": [str(sweep)],
        "kind": "grid",
        "objective": "net_pnl",
        "trials": 3,
    }
    assert report["items"]["snooping.spa"]["n"] == 40
    assert report["items"]["sweep_charts.best"]["value"] is not None
    assert "sharpe_difference.best_two" not in report["items"]
    assert "snooping" in report["tables"] and "sweep_surface" in report["tables"]
    assert "sweep_stability_sl_pct" in report["figures"]
    manifest = json.loads((folder / "manifest.json").read_text())
    assert "view/summary.parquet" in manifest["inputs"]
    assert len(manifest["inputs"]) == 8


def driven_with_tables(url, data, rows):
    set_limit(url, 2)
    folder, _, job, _, runs = queued_sweep(url, data)
    rewrite_summary_ids(folder, runs)
    write_validation(folder, [(None, known_pbo(0.5, 2, 2))])
    write_cscv(folder, rows)
    worker = supervisor(url, data)
    worker.prepare()
    drive(worker, ended(url, job))
    return folder, job


def test_a_finished_sweep_draws_pbo_from_the_tables_in_its_view(database, tmp_path):
    rows = [(1.0, -0.5, -1.0), (0.5, 0.25, 1.0)]
    folder, job = driven_with_tables(database, tmp_path, rows)
    assert job_row(database, job)["status"] == "done"
    report = json.loads((folder / "report.json").read_text())
    assert report["status"] == "complete"
    found = report["items"].get("pbo.probability")
    assert found is not None and found["value"] == 0.5
    assert {"pbo_logit_histogram", "pbo_scatter"} <= set(report["figures"])
    drawn = json.loads((folder / "figures" / "pbo_scatter.json").read_text())
    assert typed_values(drawn["data"][0]["x"]) == [1.0, 0.5]
    assert typed_values(drawn["data"][0]["y"]) == [-0.5, 0.25]


def test_a_finished_sweep_draws_its_cpcv_paths_too(database, tmp_path):
    set_limit(database, 2)
    folder, _, job, _, runs = queued_sweep(database, tmp_path)
    rewrite_summary_ids(folder, runs)
    write_validation(
        folder, [(None, known_pbo(0.5, 2, 2))], {None: known_paths(0.25, 4, 3)}
    )
    write_cscv(folder, [(1.0, -0.5, -1.0), (0.5, 0.25, 1.0)])
    write_paths(folder, [0.0, 0.25, 0.5])
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, job))
    assert job_row(database, job)["status"] == "done"
    report = json.loads((folder / "report.json").read_text())
    assert report["status"] == "complete"
    found = report["items"].get("cpcv_paths.median")
    assert found is not None and found["value"] == 0.25
    assert {"pbo_scatter", "cpcv_paths_histogram"} <= set(report["figures"])


def test_a_table_that_disagrees_with_validation_json_fails_the_job(database, tmp_path):
    _, job = driven_with_tables(database, tmp_path, [(1.0, -0.5, -1.0)])
    row = job_row(database, job)
    assert row["status"] == "failed"
    assert "cscv.parquet holds 1 combinations, not 2" in row["error"]


def test_a_sweep_from_before_validation_json_is_analysed_and_says_so(
    database, tmp_path
):
    folder, _, job, _ = finished(database, tmp_path)
    assert job_row(database, job)["status"] == "done"
    report = json.loads((folder / "report.json").read_text())
    assert report["status"] == "complete"
    found = report["items"].get("pbo.probability")
    assert found is not None and found["needs"] == "validation.json"
    assert not {"pbo_logit_histogram", "pbo_scatter"} & set(report["figures"])
    paths = report["items"].get("cpcv_paths.median")
    assert paths is not None and paths["needs"] == "validation.json"


def test_a_finished_walk_forward_gets_its_own_analysis(database, tmp_path):
    folder, analysis, job, _ = finished(
        database, tmp_path, walked_trials(), "walk_forward"
    )
    assert job_row(database, job)["status"] == "done"
    record = json.loads((folder / "job.json").read_text())
    assert record["analyses"] == list(WALK_FORWARD_FULL)
    report = json.loads((folder / "report.json").read_text())
    assert report["status"] == "complete"
    assert report["scope"]["kind"] == "walk_forward"
    assert report["items"]["walk_forward.net_pnl"]["value"] == -10
    assert "walk_forward_equity" in report["figures"]
    assert analysis_row(database, analysis)["status"] == "done"


def test_a_trial_whose_series_is_gone_fails_the_job_naming_it(database, tmp_path):
    set_limit(database, 2)
    folder, _, job, _, runs = queued_sweep(database, tmp_path)
    rewrite_summary_ids(folder, runs)
    for path in tmp_path.rglob("run-1/daily.parquet"):
        path.unlink()
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, job))
    row = job_row(database, job)
    assert row["status"] == "failed"
    assert "run-1/daily.parquet is missing" in row["error"]


def test_a_sweep_deleted_before_its_analysis_fails_the_job_naming_it(
    database, tmp_path
):
    set_limit(database, 2)
    _, _, job, sweep, _ = queued_sweep(database, tmp_path)
    with psycopg.connect(database, autocommit=True) as connection:
        connection.execute("delete from sweeps where id = %s", (sweep,))
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, job))
    row = job_row(database, job)
    assert row["status"] == "failed"
    assert row["error"] == "the job's sweep no longer exists"
