import uuid
from collections.abc import Callable
from dataclasses import dataclass
from datetime import datetime, timedelta
from pathlib import Path

import psycopg
from psycopg.types.json import Jsonb

from ssp_worker import market_hours

CHANNEL = "ssp_jobs"
CLAIM_LOCK = 0x5350_4A4F_4253
LEASE = timedelta(seconds=60)
RENEW_EVERY = timedelta(seconds=20)
VIEW_RECORD = "view.json"
VIEW_METRICS = "metrics.json"
BASE_VIEW = Path("analysis") / "base" / "view"
EQUITY_FILE = "equity.parquet"
ENTRY_IV_FILE = "entry_iv.parquet"
FILLS_FILE = "fills.parquet"
EVENT_LOG_FILE = "events.parquet"
NEWEST_MIGRATION = 27
MAX_ANALYSIS_JOBS = "max_analysis_jobs"
REQUEUED_AT_OPEN = "requeued_at_open"
WORKER_STOPPED = "worker_stopped"
QUEUED = "queued"
CANCELLED = "cancelled"

STRATEGY = """
    select versions.spec -> 'underlying', versions.spec -> 'ruin_level',
        versions.spec -> 'parameters', runs.parameters
    from runs join strategy_versions versions
        on versions.strategy_id = runs.strategy_id
        and versions.version = runs.strategy_version
    where runs.id = %s
"""
SWEEP = "select kind, objective, trials_total, split from sweeps where id = %s"
RUN_KEPT = "select sweep_id is not null, candles from runs where id = %s"
TRIALS = """
    select run_id, daily_path from trial_ledger
    where sweep_id = %s and source = 'sweep_trial' order by trial_index
"""
CLAIM = """
select j.id, j.target ->> 'analysis_id' from jobs j
where j.status = 'queued' and j.kind = 'analysis'
  and (select count(*) from jobs b where b.kind = 'analysis'
       and b.status in ('claimed', 'running'))
      < (select (value #>> '{}')::int from settings where key = %s)
order by j.priority desc, j.created_at, j.id
for update of j skip locked
limit 1
"""
STOP_ASKED = """
select cancel_requested from jobs
where id = %s and claimed_by = %s and status in ('claimed', 'running')
for update
"""


@dataclass(frozen=True)
class Claimed:
    id: uuid.UUID
    analysis: uuid.UUID | None


@dataclass(frozen=True)
class Strategy:
    underlying: dict | None = None
    ruin_level: float | dict | None = None


def resolved_ruin_level(level, declared: dict | None, chosen: dict | None):
    if not isinstance(level, dict):
        return level
    name = level.get("param")
    if chosen and name in chosen:
        return chosen[name]
    return (declared or {}).get(name, {}).get("value", level)


def strategy_of(connection, run: uuid.UUID) -> Strategy:
    found = connection.execute(STRATEGY, (run,)).fetchone()
    if found is None:
        return Strategy()
    underlying, level, declared, chosen = found
    return Strategy(underlying, resolved_ruin_level(level, declared, chosen))


def run_inputs(owner: uuid.UUID, run: uuid.UUID, data: Path) -> dict:
    folder = data / "users" / str(owner) / "runs" / str(run)
    named = {
        "equity": EQUITY_FILE,
        "entry_iv": ENTRY_IV_FILE,
        "fills": FILLS_FILE,
        "event_log": EVENT_LOG_FILE,
    }
    paths = {key: folder / name for key, name in named.items()}
    return {key: str(path) for key, path in paths.items() if path.is_file()}


def kept_of(connection, run: uuid.UUID) -> dict:
    found = connection.execute(RUN_KEPT, (run,)).fetchone()
    if found is None:
        return {}
    trial, candles = found
    return {"run_kept": {"trial": trial, "candles": candles}}


def compare_of(owner: uuid.UUID, runs: list[uuid.UUID], data: Path) -> dict:
    views = [
        (run, data / "users" / str(owner) / "runs" / str(run) / BASE_VIEW)
        for run in runs
    ]
    return {"runs": [compared_run(run, view) for run, view in views]}


def compared_run(run: uuid.UUID, view: Path) -> dict:
    listed = {
        "run_id": str(run),
        "daily": str(view / "daily.parquet"),
        "view": str(view / VIEW_RECORD),
    }
    stated = view / VIEW_METRICS
    return listed | ({"metrics": str(stated)} if stated.is_file() else {})


def sweep_of(connection, sweep: uuid.UUID, data: Path) -> dict | None:
    found = connection.execute(SWEEP, (sweep,)).fetchone()
    if found is None:
        return None
    trials = connection.execute(TRIALS, (sweep,)).fetchall()
    return {
        "kind": found[0],
        "objective": found[1],
        "trials_total": found[2],
        "embargo_sessions": (found[3] or {}).get("embargo_sessions"),
        "trials": [
            {
                "run_id": str(run),
                "daily": str(data / daily),
                "view": str((data / daily).with_name(VIEW_RECORD)),
            }
            for run, daily in trials
        ],
    }


def analysis_id(text: str | None) -> uuid.UUID | None:
    try:
        return uuid.UUID(text)
    except (TypeError, ValueError):
        return None


def claim(connection: psycopg.Connection, worker: str, clock: Callable[[], datetime]):
    with connection.transaction():
        connection.execute("select pg_advisory_xact_lock(%s)", (CLAIM_LOCK,))
        found = connection.execute(CLAIM, (MAX_ANALYSIS_JOBS,)).fetchone()
        if found is None:
            return None
        now = clock()
        if market_hours.held(connection, now):
            return None
        connection.execute(
            "update jobs set status = 'claimed', claimed_by = %s, lease_until = %s, "
            "started_at = coalesce(started_at, %s) where id = %s",
            (worker, now + LEASE, now, found[0]),
        )
    return Claimed(found[0], analysis_id(found[1]))


def mirror(
    connection, claimed: Claimed, status: str, summary=None, finished=None, stored=None
):
    if claimed.analysis is None:
        return
    connection.execute(
        "update analyses set status = %s, summary = coalesce(%s, summary), "
        "finished_at = %s, results_bytes = coalesce(%s::bigint, results_bytes) "
        "where id = %s",
        (
            status,
            None if summary is None else Jsonb(summary),
            finished,
            stored,
            claimed.analysis,
        ),
    )


def mark_running(connection, claimed: Claimed, worker: str) -> bool:
    with connection.transaction():
        marked = connection.execute(
            "update jobs set status = 'running' where id = %s and claimed_by = %s "
            "and status = 'claimed'",
            (claimed.id, worker),
        ).rowcount
        if marked:
            mirror(connection, claimed, "running")
    return marked == 1


def cancel_asked(connection, ids: list[uuid.UUID]) -> set[uuid.UUID]:
    if not ids:
        return set()
    found = connection.execute(
        "select id from jobs where id = any(%s) and cancel_requested", (ids,)
    ).fetchall()
    return {row[0] for row in found}


def renew(connection, claimed: Claimed, worker: str, now: datetime) -> bool:
    renewed = connection.execute(
        "update jobs set lease_until = %s where id = %s and claimed_by = %s "
        "and status in ('claimed', 'running')",
        (now + LEASE, claimed.id, worker),
    ).rowcount
    return renewed == 1


def finish(
    connection, claimed, worker, status, now, error=None, summary=None, stored=None
) -> bool:
    progress = None if summary is None else Jsonb(summary)
    with connection.transaction():
        finished = connection.execute(
            "update jobs set status = %s, error = %s, finished_at = %s, "
            "lease_until = null, progress = coalesce(%s, progress) "
            "where id = %s and claimed_by = %s and status in ('claimed', 'running')",
            (status, error, now, progress, claimed.id, worker),
        ).rowcount
        if finished:
            recorded = summary if error is None else {"error": error}
            mirror(connection, claimed, status, recorded, now, stored)
    return finished == 1


def give_back(
    connection, claimed: Claimed, worker: str, reason: str, now: datetime, stored=None
) -> str | None:
    with connection.transaction():
        asked = connection.execute(STOP_ASKED, (claimed.id, worker)).fetchone()
        if asked is None:
            return None
        if asked[0]:
            finish(connection, claimed, worker, CANCELLED, now, stored=stored)
            return CANCELLED
        connection.execute(
            "update jobs set status = 'queued', claimed_by = null, lease_until = null, "
            "last_reason = %s, requeues = requeues + "
            "case when %s = %s then 1 else 0 end where id = %s",
            (reason, reason, REQUEUED_AT_OPEN, claimed.id),
        )
        mirror(connection, claimed, QUEUED)
    return QUEUED


def migrated_version(connection) -> int | None:
    try:
        with connection.transaction():
            found = connection.execute(
                "select coalesce(max(version), 0) from _sqlx_migrations where success"
            ).fetchone()
    except psycopg.errors.UndefinedTable:
        return None
    return found[0]


def seed_limit(connection, analyses: int) -> None:
    connection.execute(
        "insert into settings (key, value) values (%s, %s) on conflict (key) do nothing",
        (MAX_ANALYSIS_JOBS, Jsonb(analyses)),
    )
