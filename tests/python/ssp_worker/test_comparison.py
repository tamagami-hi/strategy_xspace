import math

import numpy as np
import pytest

from ssp_worker import comparison
from ssp_worker.comparison import (
    block_covariance,
    compare,
    difference,
    error_of,
    gradient,
    influence,
    long_run_covariance,
    moments,
    quadratic_spectral,
)


def rng(seed=1):
    return np.random.default_rng(seed)


def pair(size, rho=0.5, shift=0.0, seed=2):
    shocks = rng(seed).normal(size=(size, 2))
    first = 0.05 + shocks[:, 0]
    second = 0.05 + shift + rho * shocks[:, 0] + math.sqrt(1 - rho**2) * shocks[:, 1]
    return first, second


def test_the_difference_is_of_the_two_population_sharpe_ratios():
    first, second = pair(50)
    expected = first.mean() / first.std() - second.mean() / second.std()
    assert difference(moments(first, second)) == pytest.approx(expected, rel=1e-12)


def test_the_gradient_is_the_difference_s_own_derivative():
    point = moments(*pair(200))
    step = 1e-6
    for index in range(4):
        up, down = point.copy(), point.copy()
        up[index] += step
        down[index] -= step
        slope = (difference(up) - difference(down)) / (2 * step)
        assert gradient(point)[index] == pytest.approx(slope, rel=1e-5)


def test_the_quadratic_spectral_kernel_starts_at_one_and_decays():
    assert quadratic_spectral(0.0) == 1.0
    assert quadratic_spectral(1e-4) == pytest.approx(1.0, abs=1e-6)
    x = 1.0
    z = 6 * math.pi / 5
    expected = 25 / (12 * math.pi**2) * (math.sin(z) / z - math.cos(z))
    assert quadratic_spectral(x) == pytest.approx(expected)
    assert abs(quadratic_spectral(5.0)) < 0.05


def test_the_long_run_variance_of_an_ar_1_is_sigma_squared_over_one_minus_phi_squared():
    phi, size = 0.5, 40_000
    shocks = rng(3).normal(size=(size, 2))
    series = np.zeros((size, 2))
    for place in range(1, size):
        series[place] = phi * series[place - 1] + shocks[place]
    found = long_run_covariance(series - series.mean(axis=0))
    assert found[0, 0] == pytest.approx(1 / (1 - phi) ** 2, rel=0.1)
    assert found[0, 1] == pytest.approx(0.0, abs=0.3)


def test_under_iid_normals_the_error_is_jobson_korkie_with_memmel_s_correction():
    size, rho = 20_000, 0.5
    first, second = pair(size, rho, 0.1)
    found = moments(first, second)
    error = error_of(found, long_run_covariance(influence(first, second)), size)
    one = first.mean() / first.std()
    two = second.mean() / second.std()
    r = np.corrcoef(first, second)[0, 1]
    variance = (2 * (1 - r) + 0.5 * (one**2 + two**2 - 2 * one * two * r**2)) / size
    assert error == pytest.approx(math.sqrt(variance), rel=0.05)


def test_block_sums_estimate_the_same_covariance_for_serially_free_data():
    y = rng(5).normal(size=(30_000, 2))
    found = block_covariance(y - y.mean(axis=0), 5)
    assert found == pytest.approx(np.eye(2), abs=0.05)


def test_block_covariance_drops_the_days_past_the_last_whole_block():
    y = np.array([[1.0], [1.0], [1.0], [1.0], [100.0]])
    assert block_covariance(y, 2)[0, 0] == pytest.approx(2.0)


def test_a_series_against_itself_shows_no_difference():
    first, _ = pair(120)
    assert compare(first, first + 0.0, 99, rng()) is None


def test_a_series_against_itself_stays_none_when_rounding_leaves_an_error(monkeypatch):
    first, _ = pair(120)
    monkeypatch.setattr("ssp_worker.comparison.error_of", lambda *_: 1e-12)
    assert compare(first, first + 0.0, 99, rng()) is None


def test_an_error_that_rounds_below_zero_gives_no_comparison(monkeypatch):
    first, second = pair(120)
    real = comparison.error_of
    calls = iter([math.nan])
    monkeypatch.setattr(
        "ssp_worker.comparison.error_of",
        lambda *given: next(calls, None) or real(*given),
    )
    assert compare(first, second, 99, rng()) is None


def test_a_clear_difference_is_found_and_its_interval_excludes_zero():
    first, second = pair(600, shift=0.5)
    found = compare(first, second, 499, rng())
    assert found.difference < 0
    assert found.p_value < 0.05
    assert found.ci[1] < 0


def test_two_like_series_are_not_told_apart_at_a_short_history():
    first, second = pair(68)
    found = compare(first, second, 499, rng())
    assert found.p_value > 0.05
    assert found.ci[0] < 0 < found.ci[1]


def test_its_rejection_rate_holds_near_the_size_under_the_null():
    rejected = 0
    trials = 40
    for seed in range(trials):
        first, second = pair(120, seed=100 + seed)
        rejected += compare(first, second, 99, rng(seed)).p_value < 0.05
    assert rejected / trials <= 0.2


def test_the_same_seed_gives_the_same_comparison():
    first, second = pair(100)
    assert compare(first, second, 99, rng(4)) == compare(first, second, 99, rng(4))


@pytest.mark.parametrize(
    "series",
    [(np.arange(5.0), np.arange(5.0) + 1), (np.ones(40), np.arange(40.0))],
)
def test_too_short_or_flat_a_series_has_no_comparison(series):
    assert compare(*series, 99, rng()) is None
