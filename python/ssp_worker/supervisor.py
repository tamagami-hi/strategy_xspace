import logging
import os
import shutil
import signal
import subprocess
import sys
import threading
import time
import uuid
from dataclasses import dataclass
from datetime import UTC, datetime
from functools import partial
from pathlib import Path

import psycopg
from psycopg.rows import dict_row

from ssp_worker import jobs, market_hours
from ssp_worker.analyses import READS_MARKET
from ssp_worker.event_days import event_rows
from ssp_worker.inputs import INPUT_REFUSED, MEMORY_EXCEEDED
from ssp_worker.job_record import Limits, job_record
from ssp_worker.report import VIEW, OutputRefused, checked, stored_bytes, write_json

TAIL_BYTES = 4096
STOP_WAIT = 5
ANALYSIS = (
    "select id, owner_id, subject_kind, subject_ids, adjustment_id, kind, parameters, "
    "seed::text as seed, output_path from analyses where id = %s"
)


class NotReady(Exception):
    pass


@dataclass
class Child:
    claimed: jobs.Claimed
    process: subprocess.Popen
    folder: Path
    stderr: Path
    renewed: datetime
    started: float
    reads_market: bool


def utc_now() -> datetime:
    return datetime.now(UTC)


def environment(folder: Path) -> dict:
    return {
        "PATH": os.environ.get("PATH", os.defpath),
        "HOME": str(folder),
        "PYTHONHASHSEED": "0",
        "OMP_NUM_THREADS": "1",
        "OPENBLAS_NUM_THREADS": "1",
        "MKL_NUM_THREADS": "1",
        "MALLOC_ARENA_MAX": "1",
        "ARROW_DEFAULT_MEMORY_POOL": "system",
        "SSP_JOB_DIR": str(folder),
    }


def clear(folder: Path) -> None:
    for entry in folder.iterdir():
        if entry.name == VIEW:
            continue
        if entry.is_dir() and not entry.is_symlink():
            shutil.rmtree(entry)
        else:
            entry.unlink()


def market_table(data: Path, underlying: dict | None, closed, hours) -> dict | None:
    if not underlying or underlying.get("type") != "index":
        return None
    path = data / "market" / "daily" / f"{underlying['name']}.parquet"
    if not path.is_file():
        return None
    return {
        "name": underlying["name"],
        "path": str(path),
        "closed": closed(),
        "sessions": hours(),
    }


def last_line(path: Path) -> tuple[str, str]:
    try:
        with open(path, "rb") as file:
            file.seek(0, os.SEEK_END)
            file.seek(max(0, file.tell() - TAIL_BYTES))
            tail = file.read().decode(errors="replace")
    except FileNotFoundError:
        return "", ""
    lines = [line for line in tail.splitlines() if line.strip()]
    return tail, (lines[-1].strip() if lines else "")


def ended_with(code: int, line: str, limits: Limits) -> str:
    if code == INPUT_REFUSED and line:
        return line
    if code == MEMORY_EXCEEDED:
        return (
            "the analysis exceeded its memory limit, "
            f"SSP_WORKER_MEMORY_MIB={limits.memory_mib}"
        )
    if code == -signal.SIGXCPU:
        return (
            "the analysis exceeded its CPU limit, "
            f"SSP_WORKER_CPU_SECONDS={limits.cpu_seconds}"
        )
    if code == -signal.SIGXFSZ:
        return "the analysis exceeded its file size limit, 2 GiB"
    if code < 0:
        return f"the child was killed by signal {-code}"
    said = f": {line}" if line else ""
    return f"the child exited with code {code}{said}"


class Supervisor:
    def __init__(
        self,
        url: str,
        data: Path,
        worker: str | None = None,
        clock=utc_now,
        tick: float = 1.0,
        python: str = sys.executable,
        analysis_jobs: int = 2,
        log: logging.Logger | None = None,
        limits: Limits | None = None,
    ):
        self.url, self.data, self.clock = url, Path(data), clock
        self.tick_seconds = tick
        self.limits = limits or Limits()
        self.worker = worker or f"ssp-worker:{uuid.uuid4()}"
        self.python, self.analysis_jobs = python, analysis_jobs
        self.log = log or logging.getLogger("ssp_worker")
        self.connection: psycopg.Connection | None = None
        self.children: dict[uuid.UUID, Child] = {}

    def prepare(self) -> None:
        self.connection = psycopg.connect(self.url, autocommit=True)
        version = jobs.migrated_version(self.connection)
        if not version:
            raise NotReady("the database has no migration applied yet")
        if version > jobs.NEWEST_MIGRATION:
            self.log.warning(
                "the database is at migration %s; this worker knows migrations up "
                "to %s, and a later release's schema only adds to them",
                version,
                jobs.NEWEST_MIGRATION,
            )
        jobs.seed_limit(self.connection, self.analysis_jobs)
        self.connection.execute(f"listen {jobs.CHANNEL}")

    def run(self, stop: threading.Event) -> None:
        try:
            while not stop.is_set():
                try:
                    if self.connection is None:
                        self.prepare()
                    self.tick()
                    self.wait()
                except (psycopg.OperationalError, NotReady) as error:
                    self.log.warning("worker: the database is not reachable: %s", error)
                    self.close()
                    stop.wait(self.tick_seconds)
        finally:
            self.shutdown()

    def wait(self) -> None:
        for _ in self.connection.notifies(timeout=self.tick_seconds, stop_after=1):
            pass

    def tick(self) -> None:
        now = self.clock()
        self.watch(now)
        if market_hours.held(self.connection, now):
            self.stop_at_the_open()
            return
        while (
            claimed := jobs.claim(self.connection, self.worker, self.clock)
        ) is not None:
            self.start(claimed, now)

    def stop_at_the_open(self) -> None:
        now = self.clock()
        for child in list(self.children.values()):
            self.drop(child)
            if self.give_back(child, jobs.REQUEUED_AT_OPEN, now) == jobs.QUEUED:
                self.log.info("analysis job %s stopped at the open", child.claimed.id)

    def give_back(self, child: Child, reason: str, now: datetime) -> str | None:
        stored = self.measured(child.folder)
        ended = jobs.give_back(
            self.connection, child.claimed, self.worker, reason, now, stored
        )
        if ended == jobs.CANCELLED:
            self.log.info("analysis job %s cancelled", child.claimed.id)
        return ended

    def measured(self, folder: Path | None) -> int | None:
        if folder is None:
            return None
        try:
            return stored_bytes(folder)
        except OSError as error:
            self.log.warning("analysis output %s not measured: %s", folder, error)
            return None

    def fail(
        self,
        claimed: jobs.Claimed,
        now: datetime,
        error: str,
        folder: Path | None = None,
    ) -> None:
        self.log.warning("analysis job %s failed: %s", claimed.id, error)
        stored = self.measured(folder)
        jobs.finish(
            self.connection, claimed, self.worker, "failed", now, error, None, stored
        )

    def strategy(self, row: dict) -> jobs.Strategy:
        if row["subject_kind"] != "run":
            return jobs.Strategy()
        return jobs.strategy_of(self.connection, row["subject_ids"][0])

    def start(self, claimed: jobs.Claimed, now: datetime) -> None:
        row = None
        if claimed.analysis is not None:
            with self.connection.cursor(row_factory=dict_row) as cursor:
                row = cursor.execute(ANALYSIS, (claimed.analysis,)).fetchone()
        if row is None:
            self.fail(claimed, now, "the job names no analysis that exists")
            return
        folder = self.data / row["output_path"]
        compare = None
        if row["subject_kind"] == "compare":
            folder.mkdir(parents=True, exist_ok=True)
            compare = jobs.compare_of(row["owner_id"], row["subject_ids"], self.data)
        elif not (folder / "view").is_dir():
            self.fail(
                claimed, now, f"input refused: {folder / 'view'} is missing", folder
            )
            return
        clear(folder)
        strategy = self.strategy(row)
        closed = partial(market_hours.closed_everywhere, self.connection)
        hours = partial(market_hours.session_rows, self.connection)
        market = market_table(self.data, strategy.underlying, closed, hours)
        sweep = None
        if row["subject_kind"] == "sweep":
            sweep = jobs.sweep_of(self.connection, row["subject_ids"][0], self.data)
            if sweep is None:
                self.fail(claimed, now, "the job's sweep no longer exists", folder)
                return
        equity, events = None, None
        if row["subject_kind"] == "run":
            equity = jobs.equity_of(row["owner_id"], row["subject_ids"][0], self.data)
            events = event_rows(self.connection)
        record = job_record(
            claimed,
            row,
            folder,
            self.limits,
            market,
            strategy.ruin_level,
            sweep,
            compare,
            equity,
            events,
        )
        write_json(folder / "job.json", record)
        if not jobs.mark_running(self.connection, claimed, self.worker):
            return
        stderr = self.data / "tmp" / f"{claimed.id}.stderr"
        stderr.parent.mkdir(parents=True, exist_ok=True)
        with open(stderr, "wb") as sink:
            process = subprocess.Popen(
                [self.python, "-I", "-m", "ssp_worker.child", str(folder)],
                cwd=folder,
                env=environment(folder),
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=sink,
            )
        started = time.monotonic()
        self.children[claimed.id] = Child(
            claimed, process, folder, stderr, now, started, row["kind"] in READS_MARKET
        )
        self.log.info("analysis job %s started in %s", claimed.id, folder)

    def cancel(self, child: Child, now: datetime) -> None:
        self.drop(child)
        stored = self.measured(child.folder)
        jobs.finish(
            self.connection,
            child.claimed,
            self.worker,
            "cancelled",
            now,
            stored=stored,
        )
        self.log.info("analysis job %s cancelled", child.claimed.id)

    def watch(self, now: datetime) -> None:
        asked = jobs.cancel_asked(self.connection, list(self.children))
        for child in list(self.children.values()):
            code = child.process.poll()
            if code is not None:
                self.settle(child, code, now)
            elif child.claimed.id in asked:
                self.cancel(child, now)
            elif time.monotonic() - child.started > self.limits.wall_seconds:
                self.drop(child)
                self.fail(
                    child.claimed,
                    now,
                    "the analysis exceeded its wall-clock limit, "
                    f"SSP_WORKER_WALL_SECONDS={self.limits.wall_seconds}",
                    child.folder,
                )
            elif now - child.renewed >= jobs.RENEW_EVERY:
                if jobs.renew(self.connection, child.claimed, self.worker, now):
                    child.renewed = now
                else:
                    self.log.warning("analysis job %s lost its lease", child.claimed.id)
                    self.drop(child)

    def drop(self, child: Child) -> None:
        self.children.pop(child.claimed.id, None)
        if child.process.poll() is None:
            child.process.terminate()
            try:
                child.process.wait(STOP_WAIT)
            except subprocess.TimeoutExpired:
                child.process.kill()
                child.process.wait()
        child.stderr.unlink(missing_ok=True)

    def settle(self, child: Child, code: int, now: datetime) -> None:
        tail, line = last_line(child.stderr)
        self.drop(child)
        if tail.strip():
            self.log.info("analysis job %s said:\n%s", child.claimed.id, tail.rstrip())
        if code != 0:
            error = ended_with(code, line, self.limits)
            self.fail(child.claimed, now, error, child.folder)
            return
        try:
            summary = checked(child.folder)
        except OutputRefused as refused:
            error = f"the outputs were refused: {refused}"
            self.fail(child.claimed, now, error, child.folder)
            return
        stored = self.measured(child.folder)
        finished = jobs.finish(
            self.connection,
            child.claimed,
            self.worker,
            "done",
            now,
            None,
            summary,
            stored,
        )
        if finished and child.reads_market:
            self.remove_view(child.folder)
        self.log.info("analysis job %s done: %s", child.claimed.id, summary["status"])

    def remove_view(self, folder: Path) -> None:
        try:
            shutil.rmtree(folder / VIEW)
        except OSError as error:
            self.log.warning("analysis view in %s not removed: %s", folder, error)

    def shutdown(self) -> None:
        now = self.clock()
        for child in list(self.children.values()):
            self.drop(child)
            if self.connection is None:
                continue
            try:
                self.give_back(child, jobs.WORKER_STOPPED, now)
            except psycopg.Error as error:
                self.log.warning(
                    "analysis job %s stays claimed: %s", child.claimed.id, error
                )
        self.close()

    def close(self) -> None:
        if self.connection is not None:
            self.connection.close()
            self.connection = None
