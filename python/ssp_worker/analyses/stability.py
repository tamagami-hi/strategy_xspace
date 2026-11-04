import math
import warnings

import numpy as np
import pyarrow as pa
from numpy.lib.stride_tricks import sliding_window_view
from statsmodels.stats.diagnostic import breaks_cusumolsresid
from statsmodels.tools.sm_exceptions import InterpolationWarning
from statsmodels.tsa.stattools import adfuller, kpss

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.lines import level, lines
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import Days, days_of, excess_returns

NAME = "stability"
ADF = f"{NAME}.adf"
KPSS = f"{NAME}.kpss"
CUSUM = f"{NAME}.cusum"
ROLLING = f"{NAME}_rolling"
PATH = f"{NAME}_cusum"
WINDOW = 20
FEWEST_DAYS = WINDOW
PAISE_PER_RUPEE = 100.0
CUSUM_BAND = 1.36
ADF_METHOD = "augmented Dickey–Fuller test of the daily net P&L, lags by AIC"
KPSS_METHOD = "KPSS test of level stationarity of the daily net P&L"
CUSUM_METHOD = "CUSUM of the residuals about the mean daily net P&L"
BOUNDED = "from a table, so it stops at the table's ends"


def rolling(values: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    windows = sliding_window_view(values, WINDOW)
    return windows.mean(axis=1), windows.std(axis=1, ddof=1)


def rolling_sharpe(excess: np.ndarray, sessions: float) -> np.ndarray:
    mean, deviation = rolling(excess)
    with np.errstate(divide="ignore", invalid="ignore"):
        found = mean / deviation * math.sqrt(sessions)
    return np.where(np.isfinite(found), found, np.nan)


def adf_test(values: np.ndarray) -> dict:
    statistic, p, lags, used = adfuller(values, autolag="AIC", result_object=False)[:4]
    return {
        "p": float(p),
        "statistic": float(statistic),
        "lags": int(lags),
        "observations": int(used),
    }


def kpss_test(values: np.ndarray) -> dict:
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", InterpolationWarning)
        found = kpss(values, regression="c", nlags="auto", result_object=False)
    return {"p": float(found[1]), "statistic": float(found[0]), "lags": int(found[2])}


def cusum_test(values: np.ndarray) -> dict:
    residuals = values - values.mean()
    statistic, p, _ = breaks_cusumolsresid(residuals, ddof=1)
    return {"p": float(p), "statistic": float(statistic)}


def cusum_path(values: np.ndarray) -> np.ndarray:
    residuals = values - values.mean()
    scale = residuals.std(ddof=1) * math.sqrt(len(values))
    return np.cumsum(residuals) / scale


def optional(values: np.ndarray | None, size: int) -> list:
    if values is None:
        return [None] * size
    return [None if np.isnan(value) else float(value) for value in values]


def table_of(days: Days, mean, deviation, sharpe) -> pa.Table:
    return pa.table(
        {
            "date": list(days.dates[WINDOW - 1 :]),
            "mean": mean.tolist(),
            "volatility": deviation.tolist(),
            "sharpe": pa.array(optional(sharpe, len(mean)), pa.float64()),
        }
    )


def figures_of(days: Days, mean, deviation, sharpe, values) -> dict:
    ends = [day.isoformat() for day in days.dates[WINDOW - 1 :]]
    series = {
        "mean, ₹ per day": (mean / PAISE_PER_RUPEE).tolist(),
        "volatility, ₹ per day": (deviation / PAISE_PER_RUPEE).tolist(),
    }
    figures = {
        ROLLING: lines(
            ends, series, f"Rolling {WINDOW}-session net P&L", "session", "₹ per day"
        ),
        PATH: lines(
            [day.isoformat() for day in days.dates],
            {"CUSUM": cusum_path(values).tolist()},
            "CUSUM of the residuals, with its 5% band",
            "session",
            "scaled sum",
            [level(CUSUM_BAND), level(-CUSUM_BAND)],
        ),
    }
    if sharpe is not None:
        figures[f"{NAME}_sharpe"] = lines(
            ends,
            {"Sharpe": optional(sharpe, len(sharpe))},
            f"Rolling {WINDOW}-session Sharpe ratio",
            "session",
            "annualised",
        )
    return figures


def unknown(reason: str, size: int) -> Output:
    params = {"reason": reason}
    return Output(
        items={
            ADF: item(None, size, "p-value", ADF_METHOD, params),
            KPSS: item(None, size, "p-value", KPSS_METHOD, params),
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
    adf, stationary, cusum = adf_test(values), kpss_test(values), cusum_test(values)
    mean, deviation = rolling(values)
    excess = excess_returns(days, view.record)
    sessions = view.record["sessions_per_year"]
    sharpe = None if excess is None else rolling_sharpe(excess.values, sessions)
    return Output(
        items={
            ADF: item(
                adf.pop("p"),
                size,
                "p-value",
                ADF_METHOD,
                adf | {"null": "a unit root"},
            ),
            KPSS: item(
                stationary.pop("p"),
                size,
                "p-value",
                KPSS_METHOD,
                stationary | {"null": "a stationary level", "p_value": BOUNDED},
            ),
            CUSUM: item(
                cusum.pop("p"),
                size,
                "p-value",
                CUSUM_METHOD,
                cusum | {"null": "a stable mean"},
            ),
        },
        tables={ROLLING: table_of(days, mean, deviation, sharpe)},
        figures=figures_of(days, mean, deviation, sharpe, values),
    )


ANALYSIS = Analysis(
    NAME,
    (ADF, KPSS, CUSUM),
    (ROLLING,),
    (ROLLING, PATH, f"{NAME}_sharpe"),
    compute,
)
