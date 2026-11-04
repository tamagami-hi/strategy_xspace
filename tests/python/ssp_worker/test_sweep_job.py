import json
import uuid

import numpy as np
import psycopg
import pyarrow as pa
import pyarrow.parquet as pq
from builders import session_dates, trial_of, write_sweep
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
    pq.write_table(swapped.replace_schema_metadata({"ssp_schema": "1"}), path)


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
    assert len(record["sweep"]["trials"]) == 3
    trial = record["sweep"]["trials"][0]
    assert trial["daily"].startswith(str(tmp_path))
    assert trial["view"] == trial["daily"].replace("daily.parquet", "view.json")
    assert analysis_row(database, analysis)["status"] == "done"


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
    assert report["items"]["sharpe_difference.best_two"]["value"] is not None
    assert "snooping" in report["tables"] and "sweep_surface" in report["tables"]
    assert "sweep_stability_sl_pct" in report["figures"]
    manifest = json.loads((folder / "manifest.json").read_text())
    assert "view/summary.parquet" in manifest["inputs"]
    assert len(manifest["inputs"]) == 8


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
