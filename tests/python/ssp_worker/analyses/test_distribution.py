import json
import math

import numpy as np
import pytest
from builders import daily_view, day_row, session_dates, view_of
from conftest import RESULTS
from scipy import stats

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.dependence import box_lags, lags_for
from ssp_worker.analyses.dependence import compute as dependence
from ssp_worker.analyses.distribution import compute as distribution
from ssp_worker.inputs import read_view
from ssp_worker.report import figure_spec

NETS = json.loads((RESULTS.parent / "series" / "series.json").read_text())["daily_pnl"]
NONE = Seeded("1", np.random.default_rng(1))
SHAPIRO = "distribution.shapiro_wilk"
ANDERSON = "distribution.anderson_darling"
LJUNG_BOX = "dependence.ljung_box"


def active():
    return np.array([net for net in NETS if net != 0], dtype=float)


def royston_w(values):
    ordered = np.sort(values)
    size = len(ordered)
    m = stats.norm.ppf((np.arange(1, size + 1) - 0.375) / (size + 0.25))
    total = m @ m
    u = 1 / math.sqrt(size)
    c = m / math.sqrt(total)
    last = c[-1] + 0.221157 * u - 0.147981 * u**2 - 2.071190 * u**3
    last += 4.434685 * u**4 - 2.706056 * u**5
    before = c[-2] + 0.042981 * u - 0.293762 * u**2 - 1.752461 * u**3
    before += 5.682633 * u**4 - 3.582633 * u**5
    phi = (total - 2 * m[-1] ** 2 - 2 * m[-2] ** 2) / (1 - 2 * last**2 - 2 * before**2)
    weights = m / math.sqrt(phi)
    weights[-1], weights[-2], weights[0], weights[1] = last, before, -last, -before
    spread = ((ordered - ordered.mean()) ** 2).sum()
    return (weights @ ordered) ** 2 / spread


def anderson_a2(values):
    ordered = np.sort(values)
    size = len(ordered)
    z = (ordered - ordered.mean()) / ordered.std(ddof=1)
    i = np.arange(1, size + 1)
    logs = stats.norm.logcdf(z) + stats.norm.logsf(z[::-1])
    return -size - ((2 * i - 1) * logs).sum() / size


def plain_acf(values, lag):
    centred = values - values.mean()
    return (centred[lag:] * centred[: len(values) - lag]).sum() / (centred**2).sum()


def durbin_levinson(rho, order):
    phi = np.zeros((order + 1, order + 1))
    phi[1, 1] = rho[1]
    for k in range(2, order + 1):
        top = rho[k] - sum(phi[k - 1, j] * rho[k - j] for j in range(1, k))
        bottom = 1 - sum(phi[k - 1, j] * rho[j] for j in range(1, k))
        phi[k, k] = top / bottom
        for j in range(1, k):
            phi[k, j] = phi[k - 1, j] - phi[k, k] * phi[k - 1, k - j]
    return [phi[k, k] for k in range(1, order + 1)]


def test_shapiro_wilk_is_royston_s_statistic_on_the_active_days():
    found = distribution(daily_view(NETS), NONE, {}).items[SHAPIRO]
    assert found["n"] == len(active())
    assert found["params"]["statistic"] == pytest.approx(royston_w(active()), abs=2e-3)
    assert found["value"] < 0.001


def test_anderson_darling_is_the_a2_sum_on_the_active_days():
    found = distribution(daily_view(NETS), NONE, {}).items[ANDERSON]
    assert found["params"]["statistic"] == pytest.approx(
        anderson_a2(active()), rel=1e-9
    )
    assert found["params"]["p_value"].startswith("interpolated")


def test_a_normal_sample_is_not_rejected_and_flat_days_are_left_out():
    sample = stats.norm.ppf((np.arange(1, 41) - 0.5) / 40) * 1000
    with_flat_days = [0.0] * 40 + sample.tolist()
    items = distribution(daily_view(with_flat_days), NONE, {}).items
    assert items[SHAPIRO]["n"] == 40
    assert items[SHAPIRO]["value"] > 0.5


def test_the_qq_table_is_every_active_day_in_order_against_normal_quantiles():
    output = distribution(daily_view(NETS), NONE, {})
    table = output.tables["distribution_qq"]
    assert table.column("ordered").to_pylist() == np.sort(active()).tolist()
    theoretical = np.array(table.column("theoretical").to_pylist())
    assert (np.diff(theoretical) > 0).all()
    assert theoretical.mean() == pytest.approx(0, abs=1e-12)


def test_the_normal_curve_has_the_area_of_the_bars():
    output = distribution(daily_view(NETS), NONE, {})
    spec = figure_spec(output.figures["distribution_histogram"])
    bars, curve = spec["data"]
    assert sum(bars["y"]) == len(active())
    area = np.trapezoid(curve["y"], curve["x"])
    assert area == pytest.approx(len(active()) * bars["width"], rel=0.1)


def test_the_qq_figure_is_in_rupees_with_a_line_through_the_points():
    output = distribution(daily_view(NETS), NONE, {})
    points, line = figure_spec(output.figures["distribution_qq"])["data"]
    assert points["y"] == (np.sort(active()) / 100).tolist()
    fit = np.polyfit(points["x"], points["y"], 1)
    assert line["y"][0] == pytest.approx(fit[0] * points["x"][0] + fit[1], rel=1e-9)


@pytest.mark.parametrize(
    ("nets", "reason"),
    [
        ([100, -50, 25], "fewer than 8 active days"),
        ([100] * 12, "the active days do not vary"),
    ],
)
def test_too_little_to_test_is_null_with_its_reason(nets, reason):
    output = distribution(daily_view(nets), NONE, {})
    assert output.items[SHAPIRO]["value"] is None
    assert output.items[ANDERSON]["params"]["reason"] == reason
    assert output.tables == {} and output.figures == {}


def unknown_view():
    when = session_dates(20)
    rows = [day_row(day, 100 + index) for index, day in enumerate(when[:-1])]
    return view_of(rows + [day_row(when[-1], None, net_pnl=None)])


def test_an_unknown_day_leaves_the_tests_null():
    assert distribution(unknown_view(), NONE, {}).items[SHAPIRO]["value"] is None
    assert dependence(unknown_view(), NONE, {}).items[LJUNG_BOX]["value"] is None


def test_each_correlation_is_the_plain_sum_over_every_session_day():
    values = np.array(NETS, dtype=float)
    output = dependence(daily_view(NETS), NONE, {})
    rows = output.tables["dependence"].to_pylist()
    assert len(rows) == 20
    for row in rows:
        assert row["acf"] == pytest.approx(plain_acf(values, row["lag"]), abs=1e-12)
    assert output.items["dependence.acf_1"]["value"] == pytest.approx(
        plain_acf(values, 1), abs=1e-12
    )


def test_the_partial_correlations_are_durbin_levinson_s():
    values = np.array(NETS, dtype=float)
    rho = [1.0] + [plain_acf(values, lag) for lag in range(1, 21)]
    rows = dependence(daily_view(NETS), NONE, {}).tables["dependence"].to_pylist()
    assert [row["pacf"] for row in rows] == pytest.approx(
        durbin_levinson(rho, 20), abs=1e-9
    )


def test_ljung_box_is_q_over_ln_n_lags_against_chi_squared():
    values = np.array(NETS, dtype=float)
    size = len(values)
    lags = math.ceil(math.log(size))
    q = (
        size
        * (size + 2)
        * sum(plain_acf(values, k) ** 2 / (size - k) for k in range(1, lags + 1))
    )
    found = dependence(daily_view(NETS), NONE, {}).items[LJUNG_BOX]
    assert found["params"]["lags"] == lags == 5
    assert found["params"]["statistic"] == pytest.approx(q, rel=1e-9)
    assert found["value"] == pytest.approx(stats.chi2.sf(q, lags), rel=1e-9)


def test_dependence_is_detected_in_a_persistent_series():
    shocks = np.random.default_rng(3).normal(size=120) * 1000
    series = [0.0]
    for shock in shocks:
        series.append(0.7 * series[-1] + shock)
    found = dependence(daily_view(series[1:]), NONE, {}).items
    assert found[LJUNG_BOX]["value"] < 0.001
    assert found["dependence.acf_1"]["value"] > 0.5


def test_the_lag_counts_keep_the_estimates_defined():
    assert lags_for(10) == 4
    assert lags_for(68) == 20
    assert box_lags(10) == 3


def test_its_figures_show_the_band_and_the_item_states_pi():
    output = dependence(daily_view(NETS), NONE, {})
    band = 1.96 / math.sqrt(len(NETS))
    spec = figure_spec(output.figures["dependence_acf"])
    assert [shape["y0"] for shape in spec["layout"]["shapes"]] == [band, -band]
    figure_spec(output.figures["dependence_pacf"])
    flat = sum(1 for net in NETS if net == 0)
    pi = 1 - flat / len(NETS)
    assert output.items[LJUNG_BOX]["params"]["pi"] == pytest.approx(pi)


@pytest.mark.parametrize(
    ("nets", "reason"),
    [([1, 2, 3], "fewer than 10 days"), ([0] * 30, "the days do not vary")],
)
def test_too_little_for_a_correlation_is_null_with_its_reason(nets, reason):
    output = dependence(daily_view(nets), NONE, {})
    assert output.items[LJUNG_BOX]["value"] is None
    assert output.items["dependence.pacf_1"]["params"]["reason"] == reason
    assert output.tables == {} and output.figures == {}


def test_the_fixture_view_is_too_short_for_both(folder):
    view = read_view(folder)
    assert distribution(view, NONE, {}).items[SHAPIRO]["value"] is None
    assert dependence(view, NONE, {}).items[LJUNG_BOX]["value"] is None
