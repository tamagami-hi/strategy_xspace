import hashlib
import json
from dataclasses import dataclass, field
from datetime import date
from pathlib import Path

import pyarrow as pa
import pyarrow.parquet as pq

SSP_SCHEMA = 2
MARKET_SCHEMA = 1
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
    ("key", pa.string()),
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
    minutes_iv: str | None = None
    time_by: str | None = None
    calendar_days: frozenset[date] = frozenset()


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
class EventDays:
    kinds: dict
    spans: tuple
    by_underlying: dict = field(default_factory=dict)

    def kinds_on(
        self, day: date, underlyings: frozenset | None
    ) -> tuple[str, ...] | None:
        own = self.by_underlying.get(day, {})
        if underlyings is None and own:
            return None
        found = set(self.kinds.get(day, ()))
        for name in underlyings or ():
            found.update(own.get(name, ()))
        if found:
            return tuple(sorted(found))
        if any(first <= day <= last for first, last in self.spans):
            return ()
        return None


@dataclass(frozen=True)
class RunKept:
    trial: bool
    candles: bool
    iv: str | None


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
    equity: pa.Table | None = None
    closed: frozenset | None = None
    hours: tuple | None = None
    metrics: dict | None = None
    events: EventDays | None = None
    entry_iv: pa.Table | None = None
    fills: pa.Table | None = None
    event_log: pa.Table | None = None
    session_dte: dict | None = None
    fill_ticks: dict | None = None
    held_on: pa.Table | None = None
    run_kept: RunKept | None = None
    left_out: str | None = None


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


def refuse_version(path: Path, found: str | None, schema: int = SSP_SCHEMA) -> None:
    if found is None:
        raise InputRefused(f"{path} carries no {SCHEMA_KEY}")
    raise InputRefused(f"{path} is {SCHEMA_KEY} {found}; this worker reads {schema}")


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


def parse_table(path: Path, data: bytes, columns, schema: int = SSP_SCHEMA) -> pa.Table:
    try:
        file = pq.ParquetFile(pa.BufferReader(data))
    except pa.ArrowException as error:
        raise InputRefused(f"{path} is not Parquet: {error}") from None
    found = (file.metadata.metadata or {}).get(SCHEMA_KEY.encode())
    if found != str(schema).encode():
        refuse_version(
            path, None if found is None else found.decode(errors="replace"), schema
        )
    fields = file.schema_arrow
    if [(field.name, field.type) for field in fields] != list(columns):
        names = ", ".join(field.name for field in fields)
        raise InputRefused(f"{path}'s columns are not {SCHEMA_KEY} {schema}'s: {names}")
    return file.read(use_threads=False)


def read_market(market: dict) -> tuple[str, Path]:
    name, path = market.get("name"), market.get("path")
    if not (isinstance(name, str) and isinstance(path, str)):
        raise InputRefused(f"job.json's market names no table: {market}")
    return name, Path(path)


def read_hashed(path: Path, hashes: dict, key: str) -> bytes:
    data = read_bytes(path)
    hashes[key] = hashlib.sha256(data).hexdigest()
    return data


def checked_record(path: Path, data: bytes) -> dict:
    record = parse_json(path, data)
    if sorted(record) != sorted(VIEW_RECORD):
        names = ", ".join(sorted(set(record) ^ set(VIEW_RECORD)))
        raise InputRefused(f"{path} differs from {SCHEMA_KEY} {SSP_SCHEMA} in: {names}")
    return record


def read_view(folder: Path, market: dict | None = None) -> View:
    hashes = {}

    def read(name: str) -> tuple[Path, bytes]:
        return folder / name, read_hashed(folder / name, hashes, name)

    record = checked_record(*read("view/view.json"))
    daily = parse_table(*read("view/daily.parquet"), VIEW_DAILY)
    trades = parse_table(*read("view/trades.parquet"), VIEW_TRADES)
    if market is None:
        return View(record, daily, trades, hashes)
    if not isinstance(market, dict):
        raise InputRefused(f"job.json's market names no table: {market}")
    name, path = read_market(market)
    data = read_hashed(path, hashes, f"market/daily/{name}.parquet")
    return View(
        record,
        daily,
        trades,
        hashes,
        parse_table(path, data, MARKET, MARKET_SCHEMA),
        name,
    )
