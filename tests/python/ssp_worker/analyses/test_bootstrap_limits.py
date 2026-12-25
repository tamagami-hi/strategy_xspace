import math

import numpy as np
import pytest
from builders import daily_view

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.bootstrap_interval import interval, quantile
from ssp_worker.analyses.scorecard import compute

NETS = [5000, 4000, -1000, 3000, 2000, 6000, 0, 0, 4500, 3500, 2500, -500]
ALMOST_FLAT = [1000] * 11 + [2000]
HELD = {"capital": 10_000_000, "sessions": 250.0}
REPS = {"reps": 2000}


def seeded():
    return Seeded("1", np.random.default_rng(1))


def items_of(nets=NETS, **record):
    return compute(daily_view(nets, **(HELD | record)), seeded(), REPS)


@pytest.mark.parametrize("level", [0.0, 0.025, 0.31, 0.5, 0.975, 1.0])
def test_a_quantile_of_finite_values_is_numpy_s_linear_one(level):
    values = np.sort(np.random.default_rng(3).normal(size=101))
    assert quantile(values, level) == pytest.approx(np.percentile(values, 100 * level))


def test_a_quantile_that_falls_among_the_infinite_resamples_is_infinite():
    values = np.array([-math.inf, 1.0, 2.0, 3.0, math.inf, math.inf])
    assert quantile(values, 1.0) == math.inf
    assert quantile(values, 0.9) == math.inf
    assert quantile(values, 0.7) == math.inf
    assert quantile(values, 0.1) == -math.inf
    assert quantile(values, 0.4) == pytest.approx(2.0)


def test_an_undefined_replicate_is_left_out_and_one_at_infinity_is_kept():
    values = np.array([1.0, 2.0, np.nan, np.inf, 3.0, 4.0])
    found, method, defined = interval(values, 2.5, np.array([np.nan, 1.0]))
    assert defined == 5
    assert method == "percentile"
    assert found[0] == pytest.approx(1.1)
    assert found[1] == math.inf


def test_resamples_whose_days_do_not_vary_leave_the_sharpe_unbounded_above():
    output = items_of(ALMOST_FLAT)
    found = output.items["scorecard.sharpe"]
    assert np.isfinite(found["value"])
    assert found["ci"] is None
    low, high = found["params"]["bounds"]
    assert high is None and math.isfinite(low)
    assert "unbounded above" in found["params"]["unbounded"]
    rows = {row["metric"]: row for row in output.tables["scorecard"].to_pylist()}
    assert rows["sharpe"]["high"] is None
    assert rows["sharpe"]["low"] == low


def test_a_bounded_interval_keeps_its_ci_and_no_open_bound():
    found = items_of().items["scorecard.sharpe"]
    assert found["ci"] is not None
    assert "bounds" not in found["params"]
