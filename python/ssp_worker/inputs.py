import hashlib
import json
from dataclasses import dataclass
from pathlib import Path

import pyarrow as pa
import pyarrow.parquet as pq

SSP_SCHEMA = 1
SCHEMA_KEY = "ssp_schema"
MEMORY_EXCEEDED = 3
INPUT_REFUSED = 4
NANO = pa.decimal128(38, 0)
LABELS = pa.map_(pa.string(), pa.field("value", pa.string(), nullable=False))

DAILY = (
    ("date", pa.date32()),
    ("status", pa.string()),
    ("trades", pa.int32()),
    ("gross_pnl", pa.int64()),
    ("spread_slippage", pa.int64()),
    ("charges", pa.int64()),
    ("net_pnl", pa.int64()),
    ("max_open_profit", pa.int64()),
    ("max_open_loss", pa.int64()),
    ("max_profit_ts", pa.int64()),
    ("max_loss_ts", pa.int64()),
    ("dte_nearest", pa.int16()),
    ("weekday", pa.string()),
    ("first_entry_ts", pa.int64()),
    ("vix_open", pa.int64()),
    ("vix_entry", pa.int64()),
    ("vix_close", pa.int64()),
    ("regime_labels", LABELS),
    ("spot_open", pa.int64()),
    ("spot_close", pa.int64()),
    ("gaps", pa.int32()),
    ("data_source", pa.string()),
)
VIEW_DAILY = DAILY + (
    ("kept", pa.bool_()),
    ("removed_by", pa.string()),
    ("pct_slippage", pa.int64()),
)
TRADES = (
    ("trade_id", pa.uint32()),
    ("leg", pa.uint16()),
    ("security_id", pa.uint32()),
    ("underlying", pa.string()),
    ("option_type", pa.string()),
    ("strike", pa.int64()),
    ("expiry", pa.date32()),
    ("dte", pa.int16()),
    ("entry_ts", pa.int64()),
    ("exit_ts", pa.int64()),
    ("entry_date", pa.date32()),
    ("weekday", pa.int8()),
    ("side", pa.int8()),
    ("quantity", pa.int64()),
    ("entry_price", pa.int64()),
    ("exit_price", pa.int64()),
    ("gross_pnl", pa.int64()),
    ("spread_slippage", pa.int64()),
    ("charges", NANO),
    ("net_pnl", NANO),
    ("mae", pa.int64()),
    ("mfe", pa.int64()),
    ("holding_seconds", pa.int32()),
    ("exit_reason", pa.string()),
    ("re_entry_count", pa.int16()),
    ("entry_fill_id", pa.uint32()),
    ("exit_fill_id", pa.uint32()),
    ("vix_entry", pa.int64()),
)
VIEW_TRADES = TRADES + (("pct_slippage", NANO),)
MARKET = (
    ("date", pa.date32()),
    ("spot_open", pa.int64()),
    ("spot_close", pa.int64()),
    ("vix_open", pa.int64()),
    ("vix_close", pa.int64()),
    ("realised_var_1s", pa.float64()),
    ("atm_iv_open", pa.float64()),
    ("atm_iv_close", pa.float64()),
)
SUMMARY = (
    ("run_id", pa.string()),
    ("trial_index", pa.int32()),
    ("is_oos", pa.bool_()),
    ("window_index", pa.int32()),
    ("parameters", pa.string()),
    ("metrics", pa.string()),
)
CSCV = (
    ("in_sample", pa.float64()),
    ("out_of_sample", pa.float64()),
    ("logit", pa.float64()),
)
CPCV = (
    ("path", pa.int32()),
    ("sharpe", pa.float64()),
)
VALIDATION = "validation.json"
FIGURE_KEYS = {"trials_total", "trials_left_out", "value", "unknown"}
VIEW_RECORD = (
    "settings",
    "capital_paise",
    "risk_free_rates",
    "sessions_per_year",
    "kept_days",
    "removed_days",
    "gap_days",
    "strategy",
    "ssp_core_version",
)


class InputRefused(Exception):
    pass


@dataclass(frozen=True)
class Attribution:
    days: pa.Table
    book: pa.Table
    record: dict


@dataclass(frozen=True)
class Smile:
    rows: pa.Table
    record: dict


@dataclass(frozen=True)
class Margin:
    rows: pa.Table
    record: dict
    stored: dict | None = None


@dataclass(frozen=True)
class View:
    record: dict
    daily: pa.Table
    trades: pa.Table
    hashes: dict
    market: pa.Table | None = None
    underlying: str | None = None
    attribution: Attribution | None = None
    smile: Smile | None = None
    margin: Margin | None = None
    positions: pa.Table | None = None
    closed: frozenset | None = None


@dataclass(frozen=True)
class Trial:
    run_id: str
    index: int
    is_oos: bool | None
    window: int | None
    parameters: dict
    metrics: dict
    daily: pa.Table
    record: dict


@dataclass(frozen=True)
class Stored:
    figure: str
    stem: str
    columns: tuple
    value_keys: frozenset
    rows: str


PBO = Stored(
    "pbo",
    "cscv",
    CSCV,
    frozenset({"pbo", "threshold", "groups", "combinations"}),
    "combinations",
)
PATHS = Stored(
    "cpcv_paths",
    "cpcv",
    CPCV,
    frozenset({"paths", "groups", "median", "spread", "below_zero"}),
    "paths",
)


@dataclass(frozen=True)
class Validation:
    view: Path
    sharpe_basis: str
    scopes: tuple[dict, ...]


@dataclass(frozen=True)
class SweepView:
    kind: str
    objective: str
    trials: tuple[Trial, ...]
    hashes: dict
    trials_total: int
    validation: Validation | None = None
    embargo: int | None = None


def read_bytes(path: Path) -> bytes:
    try:
        with open(path, "rb") as file:
            return file.read()
    except FileNotFoundError:
        raise InputRefused(f"{path} is missing") from None


def refuse_version(path: Path, found: str | None) -> None:
    if found is None:
        raise InputRefused(f"{path} carries no {SCHEMA_KEY}")
    raise InputRefused(
        f"{path} is {SCHEMA_KEY} {found}; this worker reads {SSP_SCHEMA}"
    )


def read_json(path: Path) -> dict:
    return parse_json(path, read_bytes(path))


def parse_json(path: Path, data: bytes) -> dict:
    try:
        record = json.loads(data)
    except ValueError as error:
        raise InputRefused(f"{path} is not JSON: {error}") from None
    if not isinstance(record, dict):
        raise InputRefused(f"{path} is not a JSON object")
    found = record.pop(SCHEMA_KEY, None)
    if type(found) is not int or found != SSP_SCHEMA:
        refuse_version(path, None if found is None else json.dumps(found))
    return record


def read_table(path: Path, columns) -> pa.Table:
    return parse_table(path, read_bytes(path), columns)


def parse_table(path: Path, data: bytes, columns) -> pa.Table:
    try:
        file = pq.ParquetFile(pa.BufferReader(data))
    except pa.ArrowException as error:
        raise InputRefused(f"{path} is not Parquet: {error}") from None
    found = (file.metadata.metadata or {}).get(SCHEMA_KEY.encode())
    if found != str(SSP_SCHEMA).encode():
        refuse_version(path, None if found is None else found.decode(errors="replace"))
    schema = file.schema_arrow
    if [(field.name, field.type) for field in schema] != list(columns):
        names = ", ".join(field.name for field in schema)
        raise InputRefused(
            f"{path}'s columns are not {SCHEMA_KEY} {SSP_SCHEMA}'s: {names}"
        )
    return file.read(use_threads=False)


def read_market(market: dict) -> tuple[str, Path, bytes]:
    name, path = market.get("name"), market.get("path")
    if not (isinstance(name, str) and isinstance(path, str)):
        raise InputRefused(f"job.json's market names no table: {market}")
    return name, Path(path), read_bytes(Path(path))


def read_view(folder: Path, market: dict | None = None) -> View:
    hashes = {}

    def read(name: str) -> tuple[Path, bytes]:
        path = folder / name
        data = read_bytes(path)
        hashes[name] = hashlib.sha256(data).hexdigest()
        return path, data

    record = parse_json(*read("view/view.json"))
    if sorted(record) != sorted(VIEW_RECORD):
        names = ", ".join(sorted(set(record) ^ set(VIEW_RECORD)))
        raise InputRefused(
            f"{folder / 'view' / 'view.json'} differs from {SCHEMA_KEY} 1 in: {names}"
        )
    daily = parse_table(*read("view/daily.parquet"), VIEW_DAILY)
    trades = parse_table(*read("view/trades.parquet"), VIEW_TRADES)
    if market is None:
        return View(record, daily, trades, hashes)
    if not isinstance(market, dict):
        raise InputRefused(f"job.json's market names no table: {market}")
    name, path, data = read_market(market)
    hashes[f"market/daily/{name}.parquet"] = hashlib.sha256(data).hexdigest()
    return View(record, daily, trades, hashes, parse_table(path, data, MARKET), name)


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
    data, written = read_bytes(path), read_bytes(view)
    hashes[f"trials/{run_id}/daily.parquet"] = hashlib.sha256(data).hexdigest()
    hashes[f"trials/{run_id}/view.json"] = hashlib.sha256(written).hexdigest()
    return Trial(
        run_id=run_id,
        index=row["trial_index"],
        is_oos=row["is_oos"],
        window=row["window_index"],
        parameters=parsed(row["parameters"], run_id, "parameters"),
        metrics=parsed(row["metrics"], run_id, "metrics"),
        daily=parse_table(path, data, VIEW_DAILY),
        record=parse_json(view, written),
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
    data = read_bytes(path)
    hashes[f"view/{VALIDATION}"] = hashlib.sha256(data).hexdigest()
    record = parse_json(path, data)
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
        hashes[f"view/{name}"] = hashlib.sha256(read_bytes(view / name)).hexdigest()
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
    data = read_bytes(path)
    hashes = {"view/summary.parquet": hashlib.sha256(data).hexdigest()}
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
