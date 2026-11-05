"""Write deflated.json: the deflated Sharpe ratio's inputs and values on series.json.

Run from the repository root, with the worker's environment:

    python/.venv/bin/python tests/fixtures/validation/deflated.py

A direct transcription of the validation reference's formulas in NumPy and
SciPy: the moments are scipy.stats', the quantiles scipy.stats.norm's and the
correlations numpy.corrcoef's, so nothing here is the Rust's arithmetic. N is
given twice, the matrix's own 12 and a family of 40 that has tried more.
`flat_family` adds two trials that never traded: each is a Sharpe ratio of 0 in
the variance and counts in N, and neither has a correlation (VAL-5).
"""

from __future__ import annotations

import json
import math
from datetime import date
from pathlib import Path

import numpy as np
from scipy import stats

HERE = Path(__file__).resolve().parent
EULER_GAMMA = 0.5772156649015329
DAYS_PER_YEAR = 365.25
FAMILIES = (12, 40)
FLAT_TRIALS = 2


def expected_max(trials: float) -> float:
    return (1 - EULER_GAMMA) * stats.norm.ppf(1 - 1 / trials) + EULER_GAMMA * (
        stats.norm.ppf(1 - 1 / (trials * math.e))
    )


def main() -> None:
    fixture = json.loads((HERE / "series.json").read_text(encoding="utf-8"))
    series = np.array(fixture["trials"], dtype=np.float64)
    dates = [date.fromisoformat(day) for day in fixture["dates"]]
    trials, sessions = series.shape
    sharpes = series.mean(axis=1) / series.std(axis=1, ddof=1)
    variance = float(sharpes.var(ddof=1))
    upper = np.triu_indices(trials, k=1)
    average = float(np.corrcoef(series)[upper].mean())
    best = int(np.argmax(sharpes))
    sharpe = float(sharpes[best])
    skew = float(stats.skew(series[best]))
    kurtosis = float(stats.kurtosis(series[best], fisher=False))
    spread = 1 - skew * sharpe + (kurtosis - 1) / 4 * sharpe**2
    calendar = (dates[-1] - dates[0]).days + 1
    annual = sharpe * math.sqrt(sessions * DAYS_PER_YEAR / calendar)

    def family(size: int) -> dict[str, float]:
        effective = average + (1 - average) * size
        benchmark = math.sqrt(variance) * expected_max(effective)
        distance = (sharpe - benchmark) * math.sqrt(sessions - 1) / math.sqrt(spread)
        return {
            "trials": size,
            "effective": effective,
            "benchmark": float(benchmark),
            "deflated": float(stats.norm.cdf(distance)),
            "min_backtest_years": float((expected_max(effective) / annual) ** 2),
        }

    with_flat = np.concatenate([sharpes, np.zeros(FLAT_TRIALS)])
    flat_variance = float(with_flat.var(ddof=1))
    flat_size = trials + FLAT_TRIALS
    flat_effective = average + (1 - average) * flat_size
    flat_benchmark = math.sqrt(flat_variance) * expected_max(flat_effective)
    flat_distance = (
        (sharpe - flat_benchmark) * math.sqrt(sessions - 1) / math.sqrt(spread)
    )
    expected = {
        "flat_family": {
            "trials": flat_size,
            "variance": flat_variance,
            "effective": flat_effective,
            "benchmark": float(flat_benchmark),
            "deflated": float(stats.norm.cdf(flat_distance)),
            "min_backtest_years": float((expected_max(flat_effective) / annual) ** 2),
        },
        "sharpes": [float(value) for value in sharpes],
        "variance": variance,
        "average_correlation": average,
        "best": best,
        "annual_sharpe": annual,
        "families": [family(size) for size in FAMILIES],
    }
    path = HERE / "deflated.json"
    path.write_text(json.dumps(expected, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
