import json
import logging
import os
import shutil
import stat
import threading
import time
import uuid
from functools import partial

import psycopg
import pytest
from conftest import (
    CLOSED,
    RESULTS,
    SEED,
    analysis_row,
    job_row,
    queue_analysis,
    set_limit,
)
from psycopg.types.json import Jsonb

from ssp_worker import jobs
from ssp_worker.__main__ import WorkerConfig, run
from ssp_worker.analyses import FULL
from ssp_worker.supervisor import Supervisor

COMPLETE = {
    "status": "complete",
    "failed": [],
    "tables": [
        "charts_breakdowns",
        "conditional",
        "conditional_transitions",
        "montecarlo",
        "montecarlo_fan",
        "permutation",
    ],
    "figures": [
        "charts_calendar",
        "charts_costs",
        "charts_dte",
        "charts_dte_weekday",
        "charts_equity",
        "charts_equity_percent",
        "charts_leg",
        "charts_mae_mfe",
        "charts_monthly",
        "charts_time_of_day",
        "charts_underwater",
        "charts_weekday",
        "conditional_trend",
        "conditional_vix_bucket",
        "montecarlo_drawdown",
        "montecarlo_fan",
        "permutation",
    ],
}


def supervisor(database, data, **changed):
    settings = {"clock": lambda: CLOSED, "tick": 0.02, "worker": "ssp-worker:test"}
    settings |= changed
    return Supervisor(database, data, **settings)


def drive(worker, until, seconds=60):
    deadline = time.monotonic() + seconds
    while not until():
        assert time.monotonic() < deadline, "the supervisor did not get there in time"
        worker.tick()
        time.sleep(0.02)


def ended(database, job):
    return lambda: job_row(database, job)["status"] in ("done", "failed")


def test_a_queued_analysis_is_run_checked_and_done_with_its_summary(database, tmp_path):
    set_limit(database, 2)
    data = tmp_path / "data"
    queued = queue_analysis(database, data)
    worker = supervisor(database, data)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    row = job_row(database, queued.job)
    assert (row["status"], row["error"], row["progress"]) == ("done", None, COMPLETE)
    assert row["finished_at"] == CLOSED
    analysis = analysis_row(database, queued.analysis)
    assert (analysis["status"], analysis["summary"]) == ("done", COMPLETE)
    job = json.loads((queued.folder / "job.json").read_text())
    assert job == {
        "ssp_schema": 1,
        "analysis_id": str(queued.analysis),
        "job_id": str(queued.job),
        "kind": "full",
        "scope": {"subject_kind": "run", "run_id": str(queued.run), "view": "base"},
        "folder": str(queued.folder),
        "analyses": list(FULL),
        "parameters": {},
        "seed": SEED,
        "market": None,
        "ruin_level": None,
        "limits": {
            "cpu_seconds": 30,
            "memory_mib": 1536,
            "open_files": 256,
            "file_size_bytes": 2**31,
        },
    }
    report = json.loads((queued.folder / "report.json").read_text())
    assert report["items"]["permutation.p_value"]["value"] == 28 / 256
    assert list((data / "tmp").iterdir()) == []


def test_an_adjustment_s_view_is_named_by_its_id(database, tmp_path):
    set_limit(database, 2)
    adjustment = "0192f5a0-0000-7000-8000-0000000000d1"
    queued = queue_analysis(database, tmp_path, adjustment=adjustment)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"
    scope = json.loads((queued.folder / "report.json").read_text())["scope"]
    assert (scope["run_id"], scope["view"]) == (str(queued.run), adjustment)


def test_an_earlier_attempt_s_outputs_are_removed_and_the_view_kept(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    view = {p.name: p.read_bytes() for p in (queued.folder / "view").iterdir()}
    for name in ("tables/old.parquet", "figures/old.json", "stray.txt", "report.json"):
        (queued.folder / name).parent.mkdir(exist_ok=True)
        (queued.folder / name).write_text("left by an attempt stopped at the open")
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"
    names = sorted(
        p.relative_to(queued.folder).as_posix() for p in queued.folder.rglob("*")
    )
    assert "stray.txt" not in names and "tables/old.parquet" not in names
    assert "figures/old.json" not in names
    assert {p.name: p.read_bytes() for p in (queued.folder / "view").iterdir()} == view


def test_a_refused_input_fails_the_job_and_the_analysis_naming_it(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    (queued.folder / "view" / "daily.parquet").unlink()
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    error = f"input refused: {queued.folder / 'view' / 'daily.parquet'} is missing"
    row = job_row(database, queued.job)
    assert (row["status"], row["error"]) == ("failed", error)
    assert analysis_row(database, queued.analysis)["summary"] == {"error": error}


def test_a_kind_or_a_scope_not_built_fails_the_job_naming_it(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path, kind="guess")
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    row = job_row(database, queued.job)
    assert row["status"] == "failed"
    assert row["error"] == "input refused: job.json names analyses not built: guess"


FAKE = """#!/bin/sh
cd "$4" || exit 9
mkdir -p figures tables
printf '%s' '{report}' > report.json
{more}
"""
REPORT = {"ssp_schema": 1, "status": "complete", "items": {}, "failed": []}


@pytest.mark.parametrize(
    ("report", "more", "error"),
    [
        ("not json", "", "report.json is not JSON"),
        (
            json.dumps(REPORT | {"figures": ["ghost"], "tables": []}),
            "",
            "figure ghost is listed but absent",
        ),
        (
            json.dumps(REPORT | {"figures": [], "tables": ["ghost"]}),
            "",
            "table ghost is listed but absent",
        ),
        (
            json.dumps(REPORT | {"figures": ["bad"], "tables": []}),
            """printf '%s' '{"ssp_schema": 1, "data": [{"type": "bar", "xx": 1}]}' """
            "> figures/bad.json",
            "figure bad fails Plotly's validation",
        ),
        (
            json.dumps(REPORT | {"status": "done", "figures": [], "tables": []}),
            "",
            "report.json's status is neither complete nor partial",
        ),
    ],
)
def test_an_output_the_check_refuses_fails_the_job(
    database, tmp_path, report, more, error
):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path / "data")
    fake = tmp_path / "fake-child"
    fake.write_text(FAKE.replace("{report}", report).replace("{more}", more))
    fake.chmod(fake.stat().st_mode | stat.S_IXUSR)
    worker = supervisor(database, tmp_path / "data", python=str(fake))
    worker.prepare()
    drive(worker, ended(database, queued.job))
    row = job_row(database, queued.job)
    assert row["status"] == "failed"
    assert error in row["error"]


def test_a_child_that_exits_otherwise_fails_the_job_with_its_last_line(
    database, tmp_path
):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path / "data")
    fake = tmp_path / "fake-child"
    fake.write_text(
        "#!/bin/sh\necho 'Traceback (most recent call last):' >&2\n"
        "echo 'ValueError: a broken library' >&2\nexit 1\n"
    )
    fake.chmod(fake.stat().st_mode | stat.S_IXUSR)
    worker = supervisor(database, tmp_path / "data", python=str(fake))
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["error"] == (
        "the child exited with code 1: ValueError: a broken library"
    )


def test_a_rolled_back_worker_works_on_a_newer_migration_and_says_so(
    database, tmp_path, caplog
):
    with psycopg.connect(database, autocommit=True) as connection:
        connection.execute(
            "insert into _sqlx_migrations (version, description, success, checksum, "
            "execution_time) values (%s, 'later', true, '\\x00', 0)",
            (jobs.NEWEST_MIGRATION + 1,),
        )
    caplog.set_level(logging.WARNING)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    assert worker.connection is not None
    assert f"migration {jobs.NEWEST_MIGRATION + 1}" in caplog.text
    worker.close()


def test_a_configured_worker_seeds_its_limit_and_runs_until_stopped(
    database, tmp_path, caplog, monkeypatch
):
    monkeypatch.setattr(
        "ssp_worker.__main__.Supervisor", partial(Supervisor, clock=lambda: CLOSED)
    )
    caplog.set_level(logging.INFO)
    queued = queue_analysis(database, tmp_path)
    stop = threading.Event()
    config = WorkerConfig(
        missing=(), database_url=database, data_dir=tmp_path, analysis_jobs=1
    )
    worker = threading.Thread(target=run, args=(config, stop, logging.getLogger("t")))
    worker.start()
    try:
        deadline = time.monotonic() + 60
        while job_row(database, queued.job)["status"] != "done":
            assert time.monotonic() < deadline, job_row(database, queued.job)
            time.sleep(0.05)
    finally:
        stop.set()
        worker.join(30)
    assert not worker.is_alive()
    assert "worker waiting for jobs" in caplog.messages
    with psycopg.connect(database) as connection:
        limit = connection.execute(
            "select value from settings where key = 'max_analysis_jobs'"
        ).fetchone()[0]
    assert limit == 1
    row = job_row(database, queued.job)
    assert (row["started_at"], row["finished_at"]) == (CLOSED, CLOSED)


def test_a_notification_wakes_a_waiting_supervisor(database, tmp_path):
    set_limit(database, 2)
    worker = supervisor(database, tmp_path, tick=30.0)
    stop = threading.Event()
    thread = threading.Thread(target=worker.run, args=(stop,))
    thread.start()
    try:
        time.sleep(1.0)
        queued = queue_analysis(database, tmp_path)
        with psycopg.connect(database, autocommit=True) as connection:
            connection.execute("select pg_notify('ssp_jobs', 'analysis')")
        deadline = time.monotonic() + 10
        while job_row(database, queued.job)["status"] == "queued":
            assert time.monotonic() < deadline, "the notification did not wake it"
            time.sleep(0.05)
    finally:
        stop.set()
        with psycopg.connect(database, autocommit=True) as connection:
            connection.execute("select pg_notify('ssp_jobs', 'stop')")
        thread.join(60)
    assert not thread.is_alive()


def children_of(folder):
    found = []
    for entry in os.listdir("/proc"):
        if not entry.isdigit():
            continue
        try:
            with open(f"/proc/{entry}/cmdline", "rb") as file:
                command = file.read().split(b"\0")
        except OSError:
            continue
        if b"ssp_worker.child" in command and str(folder).encode() in command:
            found.append(int(entry))
    return found


def test_a_stopped_worker_requeues_its_running_job_and_leaves_no_child(
    database, tmp_path
):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    daily = queued.folder / "view" / "daily.parquet"
    daily.unlink()
    os.mkfifo(daily)
    worker = supervisor(database, tmp_path, tick=0.05)
    stop = threading.Event()
    thread = threading.Thread(target=worker.run, args=(stop,))
    thread.start()
    try:
        deadline = time.monotonic() + 30
        while job_row(database, queued.job)["status"] != "running":
            assert time.monotonic() < deadline, job_row(database, queued.job)
            time.sleep(0.05)
        time.sleep(0.5)
        assert len(children_of(queued.folder)) == 1
    finally:
        stop.set()
        thread.join(30)
    assert not thread.is_alive()
    assert children_of(queued.folder) == []
    row = job_row(database, queued.job)
    assert (row["status"], row["attempts"], row["last_reason"]) == (
        "queued",
        0,
        jobs.WORKER_STOPPED,
    )
    assert analysis_row(database, queued.analysis)["status"] == "queued"


def seed_run(database, run, underlying, document=None, chosen=None):
    owner, strategy = uuid.uuid4(), uuid.uuid4()
    with psycopg.connect(database, autocommit=True) as connection:
        connection.execute(
            "insert into users (id, username, email, role, password_hash, "
            "must_change_password, active) values (%s, %s, %s, 'user', 'unused', "
            "false, true)",
            (owner, f"u{owner.hex}", f"{owner.hex}@example.com"),
        )
        connection.execute(
            "insert into strategies (id, owner_id, name, latest_version, archived) "
            "values (%s, %s, 'straddle', 1, false)",
            (strategy, owner),
        )
        connection.execute(
            "insert into strategy_versions (strategy_id, version, owner_id, "
            "created_by, spec, schema_version) values (%s, 1, %s, %s, %s, 1)",
            (
                strategy,
                owner,
                owner,
                Jsonb({"underlying": underlying} | (document or {})),
            ),
        )
        connection.execute(
            "insert into runs (id, owner_id, strategy_id, strategy_version, name, "
            "date_from, date_to, data_mode, fill_model, status, parameters) values "
            "(%s, %s, %s, 1, 'a run', '2026-10-12', '2026-10-23', 'per_second', "
            "'next_touch', 'done', %s)",
            (run, owner, strategy, None if chosen is None else Jsonb(chosen)),
        )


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


def test_a_run_of_an_index_is_given_that_index_s_market_table(database, tmp_path):
    data = tmp_path / "data"
    path = market_path(data)
    job = finished_job(database, data, {"type": "index", "name": "NIFTY"})
    assert job["market"] == {"name": "NIFTY", "path": str(path)}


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
