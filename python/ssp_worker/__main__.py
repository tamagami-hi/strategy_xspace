import logging
import os
import signal
import sys
import threading
from collections.abc import Mapping
from dataclasses import dataclass

REQUIRED = ("SSP_DATABASE_URL", "SSP_APP_DATA_DIR")


@dataclass(frozen=True)
class WorkerConfig:
    missing: tuple[str, ...]

    @property
    def complete(self) -> bool:
        return not self.missing


def read_config(environ: Mapping[str, str]) -> WorkerConfig:
    missing = tuple(name for name in REQUIRED if not environ.get(name, "").strip())
    return WorkerConfig(missing=missing)


def run(config: WorkerConfig, stop: threading.Event, log: logging.Logger) -> None:
    if not config.complete:
        log.warning("worker configuration incomplete: %s", ", ".join(config.missing))
    log.info("worker waiting for jobs")
    while not stop.wait(1.0):
        pass
    log.info("worker stopped")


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
    run(read_config(os.environ), stop, logging.getLogger("ssp_worker"))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
