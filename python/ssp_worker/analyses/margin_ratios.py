from dataclasses import dataclass

import numpy as np

from ssp_worker.analyses.margin_known import NAME
from ssp_worker.inputs import View
from ssp_worker.series import days_of, excess_returns

SHARPE = f"{NAME}.sharpe_on_peak_margin"
METHOD = {
    SHARPE: "the annualised Sharpe of the daily net P&L over the peak margin, less "
    "the RBI repo rate in force each day in the admin's risk_free_rates (ENG-8) "
    "over the sessions per year, deducted only when every day has a row "
    "(params.rate_deducted), as the run's Sharpe is on its capital; with no rate "
    "deducted the peak margin cancels and it equals the Sharpe of P&L",
}
NO_SESSIONS = "the run has no sessions per year"
FLAT = "the days do not vary"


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

