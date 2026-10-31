import hashlib
import importlib.metadata
import logging
import platform
import sys
import time
from pathlib import Path

import numpy as np

from ssp_worker.analyses import ANALYSES, Seeded
from ssp_worker.inputs import (
    INPUT_REFUSED,
    InputRefused,
    View,
    read_bytes,
    read_json,
    read_view,
)
from ssp_worker.report import failed, write_figure, write_json, write_table

JOB = "job.json"
log = logging.getLogger("ssp_worker.child")


def check(job: dict, registry: dict) -> int:
    kind = job.get("scope", {}).get("subject_kind")
    if kind != "run":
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


def scope_of(job: dict, view: View) -> dict:
    scope = job["scope"]
    record = view.record
    return {
        "subject_kind": scope["subject_kind"],
        "run_id": scope["run_id"],
        "view": scope["view"],
        "days_kept": record["kept_days"],
        "days_removed": record["removed_days"],
        "days_gap": record["gap_days"],
    }


def run(folder: Path, job: dict, registry=ANALYSES) -> dict:
    seed = check(job, registry)
    view = read_view(folder)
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
            output = analysis.compute(
                view, Seeded(job["seed"], draws(seed, name)), parameters
            )
        except (MemoryError, InputRefused):
            raise
        except Exception as error:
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


def main(argv: list[str]) -> int:
    logging.basicConfig(stream=sys.stderr, level=logging.INFO, format="%(message)s")
    folder = Path(argv[0])
    try:
        run(folder, read_json(folder / JOB))
    except InputRefused as refused:
        print(f"input refused: {refused}", file=sys.stderr)
        return INPUT_REFUSED
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
