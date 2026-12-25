import math

import numpy as np
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.decisions.drawn import drawn
from ssp_worker.analyses.decisions.exits_drawn import histogram, sweep_figure
from ssp_worker.analyses.decisions.exits_path import path_parts
from ssp_worker.analyses.decisions.exits_sweep import (
    Sweep,
    fill_of,
    sweep_items,
    sweepable,
    swept,
    table,
)
from ssp_worker.analyses.decisions.held import Book, Held, book_of
from ssp_worker.inputs import View
from ssp_worker.mean_interval import day_interval
from ssp_worker.report import item

NAME = "exits"
MAE = f"{NAME}.mae_share"
MFE = f"{NAME}.mfe_share"
CAPTURED = f"{NAME}.premium_captured"
PATH = f"{NAME}.mtm_path"
STOP_IN_SAMPLE = f"{NAME}.stop_in_sample"
STOP_SPLIT_HALF = f"{NAME}.stop_split_half"
TARGET_IN_SAMPLE = f"{NAME}.target_in_sample"
TARGET_SPLIT_HALF = f"{NAME}.target_split_half"
SWEEP_ITEMS = (STOP_IN_SAMPLE, STOP_SPLIT_HALF, TARGET_IN_SAMPLE, TARGET_SPLIT_HALF)
SHARES = f"{NAME}_shares"
STOPS = f"{NAME}_stop_sweep"
TARGETS = f"{NAME}_target_sweep"
PATH_TABLE = f"{NAME}_mtm_path"
PATH_FIGURE = PATH_TABLE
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
NO_SWEPT = "no position has both a credit and an MAE"
NO_CREDIT = "no position took a net credit"
SWEEP = (
    "a stop added at k% of the credit fires when the position's 1-second MAE, "
    "marked at the last traded price, reaches it; the price a second later is "
    "in no file the worker reads (equity.parquet keeps a row a minute), so it "
    "fills at the level, less the view's slippage percentage on the closing "
    "value there where the view slips its exits (the position's own exit's "
    "taken out), with the position's other costs and its charges as run; a "
    "position with a bought leg then has no closing value at the level and is "
    "left out; the run's own exits stay as they were, so nothing after the "
    "stop's firing is read; the best level is in sample, and a split-half pick "
    "scores it on days it did not see"
)
TARGET = (
    "a target added at k% of the credit fires when the position's MFE reaches it, "
    "filled as a stop is; which of a stop and a target comes first is not in the "
    "files, so each is swept alone"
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
    fill = fill_of(view)
    stopping, aiming = Sweep(True, STOP_LEVELS, fill), Sweep(False, TARGET_LEVELS, fill)
    stops = swept(sweepable(held, stopping)[0], stopping)
    targets = swept(sweepable(held, aiming)[0], aiming)
    stop_in, stop_split = sweep_items(view, held, stopping, book.counted)
    target_in, target_split = sweep_items(view, held, aiming, book.counted)
    n = len(book.held)
    path, path_table, path_figure = path_parts(view, book)
    figures = {
        PATH_FIGURE: path_figure,
        STOP_FIGURE: sweep_figure(stops, "With a stop at each share of the premium"),
        TARGET_FIGURE: sweep_figure(
            targets, "With a target at each share of the premium"
        ),
        MAE_FIGURE: histogram(
            found["mae_share"], "How far trades went against you", "worst open loss"
        ),
        CAPTURED_FIGURE: histogram(
            found["captured_share"], "Share of the premium kept", "kept"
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
            PATH: path,
            STOP_IN_SAMPLE: stop_in,
            STOP_SPLIT_HALF: stop_split,
            TARGET_IN_SAMPLE: target_in,
            TARGET_SPLIT_HALF: target_split,
        },
        tables={
            SHARES: pa.Table.from_pylist(
                quantile_rows(found) if held else [],
                schema=pa.schema(list(SHARE_COLUMNS)),
            ),
            STOPS: table(stops),
            PATH_TABLE: path_table,
            TARGETS: table(targets),
        },
        figures=drawn(figures),
    )


ANALYSIS = Analysis(
    NAME,
    (MAE, MFE, CAPTURED, PATH, *SWEEP_ITEMS),
    (SHARES, STOPS, TARGETS, PATH_TABLE),
    (STOP_FIGURE, TARGET_FIGURE, MAE_FIGURE, CAPTURED_FIGURE, PATH_FIGURE),
    compute,
)
