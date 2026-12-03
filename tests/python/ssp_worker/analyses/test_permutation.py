import itertools
import math
import tracemalloc

import numpy as np
import pytest

from ssp_worker.analyses.permutation import REPS, sign_flip

TWELVE = [
    412_350,
    -198_700,
    0,
    251_900,
    -87_500,
    0,
    523_000,
    166_450,
    -301_200,
    98_000,
    12_500,
    -45_000,
]


def exact_p(values):
    observed = sum(values)
    flips = itertools.product((1, -1), repeat=len(values))
    sums = [sum(sign * value for sign, value in zip(signs, values)) for signs in flips]
    return sum(1 for total in sums if total >= observed) / len(sums)


def every_flip_p(values):
    values = np.asarray(values, dtype=np.int64)
    n = len(values)
    codes = np.arange(2**n, dtype=np.int64)[:, None]
    signs = 1 - 2 * ((codes >> np.arange(n)) & 1)
    sums = signs @ values
    return np.count_nonzero(sums >= values.sum()) / 2**n


def test_with_no_more_flips_than_reps_it_is_the_exact_test_over_all_2_to_the_n():
    p, null = sign_flip(TWELVE, REPS, np.random.default_rng(1))
    assert len(null) == 2**12
    assert p == exact_p(TWELVE) == 700 / 4096


def test_with_more_flips_than_reps_it_is_within_sampling_error_of_every_flip():
    values = TWELVE + [61_000, -12_750, 233_100, -98_000]
    exact = every_flip_p(values)
    p, null = sign_flip(values, REPS, np.random.default_rng(2))
    assert len(null) == REPS
    error = math.sqrt(exact * (1 - exact) / REPS)
    assert abs(p - exact) < 4 * error + 1 / (REPS + 1)
    assert p > 1 / (REPS + 1)


def test_the_randomised_p_value_counts_the_observed_series_among_the_flips():
    values = [100] * 20
    p, _ = sign_flip(values, REPS, np.random.default_rng(3))
    assert p == 1 / (REPS + 1)


def test_a_flat_series_has_every_flip_at_its_mean():
    p, null = sign_flip([0, 0, 0, 0], REPS, np.random.default_rng(4))
    assert p == 1.0
    assert set(null.tolist()) == {0.0}


def test_the_same_seed_draws_the_same_null_and_another_seed_another():
    values = TWELVE * 2
    first = sign_flip(values, REPS, np.random.default_rng(5))
    again = sign_flip(values, REPS, np.random.default_rng(5))
    other = sign_flip(values, REPS, np.random.default_rng(6))
    assert first[0] == again[0]
    assert np.array_equal(first[1], again[1])
    assert not np.array_equal(first[1], other[1])


@pytest.mark.parametrize("values", [[], [None, 1], [5, None]])
def test_an_empty_series_or_an_unknown_day_has_no_p_value(values):
    assert sign_flip(values, REPS, np.random.default_rng(7)) == (None, None)


def test_a_long_series_is_flipped_in_batches_not_all_at_once():
    values = (TWELVE * 60)[:680]
    tracemalloc.start()
    sign_flip(values, REPS, np.random.default_rng(8))
    _, peak = tracemalloc.get_traced_memory()
    tracemalloc.stop()
    assert peak < 64 * 2**20


def test_on_a_skewed_p_and_l_with_a_zero_mean_it_rejects_more_than_its_nominal_size():
    rng = np.random.default_rng(20261203)
    samples, rejected = 1_500, 0
    for _ in range(samples):
        days = np.where(rng.random(63) < 0.9, 1.0, -9.0).tolist()
        p, _ = sign_flip(days, 199, rng)
        rejected += p <= 0.05
    assert rejected / samples > 0.09


def test_its_item_says_what_it_assumes_and_how_far_its_size_strays():
    from builders import daily_view

    from ssp_worker.analyses.base import Seeded
    from ssp_worker.analyses.permutation import compute

    found = compute(
        daily_view(TWELVE), Seeded("1", np.random.default_rng(1)), {}
    ).items["permutation.p_value"]
    reading = found["params"].get("reading", "")
    assert "symmetric about zero" in reading and "independent" in reading
    assert "Bahadur–Savage" in reading
    assert "12.2% of the time at a nominal 5%" in reading
    assert "Monte Carlo estimate" in reading and "2^n" in reading
    assert "is exact under that null;" not in reading
    assert "p = 1" in reading
