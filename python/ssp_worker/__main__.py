import logging
import os
import signal
import sys
import threading
from collections.abc import Mapping
from dataclasses import dataclass, field
from pathlib import Path

from ssp_worker.supervisor import Limits, Refused, Supervisor

REQUIRED = ("SSP_DATABASE_URL", "SSP_APP_DATA_DIR")
DEFAULT_ANALYSIS_JOBS = 2


class ConfigError(Exception):
    pass


@dataclass(frozen=True)
class WorkerConfig:
    missing: tuple[str, ...]
    database_url: str | None = None
    data_dir: Path | None = None
    analysis_jobs: int = DEFAULT_ANALYSIS_JOBS
    limits: Limits = field(default_factory=Limits)

    @property
    def complete(self) -> bool:
        return not self.missing


def whole_number(environ: Mapping[str, str], name: str, unset: int) -> int:
    text = environ.get(name, "").strip()
    if not text:
        return unset
    if not text.isdigit() or int(text) < 1:
        raise ConfigError(f"{name} is not a whole number from 1: {text}")
    return int(text)


def read_config(environ: Mapping[str, str]) -> WorkerConfig:
    value = {name: environ.get(name, "").strip() for name in REQUIRED}
    missing = tuple(name for name in REQUIRED if not value[name])
    data = value["SSP_APP_DATA_DIR"]
    return WorkerConfig(
        missing=missing,
        database_url=value["SSP_DATABASE_URL"] or None,
        data_dir=Path(data) if data else None,
        analysis_jobs=whole_number(
            environ, "SSP_MAX_ANALYSIS_JOBS", DEFAULT_ANALYSIS_JOBS
        ),
        limits=Limits(
            cpu_seconds=whole_number(
                environ, "SSP_WORKER_CPU_SECONDS", Limits.cpu_seconds
            ),
            memory_mib=whole_number(
                environ, "SSP_WORKER_MEMORY_MIB", Limits.memory_mib
            ),
            wall_seconds=whole_number(
                environ, "SSP_WORKER_WALL_SECONDS", Limits.wall_seconds
            ),
        ),
    )


def run(config: WorkerConfig, stop: threading.Event, log: logging.Logger) -> int:
    if not config.complete:
        log.warning("worker configuration incomplete: %s", ", ".join(config.missing))
        log.info("worker waiting for jobs")
        while not stop.wait(1.0):
            pass
        log.info("worker stopped")
        return 0
    log.info("worker waiting for jobs")
    supervisor = Supervisor(
        config.database_url,
        config.data_dir,
        analysis_jobs=config.analysis_jobs,
        log=log,
        limits=config.limits,
    )
    try:
        supervisor.run(stop)
    except Refused as refused:
        log.error("worker refuses to start: %s", refused)
        return 1
    log.info("worker stopped")
    return 0


def main(stop: threading.Event | None = None) -> int:
    logging.basicConfig(
        stream=sys.stderr,
        level=logging.INFO,
        format="%(asctime)s %(levelname)s %(name)s: %(message)s",
    )
    if stop is None:
        stop = threading.Event()
        for signum in (signal.SIGTERM, signal.SIGINT):
            signal.signal(signum, lambda _signum, _frame: stop.set())
    try:
        config = read_config(os.environ)
    except ConfigError as error:
        logging.getLogger("ssp_worker").error("worker configuration invalid: %s", error)
        return 2
    return run(config, stop, logging.getLogger("ssp_worker"))


if __name__ == "__main__":
    raise SystemExit(main())
