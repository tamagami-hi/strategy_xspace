import os
import time
from datetime import datetime, timedelta, timezone

import psycopg
from conftest import (
    analysis_row,
    job_row,
    owner_of,
    queue_analysis,
    set_hold,
    set_limit,
)
from test_supervisor import children_of, drive, ended

from ssp_worker import jobs
from ssp_worker.supervisor import Supervisor

IST = timezone(timedelta(hours=5, minutes=30))
FRIDAY_OPEN = datetime(2026, 10, 30, 10, 0, tzinfo=IST)
FRIDAY_CLOSE = datetime(2026, 10, 30, 15, 40, tzinfo=IST)
BEFORE_OPEN = datetime(2026, 10, 30, 9, 0, tzinfo=IST)


class Clock:
    def __init__(self, now):
        self.now = now

    def __call__(self):
        return self.now


def supervisor(database, data, clock):
    return Supervisor(database, data, worker="ssp-worker:test", clock=clock, tick=0.02)


def ticks(worker, count=10):
    for _ in range(count):
        worker.tick()
        time.sleep(0.02)


def test_with_the_hold_on_nothing_is_claimed_inside_the_session_and_it_runs_after_the_close(
    database, tmp_path
):
    set_limit(database, 2)
    set_hold(database, True)
    queued = queue_analysis(database, tmp_path)
    clock = Clock(FRIDAY_OPEN)
    worker = supervisor(database, tmp_path, clock)
    worker.prepare()
    ticks(worker)
    row = job_row(database, queued.job)
    assert (row["status"], row["claimed_by"], row["attempts"]) == ("queued", None, 0)
    assert not (queued.folder / "job.json").exists()
    clock.now = FRIDAY_CLOSE
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"


def test_with_the_hold_on_a_holiday_on_one_exchange_alone_holds_and_on_both_releases(
    database, tmp_path
):
    set_limit(database, 2)
    set_hold(database, True)
    queued = queue_analysis(database, tmp_path)
    worker = supervisor(database, tmp_path, Clock(FRIDAY_OPEN))
    worker.prepare()
    with psycopg.connect(database, autocommit=True) as connection:
        owner = owner_of(connection)
        holiday = (
            "insert into exchange_holidays (date, exchange, description, source, "
            "entered_by, entered_at) values ('2026-10-30', %s, 'test', 'test', %s, now())"
        )
        connection.execute(holiday, ("NSE", owner))
        ticks(worker)
        assert job_row(database, queued.job)["status"] == "queued"
        connection.execute(holiday, ("BSE", owner))
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"


def test_with_the_hold_on_a_child_running_at_the_open_is_stopped_requeued_and_done_later(
    database, tmp_path
):
    set_limit(database, 2)
    set_hold(database, True)
    queued = queue_analysis(database, tmp_path)
    daily = queued.folder / "view" / "daily.parquet"
    written = daily.read_bytes()
    daily.unlink()
    os.mkfifo(daily)
    clock = Clock(BEFORE_OPEN)
    worker = supervisor(database, tmp_path, clock)
    worker.prepare()
    drive(worker, lambda: job_row(database, queued.job)["status"] == "running")
    deadline = time.monotonic() + 30
    while not children_of(queued.folder):
        assert time.monotonic() < deadline, "the child never started"
        time.sleep(0.05)
    (queued.folder / "tables").mkdir()
    (queued.folder / "tables" / "partial.parquet").write_text("half written")
    clock.now = FRIDAY_OPEN.replace(hour=9, minute=15)
    worker.tick()
    assert children_of(queued.folder) == []
    row = job_row(database, queued.job)
    assert (row["status"], row["claimed_by"], row["last_reason"]) == (
        "queued",
        None,
        jobs.REQUEUED_AT_OPEN,
    )
    assert (row["attempts"], row["requeues"]) == (0, 1)
    assert analysis_row(database, queued.analysis)["status"] == "queued"
    ticks(worker)
    assert job_row(database, queued.job)["status"] == "queued"
    daily.unlink()
    daily.write_bytes(written)
    clock.now = FRIDAY_CLOSE
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"
    assert not (queued.folder / "tables" / "partial.parquet").exists()
    assert analysis_row(database, queued.analysis)["status"] == "done"


class OpensAfterOneLook:
    def __init__(self):
        self.looks = 0

    def __call__(self):
        self.looks += 1
        opens = datetime(2026, 10, 30, 9, 15, tzinfo=IST)
        return opens - timedelta(seconds=1) if self.looks == 1 else opens


def test_with_the_hold_on_a_tick_that_read_the_clock_before_the_open_claims_nothing(
    database, tmp_path
):
    set_limit(database, 2)
    set_hold(database, True)
    queued = queue_analysis(database, tmp_path)
    clock = OpensAfterOneLook()
    worker = supervisor(database, tmp_path, clock)
    worker.prepare()
    try:
        worker.tick()
        assert worker.children == {}
        row = job_row(database, queued.job)
        assert (row["status"], row["claimed_by"], row["started_at"]) == (
            "queued",
            None,
            None,
        )
        assert not (queued.folder / "job.json").exists()
    finally:
        worker.shutdown()


def test_with_no_hold_setting_an_analysis_is_claimed_and_done_inside_the_session(
    database, tmp_path
):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    worker = supervisor(database, tmp_path, Clock(FRIDAY_OPEN))
    worker.prepare()
    drive(worker, ended(database, queued.job))
    row = job_row(database, queued.job)
    assert (row["status"], row["last_reason"], row["requeues"]) == ("done", None, 0)
    assert analysis_row(database, queued.analysis)["status"] == "done"


def test_with_the_hold_switched_off_an_analysis_runs_inside_the_session(
    database, tmp_path
):
    set_limit(database, 2)
    set_hold(database, False)
    queued = queue_analysis(database, tmp_path)
    worker = supervisor(database, tmp_path, Clock(FRIDAY_OPEN))
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"


def test_with_the_hold_off_a_child_running_at_the_open_is_not_stopped(
    database, tmp_path
):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    daily = queued.folder / "view" / "daily.parquet"
    daily.unlink()
    os.mkfifo(daily)
    clock = Clock(BEFORE_OPEN)
    worker = supervisor(database, tmp_path, clock)
    worker.prepare()
    try:
        drive(worker, lambda: job_row(database, queued.job)["status"] == "running")
        deadline = time.monotonic() + 30
        while not children_of(queued.folder):
            assert time.monotonic() < deadline, "the child never started"
            time.sleep(0.05)
        running = children_of(queued.folder)
        clock.now = FRIDAY_OPEN.replace(hour=9, minute=15)
        ticks(worker)
        assert children_of(queued.folder) == running
        row = job_row(database, queued.job)
        assert (row["status"], row["last_reason"], row["requeues"]) == (
            "running",
            None,
            0,
        )
    finally:
        worker.shutdown()


def test_turning_the_hold_off_releases_the_queued_analysis_without_a_restart(
    database, tmp_path
):
    set_limit(database, 2)
    set_hold(database, True)
    queued = queue_analysis(database, tmp_path)
    worker = supervisor(database, tmp_path, Clock(FRIDAY_OPEN))
    worker.prepare()
    ticks(worker)
    assert job_row(database, queued.job)["status"] == "queued"
    set_hold(database, False)
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"
