from dataclasses import dataclass
from pathlib import Path

from ssp_worker.inputs import (
    VIEW_DAILY,
    InputRefused,
    Trial,
    checked_record,
    parse_table,
    read_hashed,
)

COMPARED_RUNS = 2


@dataclass(frozen=True)
class CompareView:
    runs: tuple[Trial, ...]
    hashes: dict


def read_compare(compare: dict | None) -> CompareView:
    runs = compare.get("runs") if isinstance(compare, dict) else None
    if not isinstance(runs, list) or len(runs) != COMPARED_RUNS:
        raise InputRefused(f"job.json's compare names no two runs: {compare}")
    hashes: dict = {}
    found = []
    for index, run in enumerate(runs):
        run_id, path, view = run["run_id"], Path(run["daily"]), Path(run["view"])
        data = read_hashed(path, hashes, f"runs/{run_id}/daily.parquet")
        written = read_hashed(view, hashes, f"runs/{run_id}/view.json")
        found.append(
            Trial(
                run_id=run_id,
                index=index,
                is_oos=None,
                window=None,
                parameters={},
                metrics={},
                daily=parse_table(path, data, VIEW_DAILY),
                record=checked_record(view, written),
            )
        )
    return CompareView(tuple(found), hashes)
