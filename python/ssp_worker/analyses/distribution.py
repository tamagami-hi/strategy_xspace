import numpy as np

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.diagnostics import day_histogram
from ssp_worker.inputs import View
from ssp_worker.series import PAISE_PER_RUPEE, days_of

NAME = "distribution"
HISTOGRAM = f"{NAME}_histogram"


def active_values(view: View) -> np.ndarray:
    days = days_of(view)
    return days.net[days.traded]


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    values = active_values(view)
    if len(values) == 0 or np.isnan(values).any():
        return Output(items={})
    figure = day_histogram(
        values / PAISE_PER_RUPEE, "Net P&L of the active days", "₹ per day"
    )
    return Output(items={}, figures={HISTOGRAM: figure})


ANALYSIS = Analysis(NAME, (), (), (HISTOGRAM,), compute)
