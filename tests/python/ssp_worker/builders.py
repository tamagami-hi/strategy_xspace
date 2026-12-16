import base64
import json
from dataclasses import replace
from datetime import date, timedelta
from pathlib import Path

import numpy as np
import pyarrow as pa
import pyarrow.parquet as pq

from ssp_worker.entry_iv_inputs import ENTRY_IV
from ssp_worker.event_log_inputs import EVENT_LOG
from ssp_worker.fills_inputs import FILLS
from ssp_worker.inputs import (
    MARKET,
    SUMMARY,
    VIEW_DAILY,
    VIEW_TRADES,
    Smile,
    SweepView,
    Trial,
    View,
)
from ssp_worker.smile_inputs import SMILE_ROWS

START = date(2026, 1, 5)
SERIES = Path(__file__).resolve().parents[1] / "fixtures" / "series" / "series.json"
NANO = 10**9


def session_dates(count, start=START):
    days, current = [], start
    while len(days) < count:
        if current.weekday() < 5:
            days.append(current)
        current += timedelta(days=1)
    return days


def table_of(rows, columns):
    schema = pa.schema(list(columns))
    return pa.table(
        {name: [row.get(name) for row in rows] for name, _ in columns}, schema=schema
    )


def day_row(when, net=0, **changed):
    traded = net != 0
    row = {
        "date": when,
        "status": "traded" if traded else "no_trade",
        "trades": 1 if traded else 0,
        "gross_pnl": net,
        "spread_slippage": 0,
        "charges": 0,
        "net_pnl": net,
        "dte_nearest": 1,
        "weekday": when.strftime("%a").lower(),
        "regime_labels": [],
        "gaps": 0,
        "data_source": "archive",
        "kept": True,
    }
    return row | changed


def trade_row(when, net, trade_id=1, **changed):
    ts = int(when.strftime("%s")) * 1000
    row = {
        "trade_id": trade_id,
        "leg": 1,
        "key": f"OPT:NFO:NIFTY:{when:%Y-%m-%d}:2400000:CE",
        "underlying": "NIFTY",
        "option_type": "CE",
        "strike": 2_400_000,
        "expiry": when,
        "dte": 1,
        "entry_ts": ts,
        "exit_ts": ts + 3_600_000,
        "entry_date": when,
        "weekday": when.isoweekday(),
        "side": -1,
        "quantity": 65,
        "entry_price": 10_000,
        "exit_price": 9_000,
        "gross_pnl": int(net),
        "spread_slippage": 0,
        "charges": 0,
        "net_pnl": int(net * NANO),
        "mae": -1_000,
        "mfe": 1_000,
        "holding_seconds": 3600,
        "exit_reason": "time",
        "re_entry_count": 0,
        "entry_fill_id": 1,
        "exit_fill_id": 2,
    }
    return row | changed


def record_of(capital=None, rates=(), sessions=250.0):
    return {
        "settings": {},
        "capital_paise": capital,
        "risk_free_rates": list(rates),
        "sessions_per_year": sessions,
        "kept_days": 0,
        "removed_days": {},
        "gap_days": 0,
        "strategy": {},
        "ssp_core_version": "0.1.0",
    }


def market_row(when, close, **changed):
    return {"date": when, "spot_close": close, "spot_open": close} | changed


def view_of(rows, trades=(), market=None, name="NIFTY", **record):
    table = None if market is None else table_of(market, MARKET)
    return View(
        record_of(**record),
        table_of(rows, VIEW_DAILY),
        table_of(trades, VIEW_TRADES),
        {},
        table,
        name if table is not None else None,
    )


def with_entry_ivs(view, entries):
    rows = [
        {"fill_id": place + 1, "ts": ts, "atm_iv": iv}
        for place, (_, ts, iv) in enumerate(entries)
    ]
    return replace(view, entry_iv=table_of(rows, ENTRY_IV))


def with_fills(view, lots=1):
    trades = [
        row | {"entry_fill_id": place + 1}
        for place, row in enumerate(view.trades.to_pylist())
    ]
    rows = [
        {"fill_id": row["entry_fill_id"], "date": row["entry_date"], "lots": lots}
        for row in trades
    ]
    view = replace(view, trades=table_of(trades, VIEW_TRADES))
    return replace(view, fills=table_of(rows, FILLS))


def with_event_log(view, events):
    rows = [
        {"leg": None, "key": None} | event | {"detail": json.dumps(event["detail"])}
        for event in events
    ]
    return replace(view, event_log=table_of(rows, EVENT_LOG))


def with_smile_entries(view, entries):
    rows = [
        {"date": day, "moment": "entry", "ts": ts, "iv_atm": iv}
        for day, ts, iv in entries
    ]
    return replace(view, smile=Smile(table_of(rows, SMILE_ROWS), {"view": "base"}))


def every_entry_at(view, iv):
    trades = view.trades.to_pylist()
    return with_entry_ivs(
        view, [(row["entry_date"], row["entry_ts"], iv) for row in trades]
    )


def fixed_series():
    return json.loads(SERIES.read_text())


def fixed_market():
    rows = fixed_series()["market"]
    return [row | {"date": date.fromisoformat(row["date"])} for row in rows]


def gap_row(when):
    unknown = {"gross_pnl": None, "charges": None, "net_pnl": None, "trades": 0}
    return day_row(when, None, status="no_data", **unknown)


def gap_days(held_from, start):
    days, current = [], held_from
    while current is not None and current < start:
        if current.weekday() < 5:
            days.append(current)
        current += timedelta(days=1)
    return days


def daily_view(nets, trades=None, market=None, start=START, held_from=None, **record):
    dates = session_dates(len(nets), start)
    rows = [gap_row(when) for when in gap_days(held_from, start)]
    rows += [day_row(when, net) for when, net in zip(dates, nets)]
    if trades is None:
        trades = [
            trade_row(when, net, trade_id=index + 1)
            for index, (when, net) in enumerate(zip(dates, nets))
            if net != 0
        ]
    return view_of(rows, trades, market, **record)


TRIAL_CAPITAL = 100_000_000


def trial_daily(nets, start=START):
    dates = session_dates(len(nets), start)
    return table_of([day_row(when, net) for when, net in zip(dates, nets)], VIEW_DAILY)


def scored(objective, value):
    return {objective: {"value": value, "n": 1, "unit": "paise"}}


def trial_of(index, nets, parameters=None, score=None, objective="net_pnl", **place):
    return Trial(
        run_id=f"run-{index}",
        index=index,
        is_oos=place.get("is_oos"),
        window=place.get("window"),
        parameters=parameters or {},
        metrics=scored(objective, sum(nets) if score is None else score),
        daily=trial_daily(nets, place.get("start", START)),
        record=place.get("record", record_of(capital=TRIAL_CAPITAL)),
    )


def sweep_of(trials, kind="grid", objective="net_pnl", total=None):
    count = len(trials) if total is None else total
    return SweepView(kind, objective, tuple(trials), {}, count)


def marked(table):
    return table.replace_schema_metadata({"ssp_schema": "2"})


def write_sweep(folder, trials, root, kind="grid", objective="net_pnl"):
    (folder / "view").mkdir(parents=True)
    rows, listed = [], []
    for trial in trials:
        path = root / trial.run_id / "daily.parquet"
        path.parent.mkdir(parents=True)
        pq.write_table(marked(trial.daily), path)
        view = path.with_name("view.json")
        view.write_text(json.dumps(trial.record | {"ssp_schema": 2}))
        listed.append({"run_id": trial.run_id, "daily": str(path), "view": str(view)})
        rows.append(
            {
                "run_id": trial.run_id,
                "trial_index": trial.index,
                "is_oos": trial.is_oos,
                "window_index": trial.window,
                "parameters": json.dumps(trial.parameters),
                "metrics": json.dumps(trial.metrics),
            }
        )
    pq.write_table(marked(table_of(rows, SUMMARY)), folder / "view" / "summary.parquet")
    return {
        "kind": kind,
        "objective": objective,
        "trials_total": len(listed),
        "trials": listed,
    }


def known_pbo(pbo, groups, combinations, trials=5):
    found = {"pbo": pbo, "threshold": 0.05, "groups": groups}
    return {
        "trials_total": trials,
        "trials_left_out": 0,
        "value": found | {"combinations": combinations},
        "unknown": None,
    }


def known_paths(median, groups, paths, spread=0.25, below_zero=0.3, trials=5):
    found = {"paths": paths, "groups": groups, "median": median}
    return {
        "trials_total": trials,
        "trials_left_out": 0,
        "value": found | {"spread": spread, "below_zero": below_zero},
        "unknown": None,
    }


def unknown_figure(reason, trials=5, left_out=0):
    return {
        "trials_total": trials,
        "trials_left_out": left_out,
        "value": None,
        "unknown": reason,
    }


def write_validation(folder, scopes, paths=None, carries=None):
    claim = {} if carries is None else {"carries_positions": carries}
    written = [
        {"window": window, "pbo": pbo}
        | claim
        | ({"cpcv_paths": paths[window]} if window in (paths or {}) else {})
        for window, pbo in scopes
    ]
    record = {
        "sharpe_basis": "pnl_no_risk_free_deduction",
        "objective": "net_pnl",
        "scopes": written,
        "ssp_schema": 2,
    }
    (folder / "view" / "validation.json").write_text(json.dumps(record))


def write_cscv(folder, rows, window=None):
    fields = [
        pa.field(name, pa.float64(), nullable=False)
        for name in ("in_sample", "out_of_sample", "logit")
    ]
    columns = [pa.array(column, pa.float64()) for column in zip(*rows)]
    empty = [pa.array([], pa.float64()) for _ in fields]
    table = pa.Table.from_arrays(columns or empty, schema=pa.schema(fields))
    name = "cscv.parquet" if window is None else f"cscv.{window}.parquet"
    pq.write_table(marked(table), folder / "view" / name)


def write_paths(folder, sharpes, window=None):
    fields = [
        pa.field("path", pa.int32(), nullable=False),
        pa.field("sharpe", pa.float64(), nullable=False),
    ]
    columns = [
        pa.array(range(len(sharpes)), pa.int32()),
        pa.array(sharpes, pa.float64()),
    ]
    table = pa.Table.from_arrays(columns, schema=pa.schema(fields))
    name = "cpcv.parquet" if window is None else f"cpcv.{window}.parquet"
    pq.write_table(marked(table), folder / "view" / name)


def typed_values(array):
    assert array["dtype"] == "f8", array
    return np.frombuffer(base64.b64decode(array["bdata"]), "<f8").tolist()


def write_view(folder, view):
    (folder / "view").mkdir(parents=True)
    marked = {"ssp_schema": "2"}
    for name, table in (("daily", view.daily), ("trades", view.trades)):
        pq.write_table(
            table.replace_schema_metadata(marked), folder / "view" / f"{name}.parquet"
        )
    record = view.record | {"ssp_schema": 2}
    (folder / "view" / "view.json").write_text(json.dumps(record))


def write_market(path, rows):
    path.parent.mkdir(parents=True, exist_ok=True)
    table = table_of(rows, MARKET).replace_schema_metadata({"ssp_schema": "1"})
    pq.write_table(table, path)
