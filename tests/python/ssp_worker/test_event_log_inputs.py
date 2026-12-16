import json
import shutil

import pyarrow.parquet as pq
import pytest
from conftest import RESULTS, job_row, queue_analysis, run_child, set_limit, write_job
from test_supervisor import drive, ended, supervisor

from ssp_worker.event_log_inputs import EVENT_LOG, read_event_log
from ssp_worker.inputs import InputRefused, read_view

FIXTURE = RESULTS / "run" / "events.parquet"


def plain(row):
    return row | {"date": row["date"].isoformat()}


def test_the_run_s_decision_log_reads_with_the_columns_ssp_core_writes(written, folder):
    view = read_event_log(str(FIXTURE), read_view(folder))
    found = [(field.name, field.type) for field in view.event_log.schema]
    assert found == list(EVENT_LOG)
    rows = [plain(row) for row in view.event_log.to_pylist()]
    assert rows == written["run/events.parquet"]
    assert view.hashes["events.parquet"]


def test_no_decision_log_listed_leaves_the_view_without_one(folder):
    view = read_view(folder)
    assert read_event_log(None, view) is view


def test_a_decision_log_of_other_columns_is_refused(folder, tmp_path):
    other = tmp_path / "events.parquet"
    changed = pq.read_table(FIXTURE).drop_columns(["detail"])
    pq.write_table(changed.replace_schema_metadata({"ssp_schema": "2"}), other)
    with pytest.raises(InputRefused, match="columns"):
        read_event_log(str(other), read_view(folder))


def test_a_decision_log_named_by_other_than_a_path_is_refused(folder):
    with pytest.raises(InputRefused, match="event_log"):
        read_event_log(7, read_view(folder))


def test_the_child_reads_the_decision_log_job_json_lists_and_hashes_it(folder):
    write_job(folder, analyses=("triggers",), event_log=str(FIXTURE))
    ran = run_child(folder)
    assert ran.returncode == 0, ran.stderr
    manifest = json.loads((folder / "manifest.json").read_text())
    assert "events.parquet" in manifest["inputs"]


def test_the_supervisor_lists_the_run_s_decision_log_for_the_triggers(
    database, tmp_path
):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    run_folder = queued.folder.parent.parent
    shutil.copy(FIXTURE, run_folder / "events.parquet")
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"
    job = json.loads((queued.folder / "job.json").read_text())
    assert job["event_log"] == str(run_folder / "events.parquet")


def test_a_kind_without_the_triggers_lists_no_decision_log(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path, kind="regimes")
    shutil.copy(FIXTURE, queued.folder.parent.parent / "events.parquet")
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert "event_log" not in json.loads((queued.folder / "job.json").read_text())
