import json
import uuid

import numpy as np
import psycopg
import pyarrow.parquet as pq
from builders import marked, record_of, trial_daily
from conftest import SEED, analysis_row, job_row, owner_of, set_limit
from psycopg.types.json import Jsonb
from test_supervisor import drive, ended, supervisor

RNG = np.random.default_rng(3)
CAPITAL = 50_000_000
DAYS = 40


def write_view(folder, nets):
    folder.mkdir(parents=True)
    pq.write_table(marked(trial_daily(nets)), folder / "daily.parquet")
    record = record_of(capital=CAPITAL) | {"ssp_schema": 2}
    (folder / "view.json").write_text(json.dumps(record))


def queued(url, data, written=(True, True)):
    with psycopg.connect(url, autocommit=True) as connection:
        owner = owner_of(connection)
        runs = [uuid.uuid4(), uuid.uuid4()]
        analysis, job = uuid.uuid4(), uuid.uuid4()
        output = f"users/{owner}/analyses/{analysis}"
        for run, kept in zip(runs, written):
            if kept:
                view = data / "users" / str(owner) / "runs" / str(run)
                nets = (RNG.normal(size=DAYS) * 1000).round().tolist()
                write_view(view / "analysis" / "base" / "view", nets)
        connection.execute(
            "insert into analyses (id, owner_id, subject_kind, subject_ids, kind, "
            "automatic, parameters, seed, status, output_path) values (%s, %s, "
            "'compare', %s, 'full', false, %s, %s, 'queued', %s)",
            (analysis, owner, runs, Jsonb({}), SEED, output),
        )
        connection.execute(
            "insert into jobs (id, owner_id, kind, target, status) "
            "values (%s, %s, 'analysis', %s, 'queued')",
            (job, owner, Jsonb({"analysis_id": str(analysis)})),
        )
    return data / output, analysis, job, runs


def test_a_comparison_names_the_run_that_left_positions_out(database, tmp_path):
    said = "2 positions left out: an exit had no price"
    set_limit(database, 2)
    found = queued(database, tmp_path)
    owner = found[0].relative_to(tmp_path).parts[1]
    second = tmp_path / "users" / owner / "runs" / str(found[3][1])
    view = second / "analysis" / "base" / "view"
    figures = {"ssp_schema": 2, "labels": ["excl. brokerage", said]}
    (view / "metrics.json").write_text(json.dumps(figures))
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, found[2]))
    report = json.loads((found[0] / "report.json").read_text())
    assert report["scope"]["left_out"] == f"the second run: {said}"


def finished(url, data, written=(True, True)):
    set_limit(url, 2)
    found = queued(url, data, written)
    worker = supervisor(url, data)
    worker.prepare()
    drive(worker, ended(url, found[2]))
    return found


def test_two_runs_are_compared_from_their_base_views_read_in_place(database, tmp_path):
    folder, analysis, job, runs = finished(database, tmp_path)
    row = job_row(database, job)
    assert (row["status"], row["error"]) == ("done", None)
    assert analysis_row(database, analysis)["status"] == "done"
    record = json.loads((folder / "job.json").read_text())
    assert record["analyses"] == ["compared_sharpe"]
    assert [entry["run_id"] for entry in record["compare"]["runs"]] == [
        str(run) for run in runs
    ]
    assert not (folder / "view").exists()
    report = json.loads((folder / "report.json").read_text())
    assert report["status"] == "complete"
    assert report["scope"]["subject_kind"] == "compare"
    assert "left_out" not in report["scope"]
    assert report["scope"]["subject_ids"] == [str(run) for run in runs]
    item = report["items"]["compared_sharpe.difference"]
    assert item["n"] == DAYS
    assert item["value"] is not None
    manifest = json.loads((folder / "manifest.json").read_text())
    assert f"runs/{runs[0]}/daily.parquet" in manifest["inputs"]
    assert f"runs/{runs[1]}/view.json" in manifest["inputs"]


def test_a_run_whose_view_is_gone_fails_the_job_naming_it(database, tmp_path):
    _, _, job, runs = finished(database, tmp_path, (True, False))
    row = job_row(database, job)
    assert row["status"] == "failed"
    assert str(runs[1]) in row["error"]
    assert "is missing" in row["error"]
