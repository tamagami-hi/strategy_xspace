import math

import numpy as np
import pytest
from builders import daily_view

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.bootstrap import compute
from ssp_worker.analyses.bootstrap_interval import at_limits, interval, quantile
from ssp_worker.report import figure_spec

NETS = [5000, 4000, -1000, 3000, 2000, 6000, 0, 0, 4500, 3500, 2500, -500]
ONE_LOSS = [5000, 4000, -1000, 3000, 2000, 6000, 0, 0, 4500, 3500, 2500, 500]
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


def test_a_resample_with_a_win_and_no_loss_has_an_infinite_profit_factor():
    drawn = {
        "profit_factor": np.array([2.0, np.nan, np.nan]),
        "avg_win": np.array([300.0, 250.0, np.nan]),
        "avg_loss": np.array([-150.0, np.nan, np.nan]),
        "sharpe": np.array([1.0, 2.0, 0.5]),
        "min_trl": np.array([40.0, 12.0, 90.0]),
    }
    limited = at_limits(drawn)
    assert limited["profit_factor"].tolist()[:2] == [2.0, math.inf]
    assert math.isnan(limited["profit_factor"][2])
    assert drawn["profit_factor"][1] != drawn["profit_factor"][1]


def test_a_resample_whose_sharpe_is_not_above_zero_needs_an_endless_record():
    drawn = {
        "profit_factor": np.array([2.0, 2.0, 2.0]),
        "avg_win": np.array([1.0, 1.0, 1.0]),
        "avg_loss": np.array([-1.0, -1.0, -1.0]),
        "sharpe": np.array([1.0, 0.0, -0.4]),
        "min_trl": np.array([40.0, np.nan, np.nan]),
    }
    assert at_limits(drawn)["min_trl"].tolist() == [40.0, math.inf, math.inf]


def test_resamples_with_no_losing_trade_leave_the_profit_factor_unbounded_above():
    output = items_of(ONE_LOSS)
    found = output.items["bootstrap.profit_factor"]
    assert found["value"] == pytest.approx(31_000 / 1_000, rel=1e-12)
    assert found["params"]["interval"] == "percentile"
    assert found["ci"] is None
    low, high = found["params"]["bounds"]
    assert low > 0 and high is None
    assert found["params"]["infinite"] > 0.025 * 2000
    assert found["params"]["replicates"] == 2000 - found["params"]["undefined"]
    assert "unbounded above" in found["params"]["unbounded"]
    assert "+∞" in found["params"]["resamples"]


def test_an_unbounded_interval_is_a_null_in_the_table_and_draws_its_finite_bound():
    output = items_of(ONE_LOSS)
    rows = {row["metric"]: row for row in output.tables["bootstrap"].to_pylist()}
    calmar = output.items["bootstrap.calmar"]
    assert calmar["params"]["bounds"][1] is None
    assert rows["calmar"]["high"] is None
    assert rows["calmar"]["low"] == calmar["params"]["bounds"][0]
    spec = figure_spec(output.figures["bootstrap_calmar"])
    assert len(spec["layout"]["shapes"]) == 2
    assert all(math.isfinite(shape["x0"]) for shape in spec["layout"]["shapes"])


def test_infinite_resamples_are_ordered_above_the_finite_ones_under_bca():
    found = items_of().items["bootstrap.profit_factor"]
    assert found["params"]["interval"] == "bca"
    assert found["params"]["infinite"] == 118
    assert found["ci"] == pytest.approx([6.0593, 70.0], abs=1e-4)


def test_a_bounded_interval_keeps_its_ci_and_counts_no_infinite_resample():
    found = items_of().items["bootstrap.net_pnl"]
    assert found["ci"] is not None
    assert found["params"]["infinite"] == 0
    assert found["params"]["undefined"] == 0
    assert "bounds" not in found["params"]


@pytest.mark.parametrize(("metric", "leans"), [("psr_0", "low"), ("min_trl", "high")])
def test_a_constant_resample_left_out_of_a_sharpe_figure_names_its_bias(metric, leans):
    said = items_of().items[f"bootstrap.{metric}"]["params"]["resamples"]
    assert "kurtosis" in said
    assert f"leans {leans}" in said
