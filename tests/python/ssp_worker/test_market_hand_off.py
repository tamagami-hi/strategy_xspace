import json
import shutil

from conftest import RESULTS, analysis_row, job_row, queue_analysis, set_limit
from test_supervisor import drive, ended, supervisor

from ssp_worker import jobs
from ssp_worker.report import stored_bytes

HANDED_OVER = RESULTS / "run" / "analysis" / "base-attribution"


def queued_attribution(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path, kind="attribution")
    shutil.rmtree(queued.folder)
    shutil.copytree(HANDED_OVER, queued.folder)
    return queued


def test_a_market_read_s_view_goes_once_its_report_is_written(database, tmp_path):
    queued = queued_attribution(database, tmp_path)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"
    assert not (queued.folder / "view").exists()
    assert (queued.folder / "tables" / "attribution_book.parquet").is_file()
    assert (queued.folder / "figures" / "attribution_stack.json").is_file()
    report = json.loads((queued.folder / "report.json").read_text())
    assert report["status"] == "complete"
    manifest = json.loads((queued.folder / "manifest.json").read_text())
    assert "view/book.parquet" in manifest["inputs"]
    stored = analysis_row(database, queued.analysis)["results_bytes"]
    assert stored == stored_bytes(queued.folder)


def test_a_full_analysis_keeps_its_view(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"
    assert (queued.folder / "view" / "view.json").is_file()


def test_a_read_stopped_at_the_open_keeps_its_view_for_the_next_attempt(
    database, tmp_path
):
    queued = queued_attribution(database, tmp_path)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    claimed = jobs.claim(worker.connection, worker.worker, worker.clock())
    worker.start(claimed, worker.clock())
    worker.stop_at_the_open()
    assert job_row(database, queued.job)["status"] == "queued"
    assert (queued.folder / "view" / "book.parquet").is_file()
