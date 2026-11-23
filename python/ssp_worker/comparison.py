from dataclasses import dataclass

import numpy as np
from arch.bootstrap import CircularBlockBootstrap, optimal_block_length

FEWEST_DAYS = 11
SIZE = 0.05
NO_ERROR = "the standard error of the difference cannot be measured on these days"


@dataclass(frozen=True)
class Comparison:
    difference: float
    standard_error: float
    p_value: float
    ci: list[float]
    block: int
    reps: int


def moments(first: np.ndarray, second: np.ndarray) -> np.ndarray:
    return np.array(
        [first.mean(), second.mean(), (first**2).mean(), (second**2).mean()]
    )


def difference(found: np.ndarray) -> float:
    a, b, c, d = found
    return a / np.sqrt(c - a**2) - b / np.sqrt(d - b**2)


def gradient(found: np.ndarray) -> np.ndarray:
    a, b, c, d = found
    first, second = (c - a**2) ** 1.5, (d - b**2) ** 1.5
    return np.array([c / first, -d / second, -a / (2 * first), b / (2 * second)])


def influence(first: np.ndarray, second: np.ndarray) -> np.ndarray:
    columns = np.column_stack([first, second, first**2, second**2])
    return columns - columns.mean(axis=0)


def quadratic_spectral(x: float) -> float:
    if x == 0:
        return 1.0
    z = 6 * np.pi * x / 5
    return 25 / (12 * np.pi**2 * x**2) * (np.sin(z) / z - np.cos(z))


def bandwidth(residuals: np.ndarray) -> float:
    numerator = denominator = 0.0
    for column in residuals.T:
        lagged, current = column[:-1], column[1:]
        rho = float(lagged @ current / (lagged @ lagged))
        variance = float(((current - rho * lagged) ** 2).mean())
        numerator += 4 * rho**2 * variance**2 / (1 - rho) ** 8
        denominator += variance**2 / (1 - rho) ** 4
    return 1.3221 * (numerator / denominator * len(residuals)) ** 0.2


def long_run_covariance(y: np.ndarray) -> np.ndarray:
    lagged, current = y[:-1], y[1:]
    slope = np.linalg.lstsq(lagged, current, rcond=None)[0].T
    residuals = current - lagged @ slope.T
    size = len(residuals)
    width = bandwidth(residuals)
    total = residuals.T @ residuals / size
    for lag in range(1, size):
        weight = quadratic_spectral(lag / width)
        cross = residuals[lag:].T @ residuals[:-lag] / size
        total = total + weight * (cross + cross.T)
    colour = np.linalg.inv(np.eye(y.shape[1]) - slope)
    return colour @ total @ colour.T


def block_covariance(y: np.ndarray, block: int) -> np.ndarray:
    count = len(y) // block
    sums = y[: count * block].reshape(count, block, -1).sum(axis=1)
    sums = sums / np.sqrt(block)
    return sums.T @ sums / count


def error_of(found: np.ndarray, covariance: np.ndarray, size: int) -> float:
    slope = gradient(found)
    return float(np.sqrt(slope @ covariance @ slope / size))


def block_length(first: np.ndarray, second: np.ndarray) -> int:
    lengths = optimal_block_length(np.column_stack([first, second]))["circular"]
    return max(1, round(float(lengths.max())))


def why_uncompared(first: np.ndarray, second: np.ndarray, names) -> str:
    size = len(first)
    if size < FEWEST_DAYS:
        return f"fewer than {FEWEST_DAYS} shared days: {size}"
    for name, series in zip(names, (first, second)):
        if np.ptp(series) == 0:
            return f"{name} does not vary over the shared days"
    return NO_ERROR


def compare(
    first: np.ndarray, second: np.ndarray, reps: int, rng: np.random.Generator
) -> Comparison | None:
    size = len(first)
    if size < FEWEST_DAYS or np.ptp(first) == 0 or np.ptp(second) == 0:
        return None
    if np.array_equal(first, second):
        return None
    found = moments(first, second)
    seen = difference(found)
    error = error_of(found, long_run_covariance(influence(first, second)), size)
    block = block_length(first, second)
    drawn = CircularBlockBootstrap(block, first, second, seed=rng)
    studentised = []
    for (one, other), _ in drawn.bootstrap(reps):
        again = moments(one, other)
        covariance = block_covariance(influence(one, other), block)
        spread = error_of(again, covariance, size)
        if np.isfinite(spread) and spread > 0:
            studentised.append(abs(difference(again) - seen) / spread)
    if not error > 0 or not studentised:
        return None
    statistics = np.array(studentised)
    distance = abs(seen) / error
    p_value = (1 + int((statistics >= distance).sum())) / (len(statistics) + 1)
    critical = float(np.quantile(statistics, 1 - SIZE))
    ci = [seen - critical * error, seen + critical * error]
    return Comparison(float(seen), error, p_value, ci, block, reps)
