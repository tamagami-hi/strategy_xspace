import math

import numpy as np
import pyarrow as pa
from numpy.lib.stride_tricks import sliding_window_view
from statsmodels.stats.diagnostic import breaks_cusumolsresid

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.lines import level, lines
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import PAISE_PER_RUPEE, Days, days_of

NAME = "stability"
CUSUM = f"{NAME}.cusum"
ROLLING = f"{NAME}_rolling"
PATH = f"{NAME}_cusum"
WINDOW = 20
FEWEST_DAYS = WINDOW
CUSUM_BAND = 1.36
CUSUM_METHOD = "CUSUM of the residuals about the mean daily net P&L"


def rolling(values: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    windows = sliding_window_view(values, WINDOW)
    return windows.mean(axis=1), windows.std(axis=1, ddof=1)


def cusum_test(values: np.ndarray) -> dict:
    residuals = values - values.mean()
    statistic, p, _ = breaks_cusumolsresid(residuals, ddof=1)
    return {"p": float(p), "statistic": float(statistic)}


def cusum_path(values: np.ndarray) -> np.ndarray:
    residuals = values - values.mean()
    scale = residuals.std(ddof=1) * math.sqrt(len(values))
    return np.cumsum(residuals) / scale


def table_of(days: Days, mean, deviation) -> pa.Table:
    return pa.table(
        {
            "date": list(days.dates[WINDOW - 1 :]),
            "mean": mean.tolist(),
            "volatility": deviation.tolist(),
        }
    )


def figures_of(days: Days, mean, deviation, values) -> dict:
    ends = [day.isoformat() for day in days.dates[WINDOW - 1 :]]
    series = {
        "average day": (mean / PAISE_PER_RUPEE).tolist(),
        "usual swing of a day": (deviation / PAISE_PER_RUPEE).tolist(),
    }
    return {
        ROLLING: lines(
            ends,
            series,
            f"The average day over each {WINDOW} days",
            "trading day",
            "₹ per day",
        ),
        PATH: lines(
            [day.isoformat() for day in days.dates],
            {"drift": cusum_path(values).tolist()},
            "Drift of the daily net profit, with the band it should stay in",
            "trading day",
            "drift",
            [level(CUSUM_BAND), level(-CUSUM_BAND)],
        ),
    }


def unknown(reason: str, size: int) -> Output:
    params = {"reason": reason}
    return Output(
        items={
            CUSUM: item(None, size, "p-value", CUSUM_METHOD, params),
        }
    )


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    days = days_of(view)
    values, size = days.net, len(days.net)
    if not days.known:
        return unknown("a day of unknown P&L", size)
    if size < FEWEST_DAYS:
        return unknown(f"fewer than {FEWEST_DAYS} days", size)
    if np.ptp(values) == 0:
        return unknown("the days do not vary", size)
    cusum = cusum_test(values)
    mean, deviation = rolling(values)
    return Output(
        items={
            CUSUM: item(
                cusum.pop("p"),
                size,
                "p-value",
                CUSUM_METHOD,
                cusum | {"null": "a stable mean"},
            ),
        },
        tables={ROLLING: table_of(days, mean, deviation)},
        figures=figures_of(days, mean, deviation, values),
    )


ANALYSIS = Analysis(
    NAME,
    (CUSUM,),
    (ROLLING,),
    (ROLLING, PATH),
    compute,
)
