import numpy as np
import pyarrow as pa
from scipy import stats

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.diagnostics import normal_histogram, qq_plot
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import days_of

NAME = "distribution"
SHAPIRO = f"{NAME}.shapiro_wilk"
ANDERSON = f"{NAME}.anderson_darling"
HISTOGRAM = f"{NAME}_histogram"
QQ = f"{NAME}_qq"
FEWEST_DAYS = 8
PAISE_PER_RUPEE = 100.0
BASIS = "active days"
SHAPIRO_METHOD = f"Shapiro–Wilk test of normality on the {BASIS}"
ANDERSON_METHOD = f"Anderson–Darling test of normality on the {BASIS}"
BOUNDED = "interpolated from a table, so it stops at the table's ends"


def active_values(view: View) -> np.ndarray:
    days = days_of(view)
    return days.net[days.traded]


def unknown(reason: str, size: int) -> Output:
    params = {"reason": reason}
    return Output(
        items={
            SHAPIRO: item(None, size, "p-value", SHAPIRO_METHOD, params),
            ANDERSON: item(None, size, "p-value", ANDERSON_METHOD, params),
        }
    )


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    values = active_values(view)
    size = len(values)
    if np.isnan(values).any():
        return unknown("a day of unknown P&L", size)
    if size < FEWEST_DAYS:
        return unknown(f"fewer than {FEWEST_DAYS} active days", size)
    if np.ptp(values) == 0:
        return unknown("the active days do not vary", size)
    shapiro = stats.shapiro(values)
    anderson = stats.anderson(values, dist="norm", method="interpolate")
    (theoretical, ordered), (slope, intercept, _) = stats.probplot(values, dist="norm")
    rupees = values / PAISE_PER_RUPEE
    return Output(
        items={
            SHAPIRO: item(
                float(shapiro.pvalue),
                size,
                "p-value",
                SHAPIRO_METHOD,
                {"statistic": float(shapiro.statistic)},
            ),
            ANDERSON: item(
                float(anderson.pvalue),
                size,
                "p-value",
                ANDERSON_METHOD,
                {"statistic": float(anderson.statistic), "p_value": BOUNDED},
            ),
        },
        tables={
            QQ: pa.table(
                {"theoretical": theoretical.tolist(), "ordered": ordered.tolist()}
            )
        },
        figures={
            HISTOGRAM: normal_histogram(
                rupees, "Net P&L of the active days, with a normal curve", "₹ per day"
            ),
            QQ: qq_plot(
                theoretical,
                ordered / PAISE_PER_RUPEE,
                slope / PAISE_PER_RUPEE,
                intercept / PAISE_PER_RUPEE,
                "Quantiles of the active days against a normal",
                "₹ per day",
            ),
        },
    )


ANALYSIS = Analysis(NAME, (SHAPIRO, ANDERSON), (QQ,), (HISTOGRAM, QQ), compute)
