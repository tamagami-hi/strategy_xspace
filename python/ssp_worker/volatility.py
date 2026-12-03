import math
from dataclasses import dataclass
from datetime import date
from functools import cache

import numpy as np
import statsmodels.api as sm
from arch import arch_model

from ssp_worker.series import Market

REFIT_SESSIONS = 20
FEWEST_RETURNS = 60
FEWEST_HISTORY = 20
HAR_LAGS = (1, 5, 22)
FEWEST_HAR = 60
FEWEST_HAR_ROWS = 30
PERCENT = 100.0
BOUNDARY = 0.999
MODELS = {
    "garch": {"vol": "GARCH", "o": 0},
    "gjr": {"vol": "GARCH", "o": 1},
    "egarch": {"vol": "EGARCH", "o": 1},
}


@dataclass(frozen=True)
class Returns:
    dates: tuple[date, ...]
    values: np.ndarray


@dataclass(frozen=True)
class Forecast:
    variance: np.ndarray
    bounded: np.ndarray
    fits: int
    failed: int
    unconverged: int
    at_boundary: int
    fitted: dict | None
    fitted_through: date | None


def close_to_close(market: Market) -> np.ndarray:
    closes = market.spot_close
    found = np.full(len(closes), np.nan)
    with np.errstate(invalid="ignore"):
        found[1:] = np.log(closes[1:] / closes[:-1])
    return found


def open_to_next_open(market: Market) -> np.ndarray:
    opens = market.spot_open
    found = np.full(len(opens), np.nan)
    with np.errstate(invalid="ignore"):
        found[:-1] = np.log(opens[1:] / opens[:-1])
    return found


def market_returns(market: Market) -> Returns:
    logs = close_to_close(market)[1:]
    known = np.isfinite(logs)
    dates = tuple(day for day, kept in zip(market.dates[1:], known) if kept)
    return Returns(dates, PERCENT * logs[known])


def fit(values: np.ndarray, split: int, model: str):
    built = arch_model(
        values,
        mean="Constant",
        p=1,
        q=1,
        dist="normal",
        rescale=False,
        **MODELS[model],
    )
    return built.fit(last_obs=split, disp="off", show_warning=False)


def admissible(result, model: str) -> bool:
    if result.convergence_flag != 0:
        return False
    return model != "egarch" or result.params["alpha[1]"] >= 0


def forecast_variance(returns: Returns, model: str) -> Forecast:
    return fitted_once(model, returns.dates, returns.values.tobytes(), fit)


def read_only(values: np.ndarray) -> np.ndarray:
    values.setflags(write=False)
    return values


@cache
def fitted_once(model: str, dates: tuple, raw: bytes, fitter) -> Forecast:
    values = np.frombuffer(raw, dtype=np.float64).copy()
    size = len(values)
    variance = np.full(size, np.nan)
    bounded = np.zeros(size, dtype=bool)
    fits = failed = unconverged = at_boundary = 0
    fitted, through = None, None
    for split in range(FEWEST_RETURNS, size, REFIT_SESSIONS):
        result = fitter(values, split, model)
        fits += 1
        if not admissible(result, model):
            failed += 1
            unconverged += int(result.convergence_flag != 0)
            continue
        stop = min(split + REFIT_SESSIONS, size)
        path = result.forecast(horizon=1, start=split - 1, reindex=False)
        variance[split:stop] = path.variance.to_numpy()[: stop - split, 0]
        fitted = {name: float(value) for name, value in result.params.items()}
        bounded[split:stop] = never_settles(persistence(model, fitted))
        at_boundary += int(bounded[split])
        through = dates[split - 1]
    return Forecast(
        read_only(variance),
        read_only(bounded),
        fits,
        failed,
        unconverged,
        at_boundary,
        fitted,
        through,
    )


def too_few(size: int, observed: str) -> str:
    return f"fewer than {FEWEST_RETURNS + 1} {observed}: {size}"


def no_fit(fits: int, unconverged: int, fault: str) -> str:
    faulty = fits - unconverged
    if faulty == 0:
        return f"no fit converged ({fits} tried)"
    if unconverged == 0:
        return f"every fit {fault} ({fits} tried)"
    return (
        f"no fit is usable ({fits} tried): {unconverged} did not converge, "
        f"{faulty} {fault}"
    )


def annualised(variance: np.ndarray, sessions: float) -> np.ndarray:
    return np.sqrt(variance * sessions)


def persistence(model: str, fitted: dict) -> float:
    if model == "egarch":
        return fitted["beta[1]"]
    leverage = fitted.get("gamma[1]", 0.0) / 2
    return fitted["alpha[1]"] + leverage + fitted["beta[1]"]


def never_settles(persistent: float) -> bool:
    return persistent >= BOUNDARY


def half_life(persistent: float) -> float | None:
    if not 0 < persistent < 1:
        return None
    return math.log(0.5) / math.log(persistent)


def causal_terciles(values: np.ndarray) -> list[str | None]:
    labels = []
    for place, value in enumerate(values):
        history = np.sort(values[:place][np.isfinite(values[:place])])
        count = len(history)
        if count < FEWEST_HISTORY or not np.isfinite(value):
            labels.append(None)
            continue
        low = history[math.ceil(count / 3) - 1]
        high = history[math.ceil(2 * count / 3) - 1]
        labels.append("low" if value <= low else "high" if value > high else "mid")
    return labels


def expanding_mean_before(values: np.ndarray) -> np.ndarray:
    found = np.full(len(values), np.nan)
    for place in range(len(values)):
        history = values[:place][np.isfinite(values[:place])]
        if len(history) >= FEWEST_HISTORY:
            found[place] = history.mean()
    return found


def har_features(realised: np.ndarray) -> np.ndarray:
    size = len(realised)
    features = np.full((size, len(HAR_LAGS)), np.nan)
    for place in range(HAR_LAGS[-1] - 1, size):
        for column, lag in enumerate(HAR_LAGS):
            features[place, column] = realised[place - lag + 1 : place + 1].mean()
    return features


def har_forecast(realised: np.ndarray) -> np.ndarray:
    size = len(realised)
    features = har_features(realised)
    forecast = np.full(size, np.nan)
    known = np.isfinite(features).all(axis=1)
    for split in range(FEWEST_HAR, size, REFIT_SESSIONS):
        rows = np.flatnonzero(known[: split - 1] & np.isfinite(realised[1:split]))
        if len(rows) < FEWEST_HAR_ROWS:
            continue
        design = sm.add_constant(features[rows], has_constant="add")
        beta = sm.OLS(realised[rows + 1], design).fit().params
        for place in range(split, min(split + REFIT_SESSIONS, size)):
            if known[place - 1]:
                forecast[place] = beta[0] + features[place - 1] @ beta[1:]
    return np.where(forecast > 0, forecast, np.nan)
