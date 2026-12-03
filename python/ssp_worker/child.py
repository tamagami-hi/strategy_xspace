import atexit
import hashlib
import importlib.metadata
import logging
import os
import platform
import resource
import sys
import time
from pathlib import Path

import numpy as np

from ssp_worker.analyses import ANALYSES, Seeded
from ssp_worker.attribution_inputs import read_attributed
from ssp_worker.compare_inputs import CompareView, read_compare
from ssp_worker.inputs import (
    INPUT_REFUSED,
    MEMORY_EXCEEDED,
    InputRefused,
    SweepView,
    View,
    read_bytes,
    read_json,
    read_sweep,
)
from ssp_worker.margin_inputs import read_margin
from ssp_worker.position_inputs import read_positions
from ssp_worker.report import failed, write_figure, write_json, write_table
from ssp_worker.smile_inputs import read_smile

JOB = "job.json"
log = logging.getLogger("ssp_worker.child")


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


def over_its_memory(job: dict) -> MemoryError:
    mib = job.get("limits", {}).get("memory_mib")
    return MemoryError(
        f"the analysis exceeded its memory limit, SSP_WORKER_MEMORY_MIB={mib}"
    )


def run(folder: Path, job: dict, registry=ANALYSES) -> dict:
    seed = check(job, registry)
    view = subject_of(folder, job)
    hashes = {JOB: hashlib.sha256(read_bytes(folder / JOB)).hexdigest(), **view.hashes}
    for name in ("tables", "figures"):
        (folder / name).mkdir(exist_ok=True)
    items, tables, figures, wall = {}, [], [], {}
    failures, missing = [], {"figures": [], "tables": []}
    for name in job["analyses"]:
        analysis = registry[name]
        started = time.monotonic()
        try:
            parameters = job.get("parameters", {}).get(name, {})
            parameters = parameters | {"ruin_level": job.get("ruin_level")}
            output = analysis.compute(
                view, Seeded(job["seed"], draws(seed, name)), parameters
            )
        except InputRefused:
            raise
        except Exception as error:
            if isinstance(error, MemoryError):
                log.warning("analysis %s exceeded its memory limit", name)
                error = over_its_memory(job)
            else:
                log.exception("analysis %s failed", name)
            items |= {key: failed(error) for key in analysis.items}
            failures.append(name)
            missing["figures"] += analysis.figures
            missing["tables"] += analysis.tables
        else:
            items |= output.items
            for table, rows in output.tables.items():
                write_table(folder / "tables" / f"{table}.parquet", rows)
                tables.append(table)
            for figure, drawn in output.figures.items():
                write_figure(folder / "figures" / f"{figure}.json", drawn)
                figures.append(figure)
        wall[name] = round(time.monotonic() - started, 3)
    report = {
        "status": "partial" if failures else "complete",
        "scope": scope_of(job, view),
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
    resource.setrlimit(resource.RLIMIT_CPU, (cpu, cpu + 1))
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
    except MemoryError:
        os._exit(MEMORY_EXCEEDED)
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
