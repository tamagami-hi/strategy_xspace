import json
import math

import numpy as np
import pytest
from builders import daily_view, day_row, session_dates, view_of
from conftest import RESULTS
from scipy import stats

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.stability import WINDOW, compute, cusum_path
from ssp_worker.inputs import read_view
from ssp_worker.report import figure_spec

NETS = json.loads((RESULTS.parent / "series" / "series.json").read_text())["daily_pnl"]
NONE = Seeded("1", np.random.default_rng(1))
CAPITAL = 5_000_000
SESSIONS = 248.0
ADF, KPSS, CUSUM = "stability.adf", "stability.kpss", "stability.cusum"


def values():
    return np.array(NETS, dtype=float)


def dickey_fuller_t(series):
    change, lagged = np.diff(series), series[:-1]
    design = np.column_stack([np.ones(len(lagged)), lagged])
    beta, *_ = np.linalg.lstsq(design, change, rcond=None)
    residuals = change - design @ beta
    variance = residuals @ residuals / (len(change) - 2)
    cov = variance * np.linalg.inv(design.T @ design)
    return beta[1] / math.sqrt(cov[1, 1])


def kpss_eta(series, lags):
    residuals = series - series.mean()
    size = len(series)
    partial = np.cumsum(residuals)
    long_run = residuals @ residuals / size
    for lag in range(1, lags + 1):
        weight = 1 - lag / (lags + 1)
        long_run += 2 * weight * (residuals[lag:] @ residuals[:-lag]) / size
    return (partial @ partial) / (size**2 * long_run)


def test_with_no_lag_chosen_adf_is_the_plain_dickey_fuller_regression():
    found = compute(daily_view(NETS), NONE, {}).items[ADF]
    assert found["params"]["lags"] == 0
    assert found["params"]["statistic"] == pytest.approx(
        dickey_fuller_t(values()), rel=1e-9
    )
    assert found["value"] < 0.01


def test_a_random_walk_does_not_reject_a_unit_root():
    walk = np.cumsum(np.random.default_rng(6).normal(size=120) * 1000)
    assert compute(daily_view(walk.tolist()), NONE, {}).items[ADF]["value"] > 0.05


def test_kpss_is_eta_with_bartlett_weights_over_its_lags():
    found = compute(daily_view(NETS), NONE, {}).items[KPSS]
    lags = found["params"]["lags"]
    assert found["params"]["statistic"] == pytest.approx(
        kpss_eta(values(), lags), rel=1e-9
    )
    assert found["params"]["p_value"].startswith("from a table")


def test_a_drifting_edge_rejects_a_stationary_level():
    drift = np.linspace(-5_000, 5_000, 120)
    noise = np.random.default_rng(8).normal(size=120) * 300
    found = compute(daily_view((drift + noise).tolist()), NONE, {}).items[KPSS]
    assert found["value"] == pytest.approx(0.01)


def test_cusum_is_the_scaled_supremum_against_the_brownian_bridge():
    residuals = values() - values().mean()
    sup = np.abs(np.cumsum(residuals)).max()
    sup /= residuals.std(ddof=1) * math.sqrt(len(NETS))
    found = compute(daily_view(NETS), NONE, {}).items[CUSUM]
    assert found["params"]["statistic"] == pytest.approx(sup, rel=1e-9)
    assert found["value"] == pytest.approx(stats.kstwobign.sf(sup), rel=1e-6)


def test_a_broken_mean_is_seen_by_the_cusum_and_a_stable_one_is_not():
    noise = np.random.default_rng(2).normal(size=120) * 1000
    broken = noise + np.where(np.arange(120) < 60, 1500.0, -1500.0)
    assert compute(daily_view(broken.tolist()), NONE, {}).items[CUSUM]["value"] < 0.01
    assert compute(daily_view(noise.tolist()), NONE, {}).items[CUSUM]["value"] > 0.05


def test_the_cusum_path_ends_at_zero_and_peaks_at_the_statistic():
    path = cusum_path(values())
    found = compute(daily_view(NETS), NONE, {}).items[CUSUM]
    assert path[-1] == pytest.approx(0, abs=1e-9)
    assert np.abs(path).max() == pytest.approx(found["params"]["statistic"], rel=1e-9)


def test_each_rolling_row_is_the_window_ending_on_its_day():
    view = daily_view(NETS, capital=CAPITAL, sessions=SESSIONS)
    rows = compute(view, NONE, {}).tables["stability_rolling"].to_pylist()
    assert len(rows) == len(NETS) - WINDOW + 1
    for offset in (0, 7, len(rows) - 1):
        window = values()[offset : offset + WINDOW]
        assert rows[offset]["mean"] == pytest.approx(window.mean(), rel=1e-12)
        assert rows[offset]["volatility"] == pytest.approx(
            window.std(ddof=1), rel=1e-12
        )
        returns = window / CAPITAL
        sharpe = returns.mean() / returns.std(ddof=1) * math.sqrt(SESSIONS)
        assert rows[offset]["sharpe"] == pytest.approx(sharpe, rel=1e-9)
    assert rows[0]["date"] == session_dates(WINDOW)[-1]


def test_the_rolling_sharpe_takes_the_rate_off_as_the_plan_s_excess_return():
    rate = [{"id": 1, "effective_from": "2025-01-01", "rate_ppb": 55_000_000}]
    view = daily_view(NETS, capital=CAPITAL, sessions=SESSIONS, rates=rate)
    first = compute(view, NONE, {}).tables["stability_rolling"].to_pylist()[0]
    excess = values()[:WINDOW] / CAPITAL - 0.055 / SESSIONS
    expected = excess.mean() / excess.std(ddof=1) * math.sqrt(SESSIONS)
    assert first["sharpe"] == pytest.approx(expected, rel=1e-9)


def test_without_capital_the_rolling_sharpe_is_null_and_not_drawn():
    output = compute(daily_view(NETS, sessions=SESSIONS), NONE, {})
    rows = output.tables["stability_rolling"].to_pylist()
    assert {row["sharpe"] for row in rows} == {None}
    assert rows[0]["mean"] is not None
    assert "stability_sharpe" not in output.figures


def test_a_flat_window_has_no_sharpe_and_the_series_still_reads():
    nets = [0] * WINDOW + NETS
    view = daily_view(nets, capital=CAPITAL, sessions=SESSIONS)
    rows = compute(view, NONE, {}).tables["stability_rolling"].to_pylist()
    assert rows[0]["sharpe"] is None
    assert rows[-1]["sharpe"] is not None


def test_a_constant_earning_window_has_no_sharpe_rather_than_an_infinite_one():
    view = daily_view([100] * WINDOW + NETS, capital=CAPITAL, sessions=SESSIONS)
    output = compute(view, NONE, {})
    assert output.tables["stability_rolling"].to_pylist()[0]["sharpe"] is None
    assert figure_spec(output.figures["stability_sharpe"])["data"][0]["y"][0] is None


def test_every_figure_validates_and_the_band_is_drawn():
    view = daily_view(NETS, capital=CAPITAL, sessions=SESSIONS)
    output = compute(view, NONE, {})
    assert set(output.figures) == {
        "stability_rolling",
        "stability_cusum",
        "stability_sharpe",
    }
    specs = {name: figure_spec(figure) for name, figure in output.figures.items()}
    levels = [shape["y0"] for shape in specs["stability_cusum"]["layout"]["shapes"]]
    assert levels == [1.36, -1.36]
    rolling = specs["stability_rolling"]["data"][0]
    assert rolling["y"][0] == pytest.approx(values()[:WINDOW].mean() / 100)


@pytest.mark.parametrize(
    ("nets", "reason"),
    [([1, 2, 3], "fewer than 20 days"), ([0] * 30, "the days do not vary")],
)
def test_too_little_to_test_is_null_with_its_reason(nets, reason):
    output = compute(daily_view(nets), NONE, {})
    assert output.items[ADF]["value"] is None
    assert output.items[CUSUM]["params"]["reason"] == reason
    assert output.tables == {} and output.figures == {}


def test_an_unknown_day_leaves_the_tests_null():
    when = session_dates(25)
    rows = [day_row(day, 100 + index) for index, day in enumerate(when[:-1])]
    view = view_of(rows + [day_row(when[-1], None, net_pnl=None)])
    assert compute(view, NONE, {}).items[KPSS]["value"] is None


def test_the_fixture_view_is_too_short(folder):
    assert compute(read_view(folder), NONE, {}).items[ADF]["value"] is None
