import atexit
import errno
import hashlib
import importlib.metadata
import logging
import os
import platform
import resource
import signal
import sys
import time
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np

from ssp_worker.analyses import ANALYSES, Seeded
from ssp_worker.attribution_inputs import read_attributed
from ssp_worker.compare_inputs import CompareView, read_compare
from ssp_worker.entry_iv_inputs import read_entry_iv, read_run_kept
from ssp_worker.equity_inputs import read_equity
from ssp_worker.event_days import read_events
from ssp_worker.event_log_inputs import read_event_log
from ssp_worker.fills_inputs import read_fills
from ssp_worker.held_on_inputs import read_held_on
from ssp_worker.inputs import (
    INPUT_REFUSED,
    MEMORY_EXCEEDED,
    InputRefused,
    SweepView,
    View,
    read_hashed,
    read_json,
)
from ssp_worker.left_out import left_out_of
from ssp_worker.margin_inputs import read_margin
from ssp_worker.metrics_inputs import read_metrics
from ssp_worker.position_inputs import read_positions
from ssp_worker.report import failed, write_figure, write_json, write_table
from ssp_worker.session_inputs import read_fill_ticks, read_session_dte
from ssp_worker.smile_inputs import read_smile
from ssp_worker.sweep_inputs import read_sweep

JOB = "job.json"
REPORT_SECONDS = 5
CPU_TEXT = "the analysis exceeded its CPU limit"
LIBRARY_OUT_OF_MEMORY = "not enough memory"
log = logging.getLogger("ssp_worker.child")


class CpuExceeded(BaseException):
    pass


def over_cpu(signum, frame) -> None:
    signal.signal(signal.SIGXCPU, signal.SIG_IGN)
    raise CpuExceeded()


def check(job: dict, registry: dict) -> int:
    kind = job.get("scope", {}).get("subject_kind")
    if kind not in ("run", "sweep", "compare"):
        raise InputRefused(f"{JOB}: the analysis of a {kind} is not built")
    unknown = [name for name in job.get("analyses", []) if name not in registry]
    if unknown:
        raise InputRefused(f"{JOB} names analyses not built: {', '.join(unknown)}")
    seed = job.get("seed")
    if not (isinstance(seed, str) and seed.isdigit() and int(seed) < 2**64):
        raise InputRefused(
            f"{JOB}: the seed {seed!r} is not an unsigned 64-bit integer"
        )
    return int(seed)


def draws(seed: int, name: str) -> np.random.Generator:
    key = int.from_bytes(hashlib.sha256(name.encode()).digest()[:4], "big")
    sequence = np.random.SeedSequence(seed, spawn_key=(key,))
    return np.random.Generator(np.random.PCG64(sequence))


def versions() -> dict:
    found = {"python": platform.python_version()}
    for distribution in importlib.metadata.distributions():
        found[distribution.metadata["Name"].lower()] = distribution.version
    return dict(sorted(found.items()))


def subject_of(folder: Path, job: dict) -> View | SweepView | CompareView:
    if job["scope"]["subject_kind"] == "sweep":
        return read_sweep(folder, job.get("sweep"))
    if job["scope"]["subject_kind"] == "compare":
        return read_compare(job.get("compare"))
    view = read_positions(folder, read_attributed(folder, job.get("market")))
    view = read_fill_ticks(folder, read_session_dte(folder, view))
    view = read_equity(job.get("equity"), read_metrics(folder, view))
    view = read_events(job.get("events"), read_entry_iv(job.get("entry_iv"), view))
    view = read_fills(job.get("fills"), read_run_kept(job.get("run_kept"), view))
    view = read_event_log(job.get("event_log"), view)
    view = read_held_on(folder, view)
    return read_margin(folder, read_smile(folder, view))


def scope_of(job: dict, view: View | SweepView | CompareView) -> dict:
    scope = job["scope"]
    if isinstance(view, CompareView):
        return scope
    if isinstance(view, SweepView):
        return scope | {
            "kind": view.kind,
            "objective": view.objective,
            "trials": len(view.trials),
        }
    record = view.record
    return {
        "subject_kind": scope["subject_kind"],
        "run_id": scope["run_id"],
        "view": scope["view"],
        "days_kept": record["kept_days"],
        "days_removed": record["removed_days"],
        "days_gap": record["gap_days"],
    }


def said_of(view: View | SweepView | CompareView) -> dict:
    left_out = left_out_of(view)
    return {} if left_out is None else {"left_out": left_out}


def out_of_memory(error: BaseException) -> bool:
    if isinstance(error, OSError):
        return error.errno == errno.ENOMEM or LIBRARY_OUT_OF_MEMORY in str(error)
    return isinstance(error, MemoryError)


def over_its_memory(job: dict) -> MemoryError:
    mib = job.get("limits", {}).get("memory_mib")
    return MemoryError(
        f"the analysis exceeded its memory limit, SSP_WORKER_MEMORY_MIB={mib}"
    )


def over_its_cpu(job: dict, text: str) -> CpuExceeded:
    seconds = job.get("limits", {}).get("cpu_seconds")
    return CpuExceeded(f"{text}, SSP_WORKER_CPU_SECONDS={seconds}")


@dataclass
class Written:
    items: dict = field(default_factory=dict)
    tables: list = field(default_factory=list)
    figures: list = field(default_factory=list)
    failures: list = field(default_factory=list)
    missing: dict = field(default_factory=lambda: {"figures": [], "tables": []})
    wall: dict = field(default_factory=dict)
    stopped: str | None = None

    def fail(self, name: str, analysis, error: BaseException) -> None:
        self.items |= {key: failed(error) for key in analysis.items}
        self.failures.append(name)
        self.tables = [table for table in self.tables if table not in analysis.tables]
        self.figures = [
            shown for shown in self.figures if shown not in analysis.figures
        ]
        self.missing["figures"] += analysis.figures
        self.missing["tables"] += analysis.tables

    def keep(self, folder: Path, output) -> None:
        self.items |= output.items
        for table, rows in output.tables.items():
            write_table(folder / "tables" / f"{table}.parquet", rows)
            self.tables.append(table)
        for figure, drawn in output.figures.items():
            write_figure(folder / "figures" / f"{figure}.json", drawn)
            self.figures.append(figure)


def run_one(folder: Path, job: dict, view, seed: int, name: str, analysis, written):
    if written.stopped is not None:
        text = f"not run: the job reached its CPU limit in {written.stopped}"
        written.fail(name, analysis, over_its_cpu(job, text))
        return
    try:
        parameters = job.get("parameters", {}).get(name, {})
        parameters = parameters | {"ruin_level": job.get("ruin_level")}
        output = analysis.compute(
            view, Seeded(job["seed"], draws(seed, name)), parameters
        )
    except InputRefused:
        raise
    except CpuExceeded:
        stop(job, name, analysis, written)
        return
    except Exception as error:
        if out_of_memory(error):
            log.warning("analysis %s exceeded its memory limit", name)
            error = over_its_memory(job)
        else:
            log.exception("analysis %s failed", name)
        written.fail(name, analysis, error)
        return
    try:
        written.keep(folder, output)
    except CpuExceeded:
        stop(job, name, analysis, written)


def stop(job: dict, name: str, analysis, written: Written) -> None:
    log.warning("analysis %s exceeded the job's CPU limit", name)
    written.fail(name, analysis, over_its_cpu(job, CPU_TEXT))
    written.stopped = name


def run(folder: Path, job: dict, registry=ANALYSES) -> dict:
    seed = check(job, registry)
    view = subject_of(folder, job)
    hashes = {}
    read_hashed(folder / JOB, hashes, JOB)
    hashes |= view.hashes
    for name in ("tables", "figures"):
        (folder / name).mkdir(exist_ok=True)
    written = Written()
    for name in job["analyses"]:
        started = time.monotonic()
        run_one(folder, job, view, seed, name, registry[name], written)
        written.wall[name] = round(time.monotonic() - started, 3)
    items, tables, figures = written.items, written.tables, written.figures
    failures, missing, wall = written.failures, written.missing, written.wall
    report = {
        "status": "partial" if failures else "complete",
        "scope": scope_of(job, view) | said_of(view),
        "items": items,
        "tables": sorted(tables),
        "figures": sorted(figures),
        "failed": failures,
        "missing": {kind: sorted(names) for kind, names in missing.items()},
    }
    write_json(folder / "report.json", report)
    manifest = {
        "analysis_id": job.get("analysis_id"),
        "inputs": hashes,
        "seed": job["seed"],
        "versions": versions(),
        "wall_seconds": wall,
    }
    write_json(folder / "manifest.json", manifest)
    return report


def limits_of(job: dict) -> dict:
    limits = job.get("limits")
    names = ("cpu_seconds", "memory_mib", "open_files", "file_size_bytes")
    if not isinstance(limits, dict) or not all(
        type(limits.get(name)) is int and limits[name] > 0 for name in names
    ):
        raise InputRefused(f"{JOB} names no limits ({', '.join(names)})")
    return limits


def apply_limits(limits: dict) -> None:
    cpu, memory = limits["cpu_seconds"], limits["memory_mib"] * 2**20
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    resource.setrlimit(resource.RLIMIT_NOFILE, (limits["open_files"],) * 2)
    resource.setrlimit(resource.RLIMIT_FSIZE, (limits["file_size_bytes"],) * 2)
    signal.signal(signal.SIGXCPU, over_cpu)
    resource.setrlimit(resource.RLIMIT_CPU, (cpu, cpu + REPORT_SECONDS))
    resource.setrlimit(resource.RLIMIT_AS, (memory, memory))


def main(argv: list[str]) -> int:
    logging.basicConfig(stream=sys.stderr, level=logging.INFO, format="%(message)s")
    folder = Path(argv[0])
    try:
        job = read_json(folder / JOB)
        apply_limits(limits_of(job))
        run(folder, job)
    except InputRefused as refused:
        print(f"input refused: {refused}", file=sys.stderr)
        return INPUT_REFUSED
    except (MemoryError, OSError) as error:
        if not out_of_memory(error):
            raise
        os._exit(MEMORY_EXCEEDED)
    except CpuExceeded:
        signal.signal(signal.SIGXCPU, signal.SIG_DFL)
        os.kill(os.getpid(), signal.SIGXCPU)
    return 0


def leave(code: int) -> None:
    sys.stdout.flush()
    sys.stderr.flush()
    os._exit(code)


def ended(argv: list[str]) -> int:
    code = 1
    try:
        code = main(argv)
        return code
    finally:
        atexit.register(leave, code)


if __name__ == "__main__":
    raise SystemExit(ended(sys.argv[1:]))
