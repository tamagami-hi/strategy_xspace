from dataclasses import dataclass

import numpy as np

from ssp_worker.analyses.margin_known import NAME
from ssp_worker.headline import drawdowns
from ssp_worker.inputs import View
from ssp_worker.series import days_of, excess_returns

SHARPE = f"{NAME}.sharpe_on_peak_margin"
CALMAR = f"{NAME}.calmar_on_peak_margin"
UNIT = "annualised"
METHOD = {
    SHARPE: "the annualised Sharpe of the daily net P&L over the peak margin, less "
    "the risk-free rate in force where the run has one, as the run's Sharpe is on "
    "its capital",
    CALMAR: "the annualised return on the peak margin over the maximum drawdown on "
    "it; the peak margin divides both, so it equals the view's Calmar",
}
NO_SESSIONS = "the run has no sessions per year"
FLAT = "the days do not vary"
NO_FALL = "the equity never fell below its peak"


@dataclass(frozen=True)
class Ratio:
    value: float | None
    params: dict
    reason: str


def sharpe_on(view: View, peak: int) -> Ratio:
    record = view.record | {"capital_paise": peak}
    excess = excess_returns(days_of(view), record)
    if excess is None:
        return Ratio(None, {}, NO_SESSIONS)
    params = {"rate_deducted": excess.deducted}
    spread = excess.values.std(ddof=1) if len(excess.values) > 1 else 0.0
    if not spread:
        return Ratio(None, params, FLAT)
    daily = excess.values.mean() / spread
    return Ratio(float(daily * np.sqrt(record["sessions_per_year"])), params, FLAT)


def calmar_on(nets: list[int], peak: int, per_year: float | None) -> Ratio:
    if per_year is None:
        return Ratio(None, {}, NO_SESSIONS)
    deepest, _ = drawdowns(np.asarray([nets], dtype=np.float64))
    if not deepest[0]:
        return Ratio(None, {}, NO_FALL)
    yearly = sum(nets) / len(nets) * per_year / peak
    return Ratio(yearly / (float(deepest[0]) / peak), {}, NO_FALL)
