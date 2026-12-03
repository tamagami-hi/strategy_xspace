import math

import numpy as np
import plotly.graph_objects as go
import pyarrow as pa
import ruptures

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.bocpd import (
    BURN_IN,
    EXPECTED_RUN,
    RECENT,
    causal_breaks,
    likeliest_run,
    recent_change,
)
from ssp_worker.figures.diagnostics import labelled, plain_layout
from ssp_worker.figures.lines import lines
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import (
    NEEDS_MARKET,
    PAISE_PER_RUPEE,
    Days,
    days_of,
    market_of,
    with_warm_up,
)
from ssp_worker.volatility import market_returns

NAME = "breaks"
BOCPD_PNL = f"{NAME}.bocpd.pnl"
BOCPD_UNDERLYING = f"{NAME}.bocpd.underlying"
PELT = f"{NAME}.pelt"
BINSEG = f"{NAME}.binseg"
TABLE = f"{NAME}_bocpd"
HINDSIGHT = f"{NAME}_hindsight"
HEATMAP = f"{NAME}_run_length"
ANNOTATED = f"{NAME}_equity"
SHOWN_RUNS = 120
SMALLEST_SEGMENT = 5
FEWEST_DAYS = 2 * SMALLEST_SEGMENT + 1
PENALTY_SCALE = 2.0
BOCPD_METHOD = (
    "Bayesian online changepoint detection, Normal–Gamma prior from the first "
    f"{BURN_IN} sessions: causal, each day sees only itself and the days before"
)
HINDSIGHT_METHOD = "{} of the daily net P&L, l2 cost: hindsight"
HINDSIGHT_LABELS = {PELT: "PELT", BINSEG: "binary segmentation"}
READING = "hindsight: an annotation, never a label used for selection"
UNIT = "sessions since the likeliest break"


def segments(values: np.ndarray, model) -> list[int]:
    penalty = PENALTY_SCALE * float(values.var(ddof=1)) * math.log(len(values))
    return [end for end in model.fit(values).predict(pen=penalty) if end < len(values)]


def pelt_breaks(values: np.ndarray) -> list[int]:
    return segments(
        values, ruptures.Pelt(model="l2", min_size=SMALLEST_SEGMENT, jump=1)
    )


def binseg_breaks(values: np.ndarray) -> list[int]:
    return segments(
        values, ruptures.Binseg(model="l2", min_size=SMALLEST_SEGMENT, jump=1)
    )


def bocpd_item(values: np.ndarray, posterior, reason: str | None) -> dict:
    params = {"expected_run_sessions": EXPECTED_RUN, "burn_in_sessions": BURN_IN}
    size = len(values)
    if posterior is None:
        return item(None, size, UNIT, BOCPD_METHOD, params | {"reason": reason})
    params[f"chance_of_a_break_within_{RECENT}"] = float(recent_change(posterior)[-1])
    return item(int(likeliest_run(posterior)[-1]), size, UNIT, BOCPD_METHOD, params)


def too_short(values: np.ndarray, posterior) -> str | None:
    if posterior is not None:
        return None
    if len(values) <= BURN_IN:
        return f"no more than {BURN_IN} observations"
    return f"the first {BURN_IN} observations do not vary"


def hindsight_item(
    key: str, found: list[int] | None, days: Days, reason: str | None
) -> dict:
    params = {"reading": READING, "penalty_scale": PENALTY_SCALE}
    method = HINDSIGHT_METHOD.format(HINDSIGHT_LABELS[key])
    size = len(days.net)
    if found is None:
        return item(None, size, "breaks", method, params | {"reason": reason})
    dates = [days.dates[end].isoformat() for end in found]
    return item(len(found), size, "breaks", method, params | {"breaks": dates})


def underlying_item(view: View) -> dict:
    market = market_of(view)
    if market is None:
        return item(None, 0, UNIT, BOCPD_METHOD, needs=NEEDS_MARKET)
    returns = market_returns(market).values
    posterior = causal_breaks(returns)
    found = {
        BOCPD_UNDERLYING: bocpd_item(returns, posterior, too_short(returns, posterior))
    }
    return with_warm_up(found, market)[BOCPD_UNDERLYING]


def why_no_breaks(days: Days) -> str | None:
    size = len(days.net)
    if not days.known:
        return "a day of unknown P&L"
    if size < FEWEST_DAYS:
        return f"fewer than {FEWEST_DAYS} days: {size}"
    return "the days do not vary" if np.ptp(days.net) == 0 else None


def run_length_figure(dates: list, posterior: np.ndarray) -> go.Figure:
    shown = posterior[:, :SHOWN_RUNS].T
    return go.Figure(
        go.Heatmap(
            x=dates,
            y=list(range(shown.shape[0])),
            z=np.round(shown, 4).tolist(),
            colorbar={"title": {"text": "probability"}},
        ),
        layout=labelled(
            plain_layout(
                "Run length of the daily net P&L, day by day",
                "session",
                "sessions since a break",
            ),
            "y",
        ),
    )


def marked(day: str) -> dict:
    line = {"type": "line", "yref": "paper", "x0": day, "x1": day, "y0": 0, "y1": 1}
    return line | {"line": {"color": "#d62728", "dash": "dash"}}


def outputs_of(days: Days, posterior, pelt: list[int], binseg: list[int]):
    tables, figures = {}, {}
    if posterior is not None:
        dates = days.dates[BURN_IN:]
        tables[TABLE] = pa.table(
            {
                "date": list(dates),
                "likeliest_run": likeliest_run(posterior).tolist(),
                "recent_change": recent_change(posterior).tolist(),
            }
        )
        figures[HEATMAP] = run_length_figure(
            [day.isoformat() for day in dates], posterior
        )
    rows = [("pelt", end) for end in pelt] + [("binseg", end) for end in binseg]
    if rows:
        tables[HINDSIGHT] = pa.table(
            {
                "method": [name for name, _ in rows],
                "date": [days.dates[end] for _, end in rows],
            }
        )
    figures[ANNOTATED] = lines(
        [day.isoformat() for day in days.dates],
        {"hindsight breaks marked": (np.cumsum(days.net) / PAISE_PER_RUPEE).tolist()},
        "Equity with the breaks found in hindsight",
        "session",
        "₹",
        [marked(days.dates[end].isoformat()) for end in pelt],
    )
    return tables, figures


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    days = days_of(view)
    values = days.net
    items = {BOCPD_UNDERLYING: underlying_item(view)}
    reason = why_no_breaks(days)
    if reason is not None:
        items[BOCPD_PNL] = bocpd_item(values, None, reason)
        items |= {
            key: hindsight_item(key, None, days, reason) for key in (PELT, BINSEG)
        }
        return Output(items=items)
    posterior = causal_breaks(values)
    pelt, binseg = pelt_breaks(values), binseg_breaks(values)
    items |= {
        BOCPD_PNL: bocpd_item(values, posterior, too_short(values, posterior)),
        PELT: hindsight_item(PELT, pelt, days, None),
        BINSEG: hindsight_item(BINSEG, binseg, days, None),
    }
    tables, figures = outputs_of(days, posterior, pelt, binseg)
    return Output(items=items, tables=tables, figures=figures)


ANALYSIS = Analysis(
    NAME,
    (BOCPD_PNL, BOCPD_UNDERLYING, PELT, BINSEG),
    (TABLE, HINDSIGHT),
    (HEATMAP, ANNOTATED),
    compute,
)
