from dataclasses import dataclass
from pathlib import Path

from ssp_worker import jobs
from ssp_worker.analyses import (
    COMPARE_KINDS,
    READS_ENTRY_IV,
    READS_EQUITY,
    READS_EVENT_LOG,
    READS_FILLS,
    RUN_KINDS,
    SWEEP_KINDS,
    WALK_FORWARD_KINDS,
)

OPEN_FILES = 256
FILE_SIZE_BYTES = 2 * 2**30
WALK_FORWARD = "walk_forward"


@dataclass(frozen=True)
class Limits:
    cpu_seconds: int = 30
    memory_mib: int = 1536
    wall_seconds: int = 60

    def for_child(self) -> dict:
        return {
            "cpu_seconds": self.cpu_seconds,
            "memory_mib": self.memory_mib,
            "open_files": OPEN_FILES,
            "file_size_bytes": FILE_SIZE_BYTES,
        }


def analyses_of(row: dict, sweep: dict | None) -> list[str]:
    kinds = RUN_KINDS
    if row.get("subject_kind") == "compare":
        kinds = COMPARE_KINDS
    if sweep is not None:
        kinds = WALK_FORWARD_KINDS if sweep["kind"] == WALK_FORWARD else SWEEP_KINDS
    return list(kinds.get(row["kind"], (row["kind"],)))


def job_record(
    claimed: jobs.Claimed,
    row: dict,
    folder: Path,
    limits: Limits,
    market: dict | None,
    ruin_level: float | dict | None,
    sweep: dict | None = None,
    compare: dict | None = None,
    inputs: dict | None = None,
    events: dict | None = None,
) -> dict:
    scope = {"subject_kind": row["subject_kind"]}
    analyses = analyses_of(row, sweep)
    read = {
        "equity": READS_EQUITY,
        "entry_iv": READS_ENTRY_IV,
        "fills": READS_FILLS,
        "event_log": READS_EVENT_LOG,
        "run_kept": READS_ENTRY_IV,
    }
    inputs = {
        key: path
        for key, path in (inputs or {}).items()
        if set(read[key]) & set(analyses)
    }
    if row["subject_kind"] == "run":
        view = row["adjustment_id"]
        scope["run_id"] = str(row["subject_ids"][0])
        scope["view"] = "base" if view is None else str(view)
    else:
        scope["subject_ids"] = [str(subject) for subject in row["subject_ids"]]
    found = {
        "analysis_id": str(row["id"]),
        "job_id": str(claimed.id),
        "kind": row["kind"],
        "scope": scope,
        "folder": str(folder),
        "analyses": analyses,
        "parameters": row["parameters"],
        "seed": row["seed"],
        "market": market,
        "ruin_level": ruin_level,
        "limits": limits.for_child(),
    }
    extra = {"sweep": sweep, "compare": compare, "events": events} | inputs
    return found | {key: value for key, value in extra.items() if value is not None}
