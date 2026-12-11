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
