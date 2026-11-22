import uuid
from datetime import timedelta

import psycopg
from conftest import (
    CLOSED,
    MIGRATIONS,
    analysis_row,
    job_row,
    queue_analysis,
    set_limit,
)
from psycopg.types.json import Jsonb

from ssp_worker import jobs

WORKER = "ssp-worker:test"


def connect(url):
    return psycopg.connect(url, autocommit=True)


def test_a_claim_takes_analysis_jobs_only_oldest_first_and_leases_them(
    database, tmp_path
):
    set_limit(database, 5)
    with connect(database) as connection:
        connection.execute(
            "insert into jobs (id, kind, target, status, created_at) values "
            "(%s, 'builder_run', '{}', 'queued', now() - interval '1 hour')",
            (uuid.uuid4(),),
        )
    first = queue_analysis(database, tmp_path)
    second = queue_analysis(database, tmp_path)
    with connect(database) as connection:
        claimed = jobs.claim(connection, WORKER, lambda: CLOSED)
        assert (claimed.id, claimed.analysis) == (first.job, first.analysis)
        assert jobs.claim(connection, WORKER, lambda: CLOSED).id == second.job
        assert jobs.claim(connection, WORKER, lambda: CLOSED) is None
    row = job_row(database, first.job)
    assert (row["status"], row["claimed_by"]) == ("claimed", WORKER)
    assert row["lease_until"] == CLOSED + jobs.LEASE
    assert row["started_at"] == CLOSED
    with connect(database) as connection:
        kinds = connection.execute(
            "select kind, status from jobs where kind <> 'analysis'"
        ).fetchall()
    assert kinds == [("builder_run", "queued")]


def test_running_analyses_count_against_max_analysis_jobs(database, tmp_path):
    set_limit(database, 1)
    first = queue_analysis(database, tmp_path)
    second = queue_analysis(database, tmp_path)
    with connect(database) as connection:
        claimed = jobs.claim(connection, WORKER, lambda: CLOSED)
        assert claimed.id == first.job
        assert jobs.mark_running(connection, claimed, WORKER)
        assert jobs.claim(connection, WORKER, lambda: CLOSED) is None
        assert jobs.finish(connection, claimed, WORKER, "done", CLOSED, summary={})
        assert jobs.claim(connection, WORKER, lambda: CLOSED).id == second.job


def test_without_a_settings_row_nothing_is_claimed(database, tmp_path):
    queue_analysis(database, tmp_path)
    with connect(database) as connection:
        assert jobs.claim(connection, WORKER, lambda: CLOSED) is None


def test_running_renewing_and_finishing_need_the_claim_and_mirror_the_analysis(
    database, tmp_path
):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    later = CLOSED + timedelta(seconds=30)
    summary = {"status": "complete", "failed": [], "tables": [], "figures": []}
    with connect(database) as connection:
        claimed = jobs.claim(connection, WORKER, lambda: CLOSED)
        assert not jobs.mark_running(connection, claimed, "ssp-worker:other")
        assert jobs.mark_running(connection, claimed, WORKER)
        assert analysis_row(database, queued.analysis)["status"] == "running"
        assert not jobs.renew(connection, claimed, "ssp-worker:other", later)
        assert jobs.renew(connection, claimed, WORKER, later)
        assert job_row(database, queued.job)["lease_until"] == later + jobs.LEASE
        assert jobs.finish(connection, claimed, WORKER, "done", later, summary=summary)
        assert not jobs.finish(connection, claimed, WORKER, "failed", later, "again")
    row = job_row(database, queued.job)
    assert (row["status"], row["error"], row["progress"]) == ("done", None, summary)
    assert (row["finished_at"], row["lease_until"]) == (later, None)
    analysis = analysis_row(database, queued.analysis)
    assert (analysis["status"], analysis["summary"]) == ("done", summary)
    assert analysis["finished_at"] == later


def test_a_failed_job_carries_its_error_to_the_analysis(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    with connect(database) as connection:
        claimed = jobs.claim(connection, WORKER, lambda: CLOSED)
        assert jobs.finish(connection, claimed, WORKER, "failed", CLOSED, "it broke")
    assert (
        job_row(database, queued.job)["status"],
        job_row(database, queued.job)["error"],
    ) == (
        "failed",
        "it broke",
    )
    analysis = analysis_row(database, queued.analysis)
    assert (analysis["status"], analysis["summary"]) == (
        "failed",
        {"error": "it broke"},
    )


def test_a_requeue_at_the_open_counts_a_requeue_and_no_attempt(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    with connect(database) as connection:
        claimed = jobs.claim(connection, WORKER, lambda: CLOSED)
        jobs.mark_running(connection, claimed, WORKER)
        given = jobs.give_back(
            connection, claimed, WORKER, jobs.REQUEUED_AT_OPEN, CLOSED
        )
        assert given == jobs.QUEUED
        again = jobs.claim(connection, WORKER, lambda: CLOSED)
        given = jobs.give_back(connection, again, WORKER, jobs.WORKER_STOPPED, CLOSED)
        assert given == jobs.QUEUED
    row = job_row(database, queued.job)
    assert (row["status"], row["claimed_by"], row["lease_until"]) == (
        "queued",
        None,
        None,
    )
    assert (row["attempts"], row["requeues"], row["last_reason"]) == (
        0,
        1,
        jobs.WORKER_STOPPED,
    )
    assert analysis_row(database, queued.analysis)["status"] == "queued"


def test_the_newest_migration_known_is_the_newest_file(database):
    files = [int(path.name.split("_", 1)[0]) for path in MIGRATIONS.glob("*.sql")]
    assert jobs.NEWEST_MIGRATION == max(files)
    with connect(database) as connection:
        assert jobs.migrated_version(connection) == max(files)
        connection.execute("drop table _sqlx_migrations")
        assert jobs.migrated_version(connection) is None


def test_the_limit_is_seeded_once_and_kept_when_already_set(database):
    with connect(database) as connection:
        jobs.seed_limit(connection, 3)
        jobs.seed_limit(connection, 7)
        row = connection.execute(
            "select value from settings where key = 'max_analysis_jobs'"
        ).fetchone()
    assert row == (3,)


def test_a_job_whose_target_names_no_analysis_is_claimed_with_none(database):
    set_limit(database, 2)
    with connect(database) as connection:
        job = uuid.uuid4()
        connection.execute(
            "insert into jobs (id, kind, target, status) values "
            "(%s, 'analysis', %s, 'queued')",
            (job, Jsonb({"run_id": "r"})),
        )
        claimed = jobs.claim(connection, WORKER, lambda: CLOSED)
    assert (claimed.id, claimed.analysis) == (job, None)
