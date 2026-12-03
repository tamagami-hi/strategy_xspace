import numpy as np
import pytest
from clustering_views import (
    AT_BOUNDARY,
    CONVERGED,
    MARKET,
    NETS,
    NONE,
    REVERSED_EFFECT,
    SETTLED,
    STOPPED,
    settled,
    state,
    view_over,
)

from ssp_worker.analyses.clustering import compute
from ssp_worker.report import figure_spec
from ssp_worker.series import market_of
from ssp_worker.volatility import (
    FEWEST_RETURNS,
    REFIT_SESSIONS,
    forecast_variance,
    market_returns,
)


@pytest.fixture(scope="module")
def returns():
    return market_returns(market_of(view_over()))


def test_a_window_with_no_admissible_fit_stays_unknown_and_is_counted(
    monkeypatch, returns
):
    def chosen(model, window):
        return (REVERSED_EFFECT if window % 2 else SETTLED[model]), CONVERGED

    state(monkeypatch, chosen)
    forecast = forecast_variance(returns, "egarch")
    size = len(returns.values)
    refused = 0
    for window, start in enumerate(range(FEWEST_RETURNS, size, REFIT_SESSIONS)):
        found = forecast.variance[start : min(start + REFIT_SESSIONS, size)]
        assert np.isnan(found).all() == bool(window % 2)
        assert np.isfinite(found).all() != bool(window % 2)
        refused += window % 2
    assert forecast.failed == refused > 0
    assert forecast.unconverged == 0


ONE_WINDOW = 63
TWO_WINDOWS = 83


def view_from(sessions=ONE_WINDOW):
    return view_over(MARKET[:sessions], NETS[:20])


def gjr_at_its_boundary(model, window):
    return (AT_BOUNDARY if model == "gjr" else SETTLED)[model], CONVERGED


def test_a_fit_at_its_boundary_is_no_result_and_says_so(monkeypatch):
    state(monkeypatch, gjr_at_its_boundary)
    items = compute(view_from(), NONE, {}).items
    found = items["clustering.gjr"]
    assert found["value"] is None
    assert found["params"]["reason"] == (
        "the fit sits at its boundary (persistence 1), so its volatility never settles"
    )
    assert found["params"]["fitted"]["beta[1]"] == 0.9
    assert found["params"]["fitted_through"]
    assert "half_life_sessions" not in found["params"]
    assert items["clustering.garch"]["value"] == pytest.approx(0.9)
    assert items["clustering.garch"]["params"]["half_life_sessions"] > 0


def test_a_fit_at_its_boundary_has_no_forecast_and_no_line(monkeypatch):
    def chosen(model, window):
        params, _ = gjr_at_its_boundary(model, window)
        return params, STOPPED if model == "egarch" else CONVERGED

    state(monkeypatch, chosen)
    output = compute(view_from(), NONE, {})
    table = output.tables["clustering_forecast"]
    assert table.column_names == ["date", "return_pct", "garch", "gjr", "egarch"]
    assert table.column("gjr").to_pylist() == [None, None]
    assert table.column("egarch").to_pylist() == [None, None]
    assert None not in table.column("garch").to_pylist()
    spec = figure_spec(output.figures["clustering_forecast"])
    assert [trace["name"] for trace in spec["data"]] == [
        "GARCH",
        "Realised, close to close",
    ]


@pytest.mark.parametrize("name", ["garch", "gjr", "egarch"])
def test_only_the_windows_at_the_boundary_lose_their_forecast(
    monkeypatch, returns, name
):
    kinds = [AT_BOUNDARY, SETTLED]

    def chosen(model, window):
        return kinds[window % 2][model], CONVERGED

    state(monkeypatch, chosen)
    output = compute(view_over(), NONE, {})
    column = output.tables["clustering_forecast"].column(name).to_pylist()
    windows = range(FEWEST_RETURNS, len(returns.values), REFIT_SESSIONS)
    for window, split in enumerate(windows):
        found = column[split - FEWEST_RETURNS :][:REFIT_SESSIONS]
        assert [value is not None for value in found] == [window % 2 == 1] * len(found)
    params = output.items[f"clustering.{name}"]["params"]
    assert params["at_boundary"] == (len(windows) + 1) // 2 > 1


def test_with_no_fit_to_use_nothing_is_drawn_or_tabled(monkeypatch):
    state(monkeypatch, lambda model, window: (SETTLED[model], STOPPED))
    output = compute(view_from(), NONE, {})
    for name in ("garch", "gjr", "egarch"):
        assert output.items[f"clustering.{name}"]["value"] is None
    assert output.tables == {} and output.figures == {}


def stopped(window):
    return SETTLED["egarch"], STOPPED


def reversed_effect(window):
    return REVERSED_EFFECT, CONVERGED


def one_of_each(window):
    return (stopped if window == 0 else reversed_effect)(window)


@pytest.mark.parametrize(
    ("view", "egarch", "reason"),
    [
        (view_from(), stopped, "no fit converged (1 tried)"),
        (
            view_from(),
            reversed_effect,
            "every fit had a negative size effect (1 tried)",
        ),
        (
            view_from(TWO_WINDOWS),
            one_of_each,
            (
                "no fit is usable (2 tried): 1 did not converge, "
                "1 had a negative size effect"
            ),
        ),
        (
            view_over(MARKET[:40], NETS[:20]),
            stopped,
            "fewer than 61 returns: 39",
        ),
    ],
    ids=["not converged", "refused", "one of each", "too few"],
)
def test_a_model_with_no_fit_says_which_reason_applies(
    monkeypatch, view, egarch, reason
):
    def chosen(model, window):
        return egarch(window) if model == "egarch" else settled(model, window)

    state(monkeypatch, chosen)
    items = compute(view, NONE, {}).items
    assert items["clustering.egarch"]["value"] is None
    assert items["clustering.egarch"]["params"]["reason"] == reason
