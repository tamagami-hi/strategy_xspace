import math
from types import SimpleNamespace

import numpy as np
import pytest
from arch import arch_model
from builders import daily_view, fixed_market, fixed_series
from scipy import stats

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.clustering import compute
from ssp_worker.report import figure_spec
from ssp_worker.series import market_of
from ssp_worker.volatility import (
    FEWEST_RETURNS,
    REFIT_SESSIONS,
    Returns,
    admissible,
    annualised,
    fit,
    forecast_variance,
    half_life,
    market_returns,
    persistence,
)

NETS = fixed_series()["daily_pnl"]
MARKET = fixed_market()
NONE = Seeded("1", np.random.default_rng(1))
SESSIONS = 248.0


def view_over(rows=MARKET, nets=NETS):
    start = rows[-len(nets)]["date"]
    return daily_view(nets, market=rows, start=start, sessions=SESSIONS)


@pytest.fixture(scope="module")
def returns():
    return market_returns(market_of(view_over()))


def plain_acf(values, lag):
    centred = values - values.mean()
    return (centred[lag:] * centred[:-lag]).sum() / (centred**2).sum()


def engle_lm(values, lags):
    squares = (values - values.mean()) ** 2
    target = squares[lags:]
    design = [np.ones(len(target))]
    design += [squares[lags - k : len(squares) - k] for k in range(1, lags + 1)]
    design = np.column_stack(design)
    beta, *_ = np.linalg.lstsq(design, target, rcond=None)
    errors = target - design @ beta
    r_squared = 1 - errors @ errors / ((target - target.mean()) ** 2).sum()
    return len(target) * r_squared


def test_returns_are_log_returns_in_percent_between_known_closes():
    rows = [
        {"date": MARKET[0]["date"], "spot_close": 2_400_000, "spot_open": 1},
        {"date": MARKET[1]["date"], "spot_close": 2_424_000, "spot_open": 1},
        {"date": MARKET[2]["date"], "spot_close": None, "spot_open": 1},
        {"date": MARKET[3]["date"], "spot_close": 2_430_000, "spot_open": 1},
        {"date": MARKET[4]["date"], "spot_close": 2_442_150, "spot_open": 1},
    ]
    view = daily_view([0], market=rows, start=MARKET[4]["date"])
    found = market_returns(market_of(view))
    assert found.dates == (MARKET[1]["date"], MARKET[4]["date"])
    assert found.values == pytest.approx(
        [100 * math.log(1.01), 100 * math.log(1.005)], rel=1e-12
    )


def test_arch_lm_is_n_r_squared_of_the_squares_on_their_lags():
    values = np.array(NETS, dtype=float)
    found = compute(view_over(), NONE, {}).items["clustering.pnl.arch_lm"]
    lags = found["params"]["lags"]
    assert lags == 5
    expected = engle_lm(values, lags)
    assert found["params"]["statistic"] == pytest.approx(expected, rel=1e-6)
    assert found["value"] == pytest.approx(stats.chi2.sf(expected, lags), rel=1e-6)


def test_mcleod_li_is_ljung_box_q_of_the_demeaned_squares():
    values = np.array(NETS, dtype=float)
    squares = (values - values.mean()) ** 2
    size = len(values)
    q = (
        size
        * (size + 2)
        * sum(plain_acf(squares, k) ** 2 / (size - k) for k in range(1, 6))
    )
    found = compute(view_over(), NONE, {}).items["clustering.pnl.mcleod_li"]
    assert found["params"]["statistic"] == pytest.approx(q, rel=1e-9)


def test_the_generated_clusters_are_found_in_the_underlying(returns):
    items = compute(view_over(), NONE, {}).items
    assert items["clustering.underlying.arch_lm"]["n"] == len(returns.values)
    assert items["clustering.underlying.mcleod_li"]["value"] < 0.05


def test_a_window_s_fit_equals_a_fit_on_only_the_returns_before_it(returns):
    split = FEWEST_RETURNS
    windowed = fit(returns.values, split, "garch").params
    alone = arch_model(
        returns.values[:split],
        mean="Constant",
        vol="GARCH",
        p=1,
        q=1,
        dist="normal",
        rescale=False,
    ).fit(disp="off")
    assert windowed.to_numpy() == pytest.approx(alone.params.to_numpy(), rel=1e-6)


def recursion(values, forecast, name, fitted, t):
    error = values[t] - fitted["mu"]
    if name == "egarch":
        z = error / math.sqrt(forecast[t])
        log_next = (
            fitted["omega"]
            + fitted["alpha[1]"] * (abs(z) - math.sqrt(2 / math.pi))
            + fitted["gamma[1]"] * z
            + fitted["beta[1]"] * math.log(forecast[t])
        )
        return math.exp(log_next)
    lever = fitted.get("gamma[1]", 0.0) * error**2 * (error < 0)
    return (
        fitted["omega"]
        + fitted["alpha[1]"] * error**2
        + lever
        + fitted["beta[1]"] * forecast[t]
    )


@pytest.mark.parametrize("name", ["garch", "gjr", "egarch"])
def test_inside_a_window_each_forecast_follows_the_model_s_own_recursion(returns, name):
    forecast = forecast_variance(returns, name)
    size = len(returns.values)
    last_split = max(range(FEWEST_RETURNS, size, REFIT_SESSIONS))
    done = 0
    for split in range(FEWEST_RETURNS, size, REFIT_SESSIONS):
        fitted = fit(returns.values, split, name)
        if not admissible(fitted, name):
            continue
        params = dict(fitted.params)
        stop = min(split + REFIT_SESSIONS, size)
        for t in range(split, stop - 1):
            expected = recursion(returns.values, forecast.variance, name, params, t)
            assert forecast.variance[t + 1] == pytest.approx(expected, rel=1e-6)
            done += 1
    assert done > 20
    assert last_split > FEWEST_RETURNS


def test_no_forecast_exists_before_the_fewest_returns(returns):
    variance = forecast_variance(returns, "garch").variance
    assert np.isnan(variance[:FEWEST_RETURNS]).all()
    assert np.isfinite(variance[FEWEST_RETURNS:]).all()


def test_a_window_with_no_admissible_fit_stays_unknown_and_is_counted(returns):
    forecast = forecast_variance(returns, "egarch")
    size = len(returns.values)
    refused = 0
    for start in range(FEWEST_RETURNS, size, REFIT_SESSIONS):
        accepted = admissible(fit(returns.values, start, "egarch"), "egarch")
        window = forecast.variance[start : min(start + REFIT_SESSIONS, size)]
        assert np.isnan(window).all() != accepted
        refused += not accepted
    assert forecast.failed == refused > 0


def test_a_converged_fit_with_a_reversed_size_effect_is_refused_for_egarch_alone():
    reversed_effect = SimpleNamespace(convergence_flag=0, params={"alpha[1]": -0.33})
    assert not admissible(reversed_effect, "egarch")
    assert admissible(reversed_effect, "garch")
    assert admissible(reversed_effect, "gjr")


@pytest.mark.parametrize("name", ["garch", "gjr", "egarch"])
def test_a_fit_that_did_not_converge_is_refused_whatever_its_parameters(name):
    stopped = SimpleNamespace(convergence_flag=9, params={"alpha[1]": 0.1})
    converged = SimpleNamespace(convergence_flag=0, params={"alpha[1]": 0.1})
    assert not admissible(stopped, name)
    assert admissible(converged, name)


@pytest.mark.parametrize("name", ["garch", "gjr", "egarch"])
def test_every_known_forecast_is_a_variance_the_returns_could_support(returns, name):
    variance = forecast_variance(returns, name).variance
    known = variance[np.isfinite(variance)]
    assert known.max() < (returns.values**2).max()
    assert known.min() > 0.1


@pytest.mark.parametrize("name", ["garch", "gjr", "egarch"])
@pytest.mark.parametrize("cut", [75, 121, 160])
def test_a_forecast_is_unchanged_when_every_later_day_is_deleted(returns, name, cut):
    whole = forecast_variance(returns, name).variance
    shorter = Returns(returns.dates[:cut], returns.values[:cut])
    assert forecast_variance(shorter, name).variance.tolist() == pytest.approx(
        whole[:cut].tolist(), rel=1e-12, nan_ok=True
    )


def test_a_change_after_a_day_leaves_its_forecast_alone(returns):
    whole = forecast_variance(returns, "garch").variance
    changed = returns.values.copy()
    changed[100:] += 5.0
    moved = forecast_variance(Returns(returns.dates, changed), "garch").variance
    assert moved[:101].tolist() == pytest.approx(
        whole[:101].tolist(), rel=1e-12, nan_ok=True
    )
    assert moved[101] != pytest.approx(whole[101], rel=1e-6)


def test_persistence_and_half_life_are_the_reference_s():
    fitted = {"alpha[1]": 0.08, "beta[1]": 0.9, "gamma[1]": 0.04}
    assert persistence("gjr", fitted) == pytest.approx(1.0)
    assert persistence("garch", {"alpha[1]": 0.08, "beta[1]": 0.9}) == pytest.approx(
        0.98
    )
    assert persistence("egarch", fitted) == 0.9
    assert half_life(0.98) == pytest.approx(math.log(0.5) / math.log(0.98))
    assert half_life(1.0) is None


def test_annualised_volatility_is_the_root_of_a_times_the_variance():
    assert annualised(np.array([4.0]), 250.0)[0] == pytest.approx(math.sqrt(1000))


def test_a_model_s_item_names_its_fit_and_where_the_fit_ends():
    found = compute(view_over(), NONE, {}).items["clustering.garch"]
    params = found["params"]
    assert set(params["fitted"]) == {"mu", "omega", "alpha[1]", "beta[1]"}
    assert found["value"] == pytest.approx(
        params["fitted"]["alpha[1]"] + params["fitted"]["beta[1]"]
    )
    assert params["fits"] == 7
    assert params["fitted_through"] < MARKET[-1]["date"].isoformat()


def test_its_table_holds_forecasts_only_and_its_figure_validates():
    output = compute(view_over(), NONE, {})
    table = output.tables["clustering_forecast"].to_pylist()
    assert len(table) == 199 - FEWEST_RETURNS
    assert table[0]["garch"] > 0
    spec = figure_spec(output.figures["clustering_forecast"])
    assert [trace["name"] for trace in spec["data"]] == [
        "GARCH",
        "GJR-GARCH",
        "EGARCH",
        "Realised",
    ]


def test_without_a_market_table_the_underlying_needs_one_and_the_p_and_l_stands():
    items = compute(daily_view(NETS), NONE, {}).items
    assert items["clustering.pnl.arch_lm"]["value"] is not None
    assert items["clustering.underlying.arch_lm"]["needs"] == "market table"
    assert items["clustering.garch"]["needs"] == "market table"


def test_a_short_market_has_no_forecast_and_says_why():
    output = compute(view_over(MARKET[:40], NETS[:20]), NONE, {})
    found = output.items["clustering.garch"]
    assert found["value"] is None
    assert found["params"]["reason"] == "fewer than 61 returns: 39"
    assert output.tables == {} and output.figures == {}


def test_a_short_flat_series_is_null_with_its_reason():
    found = compute(daily_view([1, 2]), NONE, {}).items["clustering.pnl.arch_lm"]
    assert found["params"]["reason"] == "fewer than 10 observations"
    flat = compute(daily_view([0] * 20), NONE, {}).items["clustering.pnl.mcleod_li"]
    assert flat["params"]["reason"] == "the series does not vary"


ONE_WINDOW = 63
TWO_WINDOWS = 83
GJR_AT_ITS_BOUNDARY = 8
NONE_USABLE = 12


def view_from(first, sessions=ONE_WINDOW):
    return view_over(MARKET[first : first + sessions], NETS[:20])


def test_a_fit_at_its_boundary_is_no_result_and_says_so():
    items = compute(view_from(GJR_AT_ITS_BOUNDARY), NONE, {}).items
    found = items["clustering.gjr"]
    assert found["value"] is None
    assert found["params"]["reason"] == (
        "the fit sits at its boundary (persistence 1), so its volatility never settles"
    )
    assert found["params"]["fitted"]["beta[1]"] > 0
    assert found["params"]["fitted_through"]
    assert "half_life_sessions" not in found["params"]
    assert items["clustering.garch"]["value"] < 0.999
    assert items["clustering.garch"]["params"]["half_life_sessions"] > 0


def test_a_fit_at_its_boundary_has_no_forecast_and_no_line():
    output = compute(view_from(GJR_AT_ITS_BOUNDARY), NONE, {})
    table = output.tables["clustering_forecast"]
    assert table.column_names == ["date", "return_pct", "garch", "gjr", "egarch"]
    assert table.column("gjr").to_pylist() == [None, None]
    assert None not in table.column("garch").to_pylist()
    spec = figure_spec(output.figures["clustering_forecast"])
    assert [trace["name"] for trace in spec["data"]] == ["GARCH", "Realised"]


@pytest.mark.parametrize("name", ["garch", "gjr", "egarch"])
def test_only_the_windows_at_the_boundary_lose_their_forecast(returns, name):
    output = compute(view_over(), NONE, {})
    column = output.tables["clustering_forecast"].column(name).to_pylist()
    bounded = 0
    for split in range(FEWEST_RETURNS, len(returns.values), REFIT_SESSIONS):
        fitted = fit(returns.values, split, name)
        accepted = admissible(fitted, name)
        edge = accepted and persistence(name, dict(fitted.params)) >= 0.999
        window = column[split - FEWEST_RETURNS :][:REFIT_SESSIONS]
        known = [value is not None for value in window]
        assert known == [accepted and not edge] * len(window)
        bounded += edge
    params = output.items[f"clustering.{name}"]["params"]
    assert params.get("at_boundary") == bounded
    assert bounded == (0 if name == "egarch" else 4)


def test_with_no_fit_to_use_nothing_is_drawn_or_tabled():
    output = compute(view_from(NONE_USABLE), NONE, {})
    for name in ("garch", "gjr", "egarch"):
        assert output.items[f"clustering.{name}"]["value"] is None
    assert output.tables == {} and output.figures == {}


@pytest.mark.parametrize(
    ("view", "reason"),
    [
        (view_from(GJR_AT_ITS_BOUNDARY), "no fit converged (1 tried)"),
        (view_from(NONE_USABLE), "every fit had a negative size effect (1 tried)"),
        (
            view_from(GJR_AT_ITS_BOUNDARY, TWO_WINDOWS),
            (
                "no fit is usable (2 tried): 1 did not converge, "
                "1 had a negative size effect"
            ),
        ),
        (view_over(MARKET[:40], NETS[:20]), "fewer than 61 returns: 39"),
    ],
    ids=["not converged", "refused", "one of each", "too few"],
)
def test_a_model_with_no_fit_says_which_reason_applies(view, reason):
    found = compute(view, NONE, {}).items["clustering.egarch"]
    assert found["value"] is None
    assert found["params"]["reason"] == reason
