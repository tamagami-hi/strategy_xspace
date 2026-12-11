import json
import shutil

import psycopg
import pytest
from conftest import (
    RESULTS,
    analysis_row,
    job_row,
    owner_of,
    queue_analysis,
    set_limit,
)
from test_supervisor import drive, ended, seed_run, supervisor

from ssp_worker import jobs
from ssp_worker.report import stored_bytes

HANDED_OVER = RESULTS / "run" / "analysis"


def queued_read(database, tmp_path, kind="attribution"):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path, kind=kind)
    shutil.rmtree(queued.folder)
    shutil.copytree(HANDED_OVER / f"base-{kind}", queued.folder)
    return queued


@pytest.mark.parametrize(
    "kind, table, figure, read",
    [
        ("attribution", "attribution_book", "attribution_stack", "book"),
        ("margin", "margin_days", "margin_stack", "margin"),
    ],
)
def test_a_market_read_s_view_goes_once_its_report_is_written(
    database, tmp_path, kind, table, figure, read
):
    queued = queued_read(database, tmp_path, kind)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"
    assert not (queued.folder / "view").exists()
    assert (queued.folder / "tables" / f"{table}.parquet").is_file()
    assert (queued.folder / "figures" / f"{figure}.json").is_file()
    report = json.loads((queued.folder / "report.json").read_text())
    assert report["status"] == "complete"
    manifest = json.loads((queued.folder / "manifest.json").read_text())
    assert f"view/{read}.parquet" in manifest["inputs"]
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
    queued = queued_read(database, tmp_path)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    claimed = jobs.claim(worker.connection, worker.worker, worker.clock)
    worker.start(claimed, worker.clock())
    worker.stop_at_the_open()
    assert job_row(database, queued.job)["status"] == "queued"
    assert (queued.folder / "view" / "book.parquet").is_file()


def market_path(data):
    path = data / "market" / "daily" / "NIFTY.parquet"
    path.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy(RESULTS / "market" / "daily" / "NIFTY.parquet", path)
    return path


def finished_job(database, data, underlying):
    set_limit(database, 2)
    queued = queue_analysis(database, data)
    seed_run(database, queued.run, underlying)
    worker = supervisor(database, data)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    return json.loads((queued.folder / "job.json").read_text())


def closed_on(database, exchanges_by_day):
    with psycopg.connect(database, autocommit=True) as connection:
        owner = owner_of(connection)
        for day, exchanges in exchanges_by_day.items():
            for exchange in exchanges:
                connection.execute(
                    "insert into exchange_holidays (date, exchange, description, "
                    "source, entered_by, entered_at) values (%s, %s, 'a holiday', "
                    "'a circular', %s, now())",
                    (day, exchange, owner),
                )


def test_a_run_of_an_index_is_given_that_index_s_market_table(database, tmp_path):
    data = tmp_path / "data"
    path = market_path(data)
    closed_on(database, {"2026-10-20": ("NSE", "BSE"), "2026-10-21": ("NSE",)})
    job = finished_job(database, data, {"type": "index", "name": "NIFTY"})
    closed = ["2026-10-20"]
    hours = job["market"].pop("sessions")
    assert job["market"] == {"name": "NIFTY", "path": str(path), "closed": closed}
    assert {
        "exchange": "NSE",
        "open": "09:15:00",
        "close": "15:30:00",
        "effective_from": "2024-10-01",
        "on_date": None,
    } in hours
    assert {row["exchange"] for row in hours} == {"NSE", "BSE"}


def test_an_index_with_no_table_written_yet_is_given_none(database, tmp_path):
    data = tmp_path / "data"
    market_path(data)
    job = finished_job(database, data, {"type": "index", "name": "SENSEX"})
    assert job["market"] is None


def test_a_stock_has_no_market_table(database, tmp_path):
    data = tmp_path / "data"
    market_path(data)
    job = finished_job(database, data, {"type": "stock", "symbol": "NIFTY"})
    assert job["market"] is None
