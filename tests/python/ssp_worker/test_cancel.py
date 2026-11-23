import os
import time

import psycopg
from conftest import (
    CLOSED,
    analysis_row,
    job_row,
    queue_analysis,
    set_hold,
    set_limit,
)
from test_hold import BEFORE_OPEN, FRIDAY_OPEN, Clock
from test_supervisor import children_of, drive, ended, supervisor

from ssp_worker import jobs
from ssp_worker.report import stored_bytes
from ssp_worker.supervisor import Supervisor


def held(database, data):
    queued = queue_analysis(database, data)
    daily = queued.folder / "view" / "daily.parquet"
    daily.unlink()
    os.mkfifo(daily)
    return queued


def started(worker, database, queued):
    drive(worker, lambda: job_row(database, queued.job)["status"] == "running")
    deadline = time.monotonic() + 30
    while not children_of(queued.folder):
        assert time.monotonic() < deadline, "the child never started"
        time.sleep(0.05)


def ask_to_stop(database, job):
    with psycopg.connect(database, autocommit=True) as connection:
        connection.execute(
            "update jobs set cancel_requested = true where id = %s", (job,)
        )


def test_the_supervisor_looks_at_least_once_a_second(database, tmp_path):
    assert Supervisor(database, tmp_path).tick_seconds <= 1.0


def test_one_tick_stops_a_running_child_and_ends_its_job_cancelled(database, tmp_path):
    set_limit(database, 2)
    queued = held(database, tmp_path)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    started(worker, database, queued)
    (queued.folder / "tables").mkdir()
    (queued.folder / "tables" / "partial.parquet").write_text("half written")
    ask_to_stop(database, queued.job)
    worker.tick()
    assert children_of(queued.folder) == []
    assert worker.children == {}
    row = job_row(database, queued.job)
    assert (row["status"], row["error"]) == ("cancelled", None)
    assert (row["finished_at"], row["lease_until"]) == (CLOSED, None)
    assert row["attempts"] == 0
    analysis = analysis_row(database, queued.analysis)
    assert (analysis["status"], analysis["finished_at"]) == ("cancelled", CLOSED)
    assert analysis["results_bytes"] == stored_bytes(queued.folder)
    assert analysis["results_bytes"] > 0
    assert list((tmp_path / "tmp").iterdir()) == []


def test_only_the_job_asked_to_stop_stops(database, tmp_path):
    set_limit(database, 2)
    asked, other = held(database, tmp_path), held(database, tmp_path)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    try:
        started(worker, database, asked)
        started(worker, database, other)
        ask_to_stop(database, asked.job)
        worker.tick()
        assert job_row(database, asked.job)["status"] == "cancelled"
        assert job_row(database, other.job)["status"] == "running"
        assert len(children_of(other.folder)) == 1
    finally:
        worker.shutdown()


def test_a_cancel_seen_at_the_open_ends_the_job_rather_than_queueing_it(
    database, tmp_path
):
    set_limit(database, 2)
    queued = held(database, tmp_path)
    clock = Clock(BEFORE_OPEN)
    worker = Supervisor(
        database, tmp_path, worker="ssp-worker:test", clock=clock, tick=0.02
    )
    worker.prepare()
    started(worker, database, queued)
    ask_to_stop(database, queued.job)
    clock.now = FRIDAY_OPEN.replace(hour=9, minute=15)
    worker.tick()
    row = job_row(database, queued.job)
    assert (row["status"], row["requeues"]) == ("cancelled", 0)


def test_a_child_that_already_finished_is_done_though_a_cancel_came_after(
    database, tmp_path
):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    worker.tick()
    worker.children[queued.job].process.wait(60)
    ask_to_stop(database, queued.job)
    worker.tick()
    assert job_row(database, queued.job)["status"] == "done"
    assert analysis_row(database, queued.analysis)["status"] == "done"


def test_a_stopped_job_frees_its_place_for_the_next(database, tmp_path):
    set_limit(database, 1)
    first = held(database, tmp_path)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    started(worker, database, first)
    second = queue_analysis(database, tmp_path)
    worker.tick()
    assert job_row(database, second.job)["status"] == "queued"
    ask_to_stop(database, first.job)
    drive(worker, ended(database, second.job))
    assert job_row(database, second.job)["status"] == "done"


def test_a_cancel_left_on_a_job_queued_again_still_ends_it(database, tmp_path):
    set_limit(database, 2)
    queued = held(database, tmp_path)
    ask_to_stop(database, queued.job)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, lambda: job_row(database, queued.job)["status"] == "cancelled")
    assert children_of(queued.folder) == []
    assert analysis_row(database, queued.analysis)["status"] == "cancelled"


def test_a_job_asked_to_stop_ends_cancelled_when_the_worker_shuts_down(
    database, tmp_path
):
    set_limit(database, 2)
    queued = held(database, tmp_path)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    started(worker, database, queued)
    ask_to_stop(database, queued.job)
    worker.shutdown()
    assert children_of(queued.folder) == []
    row = job_row(database, queued.job)
    assert (row["status"], row["error"], row["requeues"], row["attempts"]) == (
        "cancelled",
        None,
        0,
        0,
    )
    assert (row["finished_at"], row["lease_until"]) == (CLOSED, None)
    analysis = analysis_row(database, queued.analysis)
    assert (analysis["status"], analysis["finished_at"]) == ("cancelled", CLOSED)
    assert analysis["results_bytes"] == stored_bytes(queued.folder)


def test_with_the_hold_on_a_stop_asked_after_the_tick_looked_ends_cancelled_at_the_open(
    database, tmp_path, monkeypatch
):
    set_limit(database, 2)
    set_hold(database, True)
    queued = held(database, tmp_path)
    clock = Clock(BEFORE_OPEN)
    worker = Supervisor(
        database, tmp_path, worker="ssp-worker:test", clock=clock, tick=0.02
    )
    worker.prepare()
    started(worker, database, queued)
    looked = jobs.cancel_asked

    def asked_after_the_look(connection, ids):
        seen = looked(connection, ids)
        ask_to_stop(database, queued.job)
        return seen

    monkeypatch.setattr(jobs, "cancel_asked", asked_after_the_look)
    clock.now = FRIDAY_OPEN.replace(hour=9, minute=15)
    worker.tick()
    assert children_of(queued.folder) == []
    row = job_row(database, queued.job)
    assert (row["status"], row["requeues"], row["finished_at"]) == (
        "cancelled",
        0,
        clock.now,
    )
    assert analysis_row(database, queued.analysis)["status"] == "cancelled"
