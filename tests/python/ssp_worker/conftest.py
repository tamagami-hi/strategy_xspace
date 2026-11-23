import json
import os
import shutil
import subprocess
import sys
import uuid
from dataclasses import dataclass
from datetime import UTC, datetime
from pathlib import Path

import psycopg
import pytest
from psycopg.rows import dict_row
from psycopg.types.json import Jsonb

from ssp_worker.supervisor import environment

RESULTS = Path(__file__).resolve().parents[1] / "fixtures" / "results"
BASE = RESULTS / "run" / "analysis" / "base"
MIGRATIONS = Path(__file__).resolve().parents[3] / "migrations"
SEED = "12345678901234567890"
RUN_ID = "0192f5a0-0000-7000-8000-0000000000a1"
CLOSED = datetime(2026, 10, 31, 6, 30, tzinfo=UTC)
LIMITS = {
    "cpu_seconds": 120,
    "memory_mib": 4096,
    "open_files": 256,
    "file_size_bytes": 2**31,
}
SQLX = """create table _sqlx_migrations (
    version bigint primary key, description text not null,
    installed_on timestamptz not null default now(), success bool not null,
    checksum bytea not null, execution_time bigint not null)"""


def migrate(url: str) -> None:
    with psycopg.connect(url, autocommit=True) as connection:
        connection.execute(SQLX)
        for path in sorted(MIGRATIONS.glob("*.sql")):
            connection.execute(path.read_text())
            version = int(path.name.split("_", 1)[0])
            connection.execute(
                "insert into _sqlx_migrations (version, description, success, "
                "checksum, execution_time) values (%s, %s, true, '\\x00', 0)",
                (version, path.stem),
            )


@pytest.fixture
def database():
    server = os.environ.get("SSP_TEST_DATABASE_URL")
    if not server:
        pytest.fail(
            "SSP_TEST_DATABASE_URL is unset: the worker's database tests need a "
            "Postgres; start the throwaway one README.md's Getting started names"
        )
    name = f"ssp_test_{uuid.uuid4().hex}"
    with psycopg.connect(server, autocommit=True) as maintenance:
        maintenance.execute(f"create database {name}")
    url = f"{server.rsplit('/', 1)[0]}/{name}"
    try:
        migrate(url)
        yield url
    finally:
        with psycopg.connect(server, autocommit=True) as maintenance:
            maintenance.execute(f"drop database if exists {name} with (force)")


@dataclass(frozen=True)
class Queued:
    analysis: uuid.UUID
    job: uuid.UUID
    owner: uuid.UUID
    run: uuid.UUID
    folder: Path


def owner_of(connection) -> uuid.UUID:
    found = connection.execute("select id from users where username = 'ann'").fetchone()
    if found:
        return found[0]
    owner = uuid.uuid4()
    connection.execute(
        "insert into users (id, username, email, role, password_hash, "
        "must_change_password, active) values (%s, 'ann', 'ann@example.com', "
        "'user', 'unused', false, true)",
        (owner,),
    )
    return owner


def queue_analysis(url, data: Path, adjustment=None, kind="full", parameters=None):
    with psycopg.connect(url, autocommit=True) as connection:
        owner = owner_of(connection)
        run, analysis, job = uuid.uuid4(), uuid.uuid4(), uuid.uuid4()
        view = str(adjustment) if adjustment else "base"
        output = f"users/{owner}/runs/{run}/analysis/{view}"
        copy_view(data / output)
        connection.execute(
            "insert into analyses (id, owner_id, subject_kind, subject_ids, "
            "adjustment_id, kind, automatic, parameters, seed, status, output_path) "
            "values (%s, %s, 'run', array[%s], %s, %s, true, %s, %s, 'queued', %s)",
            (
                analysis,
                owner,
                run,
                adjustment,
                kind,
                Jsonb(parameters or {}),
                SEED,
                output,
            ),
        )
        connection.execute(
            "insert into jobs (id, owner_id, kind, target, status) "
            "values (%s, %s, 'analysis', %s, 'queued')",
            (job, owner, Jsonb({"analysis_id": str(analysis)})),
        )
    return Queued(analysis, job, owner, run, data / output)


def set_limit(url: str, analyses: int) -> None:
    with psycopg.connect(url, autocommit=True) as connection:
        connection.execute(
            "insert into settings (key, value) values ('max_analysis_jobs', %s) "
            "on conflict (key) do update set value = excluded.value",
            (Jsonb(analyses),),
        )


def set_hold(url: str, on: bool) -> None:
    with psycopg.connect(url, autocommit=True) as connection:
        connection.execute(
            "insert into settings (key, value) values ('market_hours_hold', %s) "
            "on conflict (key) do update set value = excluded.value",
            (Jsonb(on),),
        )


def job_row(url: str, job: uuid.UUID) -> dict:
    with psycopg.connect(url, row_factory=dict_row) as connection:
        return connection.execute("select * from jobs where id = %s", (job,)).fetchone()


def analysis_row(url: str, analysis: uuid.UUID) -> dict:
    with psycopg.connect(url, row_factory=dict_row) as connection:
        query = "select * from analyses where id = %s"
        return connection.execute(query, (analysis,)).fetchone()


@pytest.fixture
def written():
    return json.loads((RESULTS / "values.json").read_text())


def copy_view(target: Path) -> Path:
    shutil.copytree(BASE, target)
    return target


@pytest.fixture
def folder(tmp_path):
    return copy_view(tmp_path / "analysis" / "base")


def write_job(
    target: Path, analyses=("permutation",), seed=SEED, limits=LIMITS, **changed
) -> dict:
    job = {
        "ssp_schema": 1,
        "analysis_id": "0192f5a0-0000-7000-8000-0000000000b1",
        "job_id": "0192f5a0-0000-7000-8000-0000000000c1",
        "kind": "full",
        "scope": {"subject_kind": "run", "run_id": RUN_ID, "view": "base"},
        "folder": str(target),
        "analyses": list(analyses),
        "parameters": {},
        "seed": seed,
    }
    if limits is not None:
        job["limits"] = limits
    job.update(changed)
    (target / "job.json").write_text(json.dumps(job))
    return job


def run_child(folder: Path, python=sys.executable) -> subprocess.CompletedProcess:
    return subprocess.run(
        [python, "-I", "-m", "ssp_worker.child", str(folder)],
        cwd=folder,
        env=environment(folder),
        capture_output=True,
        text=True,
        timeout=120,
    )
