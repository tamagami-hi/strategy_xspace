import json
import shutil
from dataclasses import replace

import pyarrow as pa
import pyarrow.parquet as pq
import pytest
from conftest import RESULTS, job_row, queue_analysis, run_child, set_limit, write_job
from test_supervisor import drive, ended, supervisor

from ssp_worker.equity_inputs import EQUITY, read_equity
from ssp_worker.inputs import InputRefused, read_view

FIXTURE = RESULTS / "run" / "equity.parquet"


def test_the_run_s_equity_reads_with_data_model_s_columns(written, folder):
    view = read_equity(str(FIXTURE), read_view(folder))
    assert [(field.name, field.type) for field in view.equity.schema] == list(EQUITY)
    assert view.equity.to_pylist()[1]["unrealised"] == -12000
    assert view.hashes["equity.parquet"]
    assert len(written["run/equity.parquet"]) == view.equity.num_rows


def test_no_equity_listed_leaves_the_view_without_one(folder):
    view = read_view(folder)
    assert read_equity(None, view) is view


def test_an_equity_file_of_other_columns_is_refused(folder, tmp_path):
    table = pq.read_table(FIXTURE)
    other = tmp_path / "equity.parquet"
    changed = table.drop_columns(["open_positions"]).replace_schema_metadata(
        {"ssp_schema": "2"}
    )
    pq.write_table(changed, other)
    with pytest.raises(InputRefused, match="columns"):
        read_equity(str(other), read_view(folder))


def test_the_child_reads_the_equity_job_json_lists_and_hashes_it(folder):
    write_job(folder, analyses=("exits",), equity=str(FIXTURE))
    ran = run_child(folder)
    assert ran.returncode == 0, ran.stderr
    manifest = json.loads((folder / "manifest.json").read_text())
    assert "equity.parquet" in manifest["inputs"]


def test_a_missing_equity_file_refuses_the_job(folder, tmp_path):
    write_job(folder, analyses=("exits",), equity=str(tmp_path / "equity.parquet"))
    ran = run_child(folder)
    assert "equity.parquet is missing" in ran.stderr


def test_the_supervisor_lists_the_run_s_equity_for_the_exits(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    run_folder = queued.folder.parent.parent
    shutil.copy(FIXTURE, run_folder / "equity.parquet")
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"
    job = json.loads((queued.folder / "job.json").read_text())
    assert job["equity"] == str(run_folder / "equity.parquet")


def test_a_kind_without_the_exits_lists_no_equity(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path, kind="regimes")
    shutil.copy(FIXTURE, queued.folder.parent.parent / "equity.parquet")
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert "equity" not in json.loads((queued.folder / "job.json").read_text())


def test_a_run_without_an_equity_file_lists_none(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert "equity" not in json.loads((queued.folder / "job.json").read_text())


def test_the_equity_read_keeps_the_view_s_other_inputs(folder):
    view = read_view(folder)
    view = replace(view, positions=pa.table({"position": pa.array([1], pa.uint32())}))
    found = read_equity(str(FIXTURE), view)
    assert found.positions is view.positions
    assert set(view.hashes) < set(found.hashes)
