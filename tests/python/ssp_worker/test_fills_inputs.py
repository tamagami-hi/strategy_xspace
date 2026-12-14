import json
import shutil
from datetime import date

import pyarrow.parquet as pq
import pytest
from conftest import RESULTS, job_row, queue_analysis, run_child, set_limit, write_job
from test_supervisor import drive, ended, supervisor

from ssp_worker.fills_inputs import FILLS, read_fills
from ssp_worker.inputs import InputRefused, read_view

FIXTURE = RESULTS / "run" / "fills.parquet"


def test_the_run_s_fills_read_only_the_fill_and_its_lots(written, folder):
    view = read_fills(str(FIXTURE), read_view(folder))
    assert [field.name for field in view.fills.schema] == ["fill_id", "lots"]
    assert [(field.name, field.type) for field in view.fills.schema] == list(FILLS)
    whole = written["run/fills.parquet"]
    assert view.fills.to_pylist() == [
        {"fill_id": row["fill_id"], "lots": row["lots"]} for row in whole
    ]
    assert view.hashes["fills.parquet"]


def test_no_fills_listed_leave_the_view_without_them(folder):
    view = read_view(folder)
    assert read_fills(None, view) is view


def test_a_fills_file_without_the_lots_is_refused(folder, tmp_path):
    other = tmp_path / "fills.parquet"
    table = pq.read_table(FIXTURE).drop_columns(["lots"])
    pq.write_table(table.replace_schema_metadata({"ssp_schema": "1"}), other)
    with pytest.raises(InputRefused, match="lots"):
        read_fills(str(other), read_view(folder))


def test_the_child_reads_the_fills_job_json_lists_and_hashes_them(folder):
    write_job(folder, analyses=("conditioning",), fills=str(FIXTURE))
    ran = run_child(folder)
    assert ran.returncode == 0, ran.stderr
    manifest = json.loads((folder / "manifest.json").read_text())
    assert "fills.parquet" in manifest["inputs"]


def test_the_supervisor_lists_the_run_s_fills_for_the_conditioning(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path, kind="regimes")
    run_folder = queued.folder.parent.parent
    shutil.copy(FIXTURE, run_folder / "fills.parquet")
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"
    job = json.loads((queued.folder / "job.json").read_text())
    assert job["fills"] == str(run_folder / "fills.parquet")


def test_a_kind_without_the_conditioning_lists_no_fills(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path, kind="validation")
    shutil.copy(FIXTURE, queued.folder.parent.parent / "fills.parquet")
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert "fills" not in json.loads((queued.folder / "job.json").read_text())
