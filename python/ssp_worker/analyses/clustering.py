import numpy as np
import pyarrow as pa
from statsmodels.stats.diagnostic import acorr_ljungbox, het_arch

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.dependence import box_lags
from ssp_worker.figures.lines import lines
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import days_of, market_of
from ssp_worker.volatility import (
    MODELS,
    REFIT_SESSIONS,
    Forecast,
    Returns,
    annualised,
    forecast_variance,
    half_life,
    market_returns,
    never_settles,
    no_fit,
    persistence,
    too_few,
)

NAME = "clustering"
FORECAST = f"{NAME}_forecast"
FEWEST_DAYS = 10
PNL, UNDERLYING = "pnl", "underlying"
LM_METHOD = "Engle's ARCH-LM test of the {}"
LI_METHOD = "McLeod–Li: Ljung–Box on the squares of the {}"
BASES = {PNL: "daily net P&L", UNDERLYING: "underlying's close-to-close log returns"}
MODEL_METHOD = (
    "{} of the underlying's returns in percent, normal likelihood, fitted on "
    f"the returns before each window of {REFIT_SESSIONS} sessions"
)
LABELS = {"garch": "GARCH(1,1)", "gjr": "GJR-GARCH(1,1)", "egarch": "EGARCH(1,1)"}
LEGEND = {"garch": "GARCH", "gjr": "GJR-GARCH", "egarch": "EGARCH"}
REALISED = "Realised"
REVERSED = "had a negative size effect"
UNSETTLED = (
    "the fit sits at its boundary (persistence {:.4g}), so its volatility never settles"
)
TESTS = ("arch_lm", "mcleod_li")
NEEDS_MARKET = "market table"


def demeaned(values: np.ndarray) -> np.ndarray:
    return values - values.mean()


def arch_lm(values: np.ndarray, lags: int) -> tuple[float, float]:
    statistic, p, _, _ = het_arch(demeaned(values), nlags=lags, result_object=False)
    return float(statistic), float(p)


def mcleod_li(values: np.ndarray, lags: int) -> tuple[float, float]:
    found = acorr_ljungbox(demeaned(values) ** 2, lags=[lags])
    return float(found["lb_stat"].iloc[0]), float(found["lb_pvalue"].iloc[0])


def tested(basis: str, values: np.ndarray | None, reason: str | None) -> dict:
    method = {"arch_lm": LM_METHOD, "mcleod_li": LI_METHOD}
    keys = {name: f"{NAME}.{basis}.{name}" for name in TESTS}
    label = BASES[basis]
    if values is None:
        needs = NEEDS_MARKET if basis == UNDERLYING and reason is None else None
        params = {"reason": reason} if reason else {}
        return {
            keys[name]: item(
                None, 0, "p-value", method[name].format(label), params, needs=needs
            )
            for name in TESTS
        }
    lags = box_lags(len(values))
    found = {"arch_lm": arch_lm(values, lags), "mcleod_li": mcleod_li(values, lags)}
    return {
        keys[name]: item(
            found[name][1],
            len(values),
            "p-value",
            method[name].format(label),
            {"statistic": found[name][0], "lags": lags},
        )
        for name in TESTS
    }


def usable(values: np.ndarray, known: bool) -> tuple[np.ndarray | None, str | None]:
    if not known:
        return None, "a day of unknown P&L"
    if len(values) < FEWEST_DAYS:
        return None, f"fewer than {FEWEST_DAYS} observations"
    if np.ptp(values) == 0:
        return None, "the series does not vary"
    return values, None


def why_no_fit(forecast: Forecast, size: int) -> str:
    if forecast.fits == 0:
        return too_few(size, "returns")
    return no_fit(forecast.fits, forecast.unconverged, REVERSED)


def model_item(name: str, forecast: Forecast, size: int) -> dict:
    method = MODEL_METHOD.format(LABELS[name])
    params = {
        "fits": forecast.fits,
        "failed": forecast.failed,
        "at_boundary": forecast.at_boundary,
    }
    if forecast.fitted is None:
        params |= {"reason": why_no_fit(forecast, size)}
        return item(None, size, "persistence", method, params)
    persistent = persistence(name, forecast.fitted)
    params |= {
        "fitted": forecast.fitted,
        "fitted_through": forecast.fitted_through.isoformat(),
    }
    if never_settles(persistent):
        params |= {"reason": UNSETTLED.format(persistent)}
        return item(None, size, "persistence", method, params)
    params |= {"half_life_sessions": half_life(persistent)}
    return item(persistent, size, "persistence", method, params)


def optional(values: np.ndarray) -> list:
    return [None if np.isnan(value) else float(value) for value in values]


def settled_variance(forecast: Forecast) -> np.ndarray:
    return np.where(forecast.bounded, np.nan, forecast.variance)


def outputs_of(returns: Returns, forecasts: dict, market, sessions: float | None):
    scale = 1.0 if sessions is None else sessions
    columns = {
        name: annualised(settled_variance(forecast), scale)
        for name, forecast in forecasts.items()
    }
    if not np.isfinite(np.column_stack(list(columns.values()))).any():
        return {}, {}
    fitted = np.column_stack([forecast.variance for forecast in forecasts.values()])
    known = np.isfinite(fitted).any(axis=1)
    realised = dict(zip(market.dates, market.realised_var))
    realised_vol = PERCENT_SCALE * annualised(
        np.array([realised[day] for day in returns.dates]), scale
    )
    kept = [day for day, chosen in zip(returns.dates, known) if chosen]
    table = {"date": kept, "return_pct": returns.values[known].tolist()}
    table |= {
        name: pa.array(optional(values[known]), pa.float64())
        for name, values in columns.items()
    }
    series = {LEGEND[name]: optional(values[known]) for name, values in columns.items()}
    series |= {REALISED: optional(realised_vol[known])}
    unit = "% a day" if sessions is None else "% annualised"
    figure = lines(
        [day.isoformat() for day in kept],
        series,
        "Forecast volatility of the underlying, before each day",
        "session",
        unit,
    )
    return {FORECAST: pa.table(table)}, {FORECAST: figure}


PERCENT_SCALE = 100.0


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    days = days_of(view)
    items = tested(PNL, *usable(days.net, days.known))
    market = market_of(view)
    if market is None:
        items |= tested(UNDERLYING, None, None)
        items |= {
            f"{NAME}.{name}": item(
                None,
                0,
                "persistence",
                MODEL_METHOD.format(LABELS[name]),
                needs=NEEDS_MARKET,
            )
            for name in MODELS
        }
        return Output(items=items)
    returns = market_returns(market)
    size = len(returns.values)
    items |= tested(UNDERLYING, *usable(returns.values, True))
    forecasts = {name: forecast_variance(returns, name) for name in MODELS}
    items |= {
        f"{NAME}.{name}": model_item(name, forecast, size)
        for name, forecast in forecasts.items()
    }
    tables, figures = outputs_of(
        returns, forecasts, market, view.record["sessions_per_year"]
    )
    return Output(items=items, tables=tables, figures=figures)


ITEMS = tuple(
    f"{NAME}.{basis}.{name}" for basis in (PNL, UNDERLYING) for name in TESTS
) + tuple(f"{NAME}.{name}" for name in MODELS)
ANALYSIS = Analysis(NAME, ITEMS, (FORECAST,), (FORECAST,), compute)
