from dataclasses import dataclass
from datetime import date

import numpy as np
from hmmlearn.hmm import GaussianHMM
from scipy.stats import multivariate_normal
from statsmodels.tsa.regime_switching.markov_regression import MarkovRegression

from ssp_worker.series import Market
from ssp_worker.volatility import (
    FEWEST_RETURNS,
    REFIT_SESSIONS,
    Returns,
    market_returns,
)

CALM, TURBULENT = "calm", "turbulent"
STATES = 2
HMM_ITERATIONS = 200
HMM_TOLERANCE = 1e-3
SEED_SPACE = 2**32


@dataclass(frozen=True)
class Path:
    dates: tuple[date, ...]
    predicted: np.ndarray
    filtered: np.ndarray
    fits: int
    failed: int
    fitted: dict | None
    fitted_through: date | None
    singular: int = 0

    def labels(self) -> dict:
        found = {}
        for day, chance in zip(self.dates, self.predicted[:, 1]):
            if np.isfinite(chance):
                found[day] = TURBULENT if chance > 0.5 else CALM
        return found


def forward(start, transition, log_density) -> tuple[np.ndarray, np.ndarray]:
    size = len(log_density)
    predicted = np.empty((size, STATES))
    filtered = np.empty((size, STATES))
    belief = np.asarray(start, dtype=np.float64)
    for place in range(size):
        predicted[place] = belief
        weighted = belief * np.exp(log_density[place] - log_density[place].max())
        filtered[place] = weighted / weighted.sum()
        belief = filtered[place] @ transition
    return predicted, filtered


def markov_model(values: np.ndarray) -> MarkovRegression:
    return MarkovRegression(
        values, k_regimes=STATES, trend="c", switching_variance=True
    )


def markov_path(returns: Returns) -> Path:
    values = returns.values
    size = len(values)
    predicted = np.full((size, STATES), np.nan)
    filtered = np.full((size, STATES), np.nan)
    fits = failed = 0
    fitted, through = None, None
    for split in range(FEWEST_RETURNS, size, REFIT_SESSIONS):
        model = markov_model(values[:split])
        result = model.fit(disp=False)
        fits += 1
        if not result.mle_retvals["converged"]:
            failed += 1
            continue
        named = dict(zip(model.param_names, map(float, result.params)))
        order = np.argsort([named["sigma2[0]"], named["sigma2[1]"]])
        whole = markov_model(values).filter(result.params)
        stop = min(split + REFIT_SESSIONS, size)
        predicted[split:stop] = whole.predicted_marginal_probabilities[split:stop][
            :, order
        ]
        filtered[split:stop] = whole.filtered_marginal_probabilities[split:stop][
            :, order
        ]
        durations = np.asarray(result.expected_durations)[order]
        named["expected_days_calm"] = float(durations[0])
        named["expected_days_turbulent"] = float(durations[1])
        fitted, through = named, returns.dates[split - 1]
    return Path(returns.dates, predicted, filtered, fits, failed, fitted, through)


def hmm_features(market: Market) -> tuple[tuple[date, ...], np.ndarray]:
    returns = market_returns(market)
    realised = dict(zip(market.dates, market.realised_var))
    rows = [
        (day, value, realised[day])
        for day, value in zip(returns.dates, returns.values)
        if np.isfinite(realised[day]) and realised[day] > 0
    ]
    dates = tuple(row[0] for row in rows)
    matrix = np.array([(row[1], np.log(row[2])) for row in rows]).reshape(-1, 2)
    return dates, matrix


def hmm_densities(model: GaussianHMM, features: np.ndarray) -> np.ndarray:
    return np.column_stack(
        [
            multivariate_normal.logpdf(features, model.means_[k], model.covars_[k])
            for k in range(STATES)
        ]
    )


def hmm_path(dates: tuple[date, ...], features: np.ndarray, seed: int) -> Path:
    size = len(features)
    predicted = np.full((size, STATES), np.nan)
    filtered = np.full((size, STATES), np.nan)
    fits = failed = singular = 0
    fitted, through = None, None
    for split in range(FEWEST_RETURNS, size, REFIT_SESSIONS):
        model = GaussianHMM(
            n_components=STATES,
            covariance_type="full",
            n_iter=HMM_ITERATIONS,
            tol=HMM_TOLERANCE,
            random_state=(seed + split) % SEED_SPACE,
        ).fit(features[:split])
        fits += 1
        if not model.monitor_.converged:
            failed += 1
            continue
        order = np.argsort(model.covars_[:, 0, 0])
        stop = min(split + REFIT_SESSIONS, size)
        try:
            densities = hmm_densities(model, features[:stop])
        except np.linalg.LinAlgError:
            failed += 1
            singular += 1
            continue
        ahead, seen = forward(model.startprob_, model.transmat_, densities)
        predicted[split:stop] = ahead[split:stop][:, order]
        filtered[split:stop] = seen[split:stop][:, order]
        fitted = {
            "return_mean_calm": float(model.means_[order[0], 0]),
            "return_mean_turbulent": float(model.means_[order[1], 0]),
            "return_variance_calm": float(model.covars_[order[0], 0, 0]),
            "return_variance_turbulent": float(model.covars_[order[1], 0, 0]),
            "stay_calm": float(model.transmat_[order[0], order[0]]),
            "stay_turbulent": float(model.transmat_[order[1], order[1]]),
        }
        through = dates[split - 1]
    return Path(dates, predicted, filtered, fits, failed, fitted, through, singular)
