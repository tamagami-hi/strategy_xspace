import math

import numpy as np
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.decisions.drawn import drawn
from ssp_worker.analyses.decisions.exits_drawn import histogram, sweep_figure
from ssp_worker.analyses.decisions.held import Book, Held, book_of
from ssp_worker.analyses.decisions.stats import summary
from ssp_worker.inputs import View
from ssp_worker.mean_interval import day_interval
from ssp_worker.report import item

NAME = "exits"
MAE = f"{NAME}.mae_share"
MFE = f"{NAME}.mfe_share"
CAPTURED = f"{NAME}.premium_captured"
PATH = f"{NAME}.mtm_path"
SHARES = f"{NAME}_shares"
STOPS = f"{NAME}_stop_sweep"
TARGETS = f"{NAME}_target_sweep"
STOP_FIGURE = STOPS
TARGET_FIGURE = TARGETS
MAE_FIGURE = f"{NAME}_mae"
CAPTURED_FIGURE = f"{NAME}_premium_captured"
STOP_LEVELS = tuple(level / 100 for level in (*range(10, 201, 10), 250, 300))
TARGET_LEVELS = tuple(level / 100 for level in range(10, 101, 10))
QUANTILES = (0.05, 0.1, 0.25, 0.5, 0.75, 0.9, 0.95)
SHARE_METHOD = "median over the positions of {} as a share of the position's credit"
CAPTURED_METHOD = (
    "mean over the positions of the gross P&L as a share of the credit taken, "
    "Student 95% interval with the positions clustered by entry day"
)
PATH_METHOD = "mean open P&L of the positions, minute by minute from their entry"
NO_PATH = (
    "the view's files hold no position's minute-by-minute open P&L: only its worst "
    "and best (MAE, MFE); the run's equity.parquet sits outside the view, which is "
    "all the worker reads"
)
NO_SWEPT = "no position has both a credit and an MAE"
NO_CREDIT = "no position took a net credit"
SWEEP = (
    "a stop added at k% of the credit fires when the position's 1-second MAE reaches "
    "it and is taken to fill at the level, with the position's own costs; the run's "
    "own exits stay as they were, so nothing after the stop's firing is read"
)
TARGET = (
    "a target added at k% of the credit fires when the position's MFE reaches it, "
    "filled at the level with the position's own costs; which of a stop and a "
    "target comes first is not in the files, so each is swept alone"
)
SWEEP_COLUMNS = (
    ("level", pa.float64()),
    ("stopped", pa.int64()),
    ("positions", pa.int64()),
    ("total_net_pnl", pa.float64()),
    ("mean_net_pnl", pa.float64()),
    ("low", pa.float64()),
    ("high", pa.float64()),
    ("change", pa.float64()),
)
SHARE_COLUMNS = (
    ("quantile", pa.float64()),
    ("mae_share", pa.float64()),
    ("mfe_share", pa.float64()),
    ("captured_share", pa.float64()),
)


def credited(book: Book) -> tuple[list[Held], dict]:
    kept, left_out = [], {}
    for row in book.held:
        why = None
        if math.isnan(row.credit) or row.credit <= 0:
            why = "no net credit"
        elif math.isnan(row.mae):
            why = "no MAE"
        if why is None:
            kept.append(row)
        else:
            left_out[why] = left_out.get(why, 0) + 1
    return kept, dict(sorted(left_out.items()))


def swept(held: list[Held], levels: tuple, worst: bool) -> list[dict]:
    rows = []
    kept = [
        row for row in held if not math.isnan(row.net) and not math.isnan(row.gross)
    ]
    if not worst:
        kept = [row for row in kept if not math.isnan(row.mfe)]
    if not kept:
        return rows
    own = sum(row.net for row in kept)
    for level in levels:
        nets, fired = [], 0
        for row in kept:
            reached = (
                row.mae <= -level * row.credit
                if worst
                else row.mfe >= level * row.credit
            )
            fired += reached
            sign = -1 if worst else 1
            nets.append(sign * level * row.credit - row.costs if reached else row.net)
        found = summary(nets, [row.entry_date for row in kept])
        rows.append(
            {
                "level": level,
                "stopped": int(fired),
                "positions": len(kept),
                "total_net_pnl": found["total_net_pnl"],
                "mean_net_pnl": found["mean_net_pnl"],
                "low": found["low"],
                "high": found["high"],
                "change": found["total_net_pnl"] - own,
            }
        )
    return rows


def shares(held: list[Held]) -> dict:
    return {
        "mae_share": np.array([row.mae / row.credit for row in held]),
        "mfe_share": np.array(
            [row.mfe / row.credit for row in held if not math.isnan(row.mfe)]
        ),
        "captured_share": np.array(
            [row.gross / row.credit for row in held if not math.isnan(row.gross)]
        ),
    }


def captured_days(held: list[Held]) -> list:
    return [row.entry_date for row in held if not math.isnan(row.gross)]


def quantile_rows(found: dict) -> list[dict]:
    def at(values, level):
        return float(np.quantile(values, level)) if len(values) else None

    return [
        {"quantile": level}
        | {name: at(values, level) for name, values in found.items()}
        for level in QUANTILES
    ]


def median_item(values, n: int, what: str, params: dict) -> dict:
    method = SHARE_METHOD.format(what)
    if len(values) == 0:
        return item(None, n, "fraction", method, params | {"reason": NO_SWEPT})
    quartiles = [float(np.quantile(values, level)) for level in (0.25, 0.75)]
    return item(
        float(np.median(values)),
        len(values),
        "fraction",
        method,
        params | {"quartiles": quartiles},
    )


def captured_item(values, days: list, n: int, params: dict) -> dict:
    mean, low, high = day_interval(values, days)
    if mean is None:
        reason = NO_CREDIT if n else NO_SWEPT
        return item(None, n, "fraction", CAPTURED_METHOD, params | {"reason": reason})
    ci = None if low is None else [low, high]
    return item(mean, len(values), "fraction", CAPTURED_METHOD, params, ci)


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    book = book_of(view)
    held, left_out = credited(book)
    found = shares(held)
    params = {"counted": book.counted, "left_out": left_out}
    stops = swept(held, STOP_LEVELS, True)
    targets = swept(held, TARGET_LEVELS, False)
    n = len(book.held)
    figures = {
        STOP_FIGURE: sweep_figure(stops, "A stop at a share of the credit"),
        TARGET_FIGURE: sweep_figure(targets, "A target at a share of the credit"),
        MAE_FIGURE: histogram(
            found["mae_share"], "MAE as a share of the credit", "MAE"
        ),
        CAPTURED_FIGURE: histogram(
            found["captured_share"], "Premium captured", "gross P&L over credit"
        ),
    }
    return Output(
        items={
            MAE: median_item(
                found["mae_share"], n, "the MAE", params | {"sweep": SWEEP}
            ),
            MFE: median_item(
                found["mfe_share"], n, "the MFE", params | {"sweep": TARGET}
            ),
            CAPTURED: captured_item(
                found["captured_share"], captured_days(held), n, params
            ),
            PATH: item(None, n, "paise", PATH_METHOD, {"reason": NO_PATH}),
        },
        tables={
            SHARES: pa.Table.from_pylist(
                quantile_rows(found) if held else [],
                schema=pa.schema(list(SHARE_COLUMNS)),
            ),
            STOPS: pa.Table.from_pylist(stops, schema=pa.schema(list(SWEEP_COLUMNS))),
            TARGETS: pa.Table.from_pylist(
                targets, schema=pa.schema(list(SWEEP_COLUMNS))
            ),
        },
        figures=drawn(figures),
    )


ANALYSIS = Analysis(
    NAME,
    (MAE, MFE, CAPTURED, PATH),
    (SHARES, STOPS, TARGETS),
    (STOP_FIGURE, TARGET_FIGURE, MAE_FIGURE, CAPTURED_FIGURE),
    compute,
)
