import numpy as np
from scipy import stats

LEVEL = 0.95


def mean_interval(values: np.ndarray) -> tuple[float | None, ...]:
    if len(values) == 0 or np.isnan(values).any():
        return None, None, None
    mean = float(values.mean())
    if len(values) < 2:
        return mean, None, None
    scale = values.std(ddof=1) / np.sqrt(len(values))
    half = float(stats.t.ppf((1 + LEVEL) / 2, len(values) - 1) * scale)
    return mean, mean - half, mean + half


def clustered(values: np.ndarray, days) -> tuple[float, float | None, int]:
    mean = float(values.mean())
    _, groups = np.unique(np.asarray(days, dtype=object), return_inverse=True)
    count = int(groups.max()) + 1
    if count < 2:
        return mean, None, count
    sums = np.bincount(groups, weights=values - mean)
    variance = count / (count - 1) * float((sums**2).sum()) / len(values) ** 2
    return mean, variance, count


def day_interval(values, days) -> tuple[float | None, ...]:
    found = np.asarray(values, dtype=np.float64)
    if len(found) == 0 or np.isnan(found).any():
        return None, None, None
    mean, variance, count = clustered(found, days)
    if variance is None:
        return mean, None, None
    half = float(stats.t.ppf((1 + LEVEL) / 2, count - 1) * np.sqrt(variance))
    return mean, mean - half, mean + half


def day_difference(first, first_days, second, second_days) -> tuple:
    one = np.asarray(first, dtype=np.float64)
    two = np.asarray(second, dtype=np.float64)
    if len(one) == 0 or len(two) == 0 or np.isnan(one).any() or np.isnan(two).any():
        return None, None, None
    (left_mean, left, left_days) = clustered(one, first_days)
    (right_mean, right, right_days) = clustered(two, second_days)
    value = left_mean - right_mean
    if left is None or right is None:
        return value, None, None
    spread = float(np.sqrt(left + right))
    if spread == 0:
        return value, value, value
    freedom = (left + right) ** 2 / (
        left**2 / (left_days - 1) + right**2 / (right_days - 1)
    )
    half = float(stats.t.ppf((1 + LEVEL) / 2, freedom) * spread)
    return value, value - half, value + half
