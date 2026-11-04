from dataclasses import dataclass

import numpy as np
from scipy import stats

BURN_IN = 20
EXPECTED_RUN = 60
RECENT = 5
PRIOR_KAPPA = 1.0
PRIOR_ALPHA = 1.0


@dataclass(frozen=True)
class Prior:
    mean: float
    kappa: float
    alpha: float
    beta: float


def run_length_posterior(values: np.ndarray, hazard: float, prior: Prior) -> np.ndarray:
    size = len(values)
    posterior = np.zeros((size + 1, size + 1))
    posterior[0, 0] = 1.0
    mean = np.array([prior.mean])
    kappa = np.array([prior.kappa])
    alpha = np.array([prior.alpha])
    beta = np.array([prior.beta])
    for step, value in enumerate(values, start=1):
        scale = np.sqrt(beta * (kappa + 1) / (alpha * kappa))
        density = stats.t.pdf(value, 2 * alpha, mean, scale)
        weighted = posterior[step - 1, :step] * density
        posterior[step, 1 : step + 1] = weighted * (1 - hazard)
        posterior[step, 0] = weighted.sum() * hazard
        posterior[step] /= posterior[step].sum()
        beta = beta + kappa * (value - mean) ** 2 / (2 * (kappa + 1))
        mean = (kappa * mean + value) / (kappa + 1)
        kappa = kappa + 1
        alpha = alpha + 0.5
        mean = np.concatenate([[prior.mean], mean])
        kappa = np.concatenate([[prior.kappa], kappa])
        alpha = np.concatenate([[prior.alpha], alpha])
        beta = np.concatenate([[prior.beta], beta])
    return posterior[1:]


def prior_from(burn_in: np.ndarray) -> Prior | None:
    variance = float(burn_in.var(ddof=1))
    if variance <= 0:
        return None
    return Prior(
        float(burn_in.mean()), PRIOR_KAPPA, PRIOR_ALPHA, PRIOR_ALPHA * variance
    )


def recent_change(posterior: np.ndarray) -> np.ndarray:
    return posterior[:, :RECENT].sum(axis=1)


def likeliest_run(posterior: np.ndarray) -> np.ndarray:
    return posterior.argmax(axis=1)


def causal_breaks(values: np.ndarray) -> np.ndarray | None:
    if len(values) <= BURN_IN:
        return None
    prior = prior_from(values[:BURN_IN])
    if prior is None:
        return None
    return run_length_posterior(values[BURN_IN:], 1 / EXPECTED_RUN, prior)
