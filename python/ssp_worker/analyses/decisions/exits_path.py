from dataclasses import dataclass

import numpy as np
import plotly.graph_objects as go
import pyarrow as pa

from ssp_worker.analyses.decisions.held import Book, Held
from ssp_worker.figures.diagnostics import plain_layout
from ssp_worker.figures.fan import band
from ssp_worker.inputs import View
from ssp_worker.mean_interval import LEVEL, day_interval
from ssp_worker.report import item
from ssp_worker.series import rupees

MINUTE_MS = 60_000
PATH_METHOD = (
    "mean open P&L minute by minute from the entry of the positions still open at "
    "that minute, so a late minute shows only the positions that lasted, read from "
    "the run's equity.parquet: each position's equity less the realised P&L at "
    "its entry second, the last row of each minute before its exit, with a "
    f"Student-t {LEVEL:.0%} interval clustered by entry day; a per-side "
    "strategy's sides that open at one second are one path, their P&L summed, "
    "to the last side's exit"
)
AS_EXECUTED = (
    "gross and as executed: before charges and before the view's slippage "
    "percentage; a minute with no row of the curve is left out, never carried"
)
NO_EQUITY = (
    "the job lists no equity.parquet: a sweep's or walk-forward's trial keeps no "
    "equity curve"
)
NO_PATH = "no position's minute path could be read on its own"
NO_EXIT = "exit unknown"
BESIDE = "open beside another position"
NO_ENTRY_ROW = "no row of the curve at its entry second"
COLUMNS = (
    ("minute", pa.int64()),
    ("positions", pa.int64()),
    ("days", pa.int64()),
    ("mean_open_pnl", pa.float64()),
    ("low", pa.float64()),
    ("high", pa.float64()),
)


@dataclass(frozen=True)
class Path:
    rows: tuple[Held, ...]

    @property
    def entry_ts(self) -> int:
        return self.rows[0].entry_ts

    @property
    def exit_ts(self) -> int | None:
        exits = [row.exit_ts for row in self.rows]
        return None if None in exits else max(exits)


def together(held: tuple[Held, ...]) -> list[Path]:
    opened: dict[int, list[Held]] = {}
    for row in held:
        opened.setdefault(row.entry_ts, []).append(row)
    found = []
    for rows in opened.values():
        books = [row.book for row in rows]
        sides = None not in books and len(set(books)) == len(books)
        found.extend([Path(tuple(rows))] if sides else [Path((row,)) for row in rows])
    return found


def alone(found: list[Path]) -> list[str | None]:
    reasons = []
    for path in found:
        if path.exit_ts is None:
            reasons.append(NO_EXIT)
            continue
        crossed = any(
            other is not path
            and other.entry_ts < path.exit_ts
            and (other.exit_ts is None or other.exit_ts > path.entry_ts)
            for other in found
        )
        reasons.append(BESIDE if crossed else None)
    return reasons


def minutes_of(path: Path, ts, realised, equity) -> dict[int, float] | None:
    start = int(np.searchsorted(ts, path.entry_ts))
    if start == len(ts) or ts[start] != path.entry_ts:
        return None
    end = int(np.searchsorted(ts, path.exit_ts))
    base = realised[start]
    found = {}
    for place in range(start, end):
        found[int((ts[place] - path.entry_ts) // MINUTE_MS)] = float(
            equity[place] - base
        )
    return found


def paths(book: Book, curve: pa.Table) -> tuple[dict, dict]:
    ts = curve.column("ts").to_numpy()
    realised = curve.column("realised").to_numpy()
    equity = curve.column("equity").to_numpy()
    by_minute, left_out = {}, {}
    found = together(book.held)
    for path, reason in zip(found, alone(found)):
        minutes = None if reason else minutes_of(path, ts, realised, equity)
        if minutes is None:
            why = reason or NO_ENTRY_ROW
            left_out[why] = left_out.get(why, 0) + len(path.rows)
            continue
        for minute, value in minutes.items():
            by_minute.setdefault(minute, []).append((value, path.rows[0].entry_date))
    return by_minute, dict(sorted(left_out.items()))


def path_rows(by_minute: dict) -> list[dict]:
    rows = []
    for minute in sorted(by_minute):
        values = [value for value, _ in by_minute[minute]]
        days = [day for _, day in by_minute[minute]]
        mean, low, high = day_interval(values, days)
        rows.append(
            {
                "minute": minute,
                "positions": len(values),
                "days": len(set(days)),
                "mean_open_pnl": mean,
                "low": low,
                "high": high,
            }
        )
    return rows


def path_figure(rows: list[dict]) -> go.Figure | None:
    if not rows:
        return None
    minutes = [row["minute"] for row in rows]
    banded = [row for row in rows if row["low"] is not None]
    traces = []
    if banded:
        traces.append(
            band(
                [row["minute"] for row in banded],
                np.array([rupees(row["low"]) for row in banded]),
                np.array([rupees(row["high"]) for row in banded]),
                0.2,
                f"{LEVEL:.0%} interval",
            )
        )
    traces.append(
        go.Scatter(
            x=minutes,
            y=[rupees(row["mean_open_pnl"]) for row in rows],
            mode="lines",
            name="mean open P&L",
            text=[f"{row['positions']} still open, {row['days']} days" for row in rows],
        )
    )
    layout = plain_layout(
        "Mean open P&L by minute from the entry, of the positions still open",
        "minutes from the entry",
        "₹ gross, mean of those still open",
    )
    return go.Figure(traces, layout=layout)


def path_parts(view: View, book: Book) -> tuple[dict, pa.Table, go.Figure | None]:
    n = len(book.held)
    schema = pa.schema(list(COLUMNS))
    if view.equity is None:
        found = item(None, n, "positions", PATH_METHOD, {"reason": NO_EQUITY})
        return found, pa.Table.from_pylist([], schema=schema), None
    by_minute, left_out = paths(book, view.equity)
    read = n - sum(left_out.values())
    params = {"counted": book.counted, "left_out": left_out, "reading": AS_EXECUTED}
    if not read:
        params |= {"reason": NO_PATH}
    rows = path_rows(by_minute)
    found = item(read or None, n, "positions", PATH_METHOD, params)
    return found, pa.Table.from_pylist(rows, schema=schema), path_figure(rows)
