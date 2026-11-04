import math

import numpy as np
import pyarrow as pa
from statsmodels.stats.diagnostic import acorr_ljungbox
from statsmodels.tsa.stattools import acf, pacf

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.diagnostics import correlogram
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import days_of

NAME = "dependence"
LJUNG_BOX = f"{NAME}.ljung_box"
FIRST_ACF = f"{NAME}.acf_1"
FIRST_PACF = f"{NAME}.pacf_1"
ACF_FIGURE = f"{NAME}_acf"
PACF_FIGURE = f"{NAME}_pacf"
FEWEST_DAYS = 10
MOST_LAGS = 20
BAND = 1.96
BASIS = "every session day, a flat day as 0"
LB_METHOD = f"Ljung–Box test of the daily net P&L, over {BASIS}"
ACF_METHOD = f"sample autocorrelation of the daily net P&L, over {BASIS}"
PACF_METHOD = f"partial autocorrelation by Yule–Walker, over {BASIS}"


def lags_for(size: int) -> int:
    return min(MOST_LAGS, size // 2 - 1)


def box_lags(size: int) -> int:
    return max(1, math.ceil(math.log(size)))


def correlations(values: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    nlags = lags_for(len(values))
    return (
        acf(values, nlags=nlags, fft=False),
        pacf(values, nlags=nlags, method="ywm"),
    )


def ljung_box(values: np.ndarray) -> tuple[float, float, int]:
    lags = box_lags(len(values))
    found = acorr_ljungbox(values, lags=[lags])
    return float(found["lb_stat"].iloc[0]), float(found["lb_pvalue"].iloc[0]), lags


def unknown(reason: str, size: int) -> Output:
    params = {"reason": reason}
    return Output(
        items={
            LJUNG_BOX: item(None, size, "p-value", LB_METHOD, params),
            FIRST_ACF: item(None, size, "correlation", ACF_METHOD, params),
            FIRST_PACF: item(None, size, "correlation", PACF_METHOD, params),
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
    autocorrelation, partial = correlations(values)
    statistic, p_value, lags = ljung_box(values)
    band = BAND / math.sqrt(size)
    shown = list(range(1, len(autocorrelation)))
    pi = float(days.traded.mean())
    params = {"band": band, "pi": pi}
    return Output(
        items={
            LJUNG_BOX: item(
                p_value,
                size,
                "p-value",
                LB_METHOD,
                {"statistic": statistic, "lags": lags, "pi": pi},
            ),
            FIRST_ACF: item(
                float(autocorrelation[1]), size, "correlation", ACF_METHOD, params
            ),
            FIRST_PACF: item(
                float(partial[1]), size, "correlation", PACF_METHOD, params
            ),
        },
        tables={
            NAME: pa.table(
                {
                    "lag": shown,
                    "acf": autocorrelation[1:].tolist(),
                    "pacf": partial[1:].tolist(),
                }
            )
        },
        figures={
            ACF_FIGURE: correlogram(
                shown,
                autocorrelation[1:].tolist(),
                band,
                "Autocorrelation of the daily net P&L",
            ),
            PACF_FIGURE: correlogram(
                shown,
                partial[1:].tolist(),
                band,
                "Partial autocorrelation of the daily net P&L",
            ),
        },
    )


ANALYSIS = Analysis(
    NAME,
    (LJUNG_BOX, FIRST_ACF, FIRST_PACF),
    (NAME,),
    (ACF_FIGURE, PACF_FIGURE),
    compute,
)
