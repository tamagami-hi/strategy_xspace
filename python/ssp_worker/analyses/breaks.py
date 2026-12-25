import numpy as np
import plotly.graph_objects as go
import pyarrow as pa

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
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import (
    NEEDS_MARKET,
    Days,
    days_of,
    market_of,
    with_warm_up,
)
from ssp_worker.volatility import market_returns

NAME = "breaks"
BOCPD_PNL = f"{NAME}.bocpd.pnl"
BOCPD_UNDERLYING = f"{NAME}.bocpd.underlying"
TABLE = f"{NAME}_bocpd"
HEATMAP = f"{NAME}_run_length"
SHOWN_RUNS = 120
BOCPD_METHOD = (
    "Bayesian online changepoint detection, Normal–Gamma prior from the first "
    f"{BURN_IN} sessions: causal, each day sees only itself and the days before"
)
UNIT = "sessions since the likeliest break"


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
    if not days.known:
        return "a day of unknown P&L"
    if len(days.net) and np.ptp(days.net) == 0:
        return "the days do not vary"
    return None


def run_length_figure(dates: list, posterior: np.ndarray) -> go.Figure:
    shown = posterior[:, :SHOWN_RUNS].T
    return go.Figure(
        go.Heatmap(
            x=dates,
            y=list(range(shown.shape[0])),
            z=np.round(shown, 4).tolist(),
            colorbar={"title": {"text": "chance"}},
        ),
        layout=labelled(
            plain_layout(
                "Days since the pattern of the daily profit last shifted",
                "trading day",
                "trading days since a shift",
            ),
            "y",
        ),
    )


def outputs_of(days: Days, posterior) -> tuple[dict, dict]:
    if posterior is None:
        return {}, {}
    dates = days.dates[BURN_IN:]
    table = pa.table(
        {
            "date": list(dates),
            "likeliest_run": likeliest_run(posterior).tolist(),
            "recent_change": recent_change(posterior).tolist(),
        }
    )
    figure = run_length_figure([day.isoformat() for day in dates], posterior)
    return {TABLE: table}, {HEATMAP: figure}


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    days = days_of(view)
    values = days.net
    items = {BOCPD_UNDERLYING: underlying_item(view)}
    reason = why_no_breaks(days)
    if reason is not None:
        items[BOCPD_PNL] = bocpd_item(values, None, reason)
        return Output(items=items)
    posterior = causal_breaks(values)
    items[BOCPD_PNL] = bocpd_item(values, posterior, too_short(values, posterior))
    tables, figures = outputs_of(days, posterior)
    return Output(items=items, tables=tables, figures=figures)


ANALYSIS = Analysis(
    NAME,
    (BOCPD_PNL, BOCPD_UNDERLYING),
    (TABLE,),
    (HEATMAP,),
    compute,
)
