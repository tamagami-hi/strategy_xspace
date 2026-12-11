import math
from dataclasses import dataclass
from datetime import date

import numpy as np
from arch import arch_model

from ssp_worker.series import Market

REFIT_SESSIONS = 20
FEWEST_RETURNS = 60
FEWEST_HISTORY = 20
PERCENT = 100.0


@dataclass(frozen=True)
class Returns:
    dates: tuple[date, ...]
    values: np.ndarray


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


def fit(values: np.ndarray, split: int):
    built = arch_model(
        values, mean="Constant", vol="GARCH", p=1, q=1, dist="normal", rescale=False
    )
    return built.fit(last_obs=split, disp="off", show_warning=False)


def forecast_variance(returns: Returns) -> np.ndarray:
    values = returns.values
    size = len(values)
    variance = np.full(size, np.nan)
    for split in range(FEWEST_RETURNS, size, REFIT_SESSIONS):
        result = fit(values, split)
        if result.convergence_flag != 0:
            continue
        stop = min(split + REFIT_SESSIONS, size)
        path = result.forecast(horizon=1, start=split - 1, reindex=False)
        variance[split:stop] = path.variance.to_numpy()[: stop - split, 0]
    return variance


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
