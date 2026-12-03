import json
from pathlib import Path

import pyarrow as pa

from ssp_worker.inputs import (
    FIGURE_KEYS,
    PATHS,
    PBO,
    SUMMARY,
    VALIDATION,
    VIEW_DAILY,
    InputRefused,
    Stored,
    SweepView,
    Trial,
    Validation,
    checked_record,
    parse_json,
    parse_table,
    read_hashed,
    read_table,
)


def parsed(text: str, run_id: str, name: str) -> dict:
    try:
        found = json.loads(text)
    except ValueError as error:
        raise InputRefused(f"summary.parquet: {run_id}'s {name}: {error}") from None
    return found or {}


def trial_of(row: dict, paths: dict, hashes: dict) -> Trial:
    run_id = row["run_id"]
    if run_id not in paths:
        raise InputRefused(f"job.json lists no series for the trial {run_id}")
    path, view = Path(paths[run_id]["daily"]), Path(paths[run_id]["view"])
    data = read_hashed(path, hashes, f"trials/{run_id}/daily.parquet")
    written = read_hashed(view, hashes, f"trials/{run_id}/view.json")
    return Trial(
        run_id=run_id,
        index=row["trial_index"],
        is_oos=row["is_oos"],
        window=row["window_index"],
        parameters=parsed(row["parameters"], run_id, "parameters"),
        metrics=parsed(row["metrics"], run_id, "metrics"),
        daily=parse_table(path, data, VIEW_DAILY),
        record=checked_record(view, written),
    )


def checked_figure(path: Path, scope: dict, stored: Stored) -> None:
    figure = scope.get(stored.figure)
    if not isinstance(figure, dict) or not FIGURE_KEYS <= set(figure):
        raise InputRefused(f"{path}: a scope has no {stored.figure} figure")
    value = figure["value"]
    if figure["unknown"] is None and not (
        isinstance(value, dict) and stored.value_keys <= set(value)
    ):
        raise InputRefused(
            f"{path}: a scope's {stored.figure} has neither its figure nor a reason"
        )


def checked_scope(path: Path, scope) -> dict:
    if not isinstance(scope, dict):
        raise InputRefused(f"{path}: a scope is not an object")
    window = scope.get("window")
    if window is not None and type(window) is not int:
        raise InputRefused(f"{path}: a scope's window is {window!r}")
    checked_figure(path, scope, PBO)
    if PATHS.figure in scope:
        checked_figure(path, scope, PATHS)
    return scope


def stored_file(stored: Stored, window: int | None) -> str:
    end = "" if window is None else f".{window}"
    return f"{stored.stem}{end}.parquet"


def is_known(scope: dict, stored: Stored) -> bool:
    figure = scope.get(stored.figure)
    return figure is not None and figure["unknown"] is None


def read_validation(folder: Path, hashes: dict) -> Validation | None:
    view = folder / "view"
    path = view / VALIDATION
    if not path.is_file():
        return None
    record = parse_json(path, read_hashed(path, hashes, f"view/{VALIDATION}"))
    scopes = record.get("scopes")
    if not isinstance(scopes, list):
        raise InputRefused(f"{path} lists no scopes")
    checked = tuple(checked_scope(path, scope) for scope in scopes)
    drawn = [
        stored_file(stored, scope.get("window"))
        for scope in checked
        for stored in (PBO, PATHS)
        if is_known(scope, stored)
    ]
    for name in drawn:
        read_hashed(view / name, hashes, f"view/{name}")
    return Validation(view, record.get("sharpe_basis"), checked)


def read_stored(validation: Validation, scope: dict, stored: Stored) -> pa.Table:
    path = validation.view / stored_file(stored, scope.get("window"))
    table = read_table(path, stored.columns)
    expected = scope[stored.figure]["value"][stored.rows]
    if table.num_rows != expected:
        raise InputRefused(
            f"{path} holds {table.num_rows} {stored.rows}, not {expected}"
        )
    return table


def read_sweep(folder: Path, sweep: dict | None) -> SweepView:
    if not isinstance(sweep, dict) or not isinstance(sweep.get("trials"), list):
        raise InputRefused(f"job.json's sweep names no trials: {sweep}")
    if type(sweep.get("trials_total")) is not int:
        raise InputRefused(f"job.json's sweep has no trials_total: {sweep}")
    path = folder / "view" / "summary.parquet"
    hashes: dict = {}
    data = read_hashed(path, hashes, "view/summary.parquet")
    rows = parse_table(path, data, SUMMARY).to_pylist()
    paths = {trial["run_id"]: trial for trial in sweep["trials"]}
    trials = tuple(trial_of(row, paths, hashes) for row in rows)
    total = sweep["trials_total"]
    validation = read_validation(folder, hashes)
    return SweepView(
        sweep["kind"],
        sweep["objective"],
        trials,
        hashes,
        total,
        validation,
        sweep.get("embargo_sessions"),
    )
