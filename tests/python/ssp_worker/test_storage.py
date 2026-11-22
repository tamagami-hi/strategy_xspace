import stat

import psycopg
import pytest
from conftest import CLOSED, analysis_row, job_row, queue_analysis, set_limit
from test_supervisor import drive, ended, supervisor

from ssp_worker import jobs
from ssp_worker import supervisor as supervised
from ssp_worker.report import stored_bytes
from ssp_worker.supervisor import Limits


def outputs(folder):
    files = [p for p in folder.rglob("*") if p.is_file()]
    return sum(p.stat().st_size for p in files if "view" not in p.parts)


def counter(database, queued):
    return analysis_row(database, queued.analysis)["results_bytes"]


def fake_child(tmp_path, script):
    fake = tmp_path / "fake-child"
    fake.write_text(script)
    fake.chmod(fake.stat().st_mode | stat.S_IXUSR)
    return str(fake)


def test_stored_bytes_adds_every_file_but_the_top_level_view(tmp_path):
    (tmp_path / "view").mkdir()
    (tmp_path / "view" / "daily.parquet").write_text("the run counts these")
    (tmp_path / "tables" / "view").mkdir(parents=True)
    (tmp_path / "tables" / "view" / "kept.parquet").write_text("123")
    (tmp_path / "report.json").write_text("12345")
    assert stored_bytes(tmp_path) == 8


def test_a_folder_that_is_not_there_stores_nothing(tmp_path):
    assert stored_bytes(tmp_path / "gone") == 0


def test_a_folder_that_cannot_be_read_raises_and_is_never_zero(tmp_path):
    file = tmp_path / "a-file"
    file.write_text("12345")
    with pytest.raises(NotADirectoryError):
        stored_bytes(file)


def test_a_done_analysis_records_every_byte_but_its_view(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"
    assert outputs(queued.folder) > 0
    assert counter(database, queued) == outputs(queued.folder)


def test_a_failed_child_records_what_it_left(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path / "data")
    script = "#!/bin/sh\nprintf 'partial' > stray.txt\nexit 1\n"
    python = fake_child(tmp_path, script)
    worker = supervisor(database, tmp_path / "data", python=python)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "failed"
    assert (queued.folder / "stray.txt").exists()
    assert counter(database, queued) == outputs(queued.folder)


def test_a_refused_output_records_what_it_left(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path / "data")
    python = fake_child(tmp_path, "#!/bin/sh\nprintf 'not json' > report.json\n")
    worker = supervisor(database, tmp_path / "data", python=python)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "failed"
    assert counter(database, queued) == outputs(queued.folder)


def test_a_child_past_its_wall_clock_records_what_it_left(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path / "data")
    script = "#!/bin/sh\nprintf 'partial' > stray.txt\nexec sleep 30\n"
    python = fake_child(tmp_path, script)
    limits = Limits(wall_seconds=1)
    worker = supervisor(database, tmp_path / "data", python=python, limits=limits)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert "wall-clock" in job_row(database, queued.job)["error"]
    assert counter(database, queued) == outputs(queued.folder)


def test_a_missing_view_fails_with_nothing_stored(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    for path in (queued.folder / "view").iterdir():
        path.unlink()
    (queued.folder / "view").rmdir()
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "failed"
    assert counter(database, queued) == 0


def test_an_output_that_cannot_be_measured_leaves_the_counter_unknown(
    database, tmp_path, monkeypatch
):
    def unreadable(_folder):
        raise PermissionError("unreadable")

    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    monkeypatch.setattr(supervised, "stored_bytes", unreadable)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"
    assert counter(database, queued) is None


def test_a_requeue_keeps_no_counter_and_a_later_finish_sets_it_once(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    now = supervised.utc_now()
    with psycopg.connect(database, autocommit=True) as connection:
        claimed = jobs.claim(connection, "w", lambda: CLOSED)
        assert jobs.mark_running(connection, claimed, "w")
        given = jobs.give_back(connection, claimed, "w", jobs.REQUEUED_AT_OPEN, now)
        assert given == jobs.QUEUED
        assert counter(database, queued) is None
        claimed = jobs.claim(connection, "w", lambda: CLOSED)
        assert jobs.finish(connection, claimed, "w", "done", now, None, {}, 41)
    assert counter(database, queued) == 41
