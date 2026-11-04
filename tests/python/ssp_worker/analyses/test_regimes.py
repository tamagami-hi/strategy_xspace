from types import SimpleNamespace

import numpy as np
import pytest
from builders import daily_view, fixed_market, fixed_series
from hmmlearn.hmm import GaussianHMM
from scipy import stats

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.regimes import compute_hmm, compute_markov
from ssp_worker.figures.shaded import spans
from ssp_worker.regimes import (
    CALM,
    TURBULENT,
    Path,
    forward,
    hmm_densities,
    hmm_features,
    hmm_path,
    markov_model,
    markov_path,
)
from ssp_worker.report import figure_spec
from ssp_worker.series import market_of
from ssp_worker.volatility import (
    FEWEST_RETURNS,
    REFIT_SESSIONS,
    Returns,
    market_returns,
)

NETS = fixed_series()["daily_pnl"]
MARKET = fixed_market()
SESSIONS = 248.0
SEED = 123456


def seeded():
    return Seeded(str(SEED), np.random.default_rng(1))


def view_over(rows=MARKET, nets=NETS, offset=0):
    start = MARKET[len(MARKET) - offset - len(nets)]["date"]
    return daily_view(nets, market=rows, start=start, sessions=SESSIONS)


@pytest.fixture(scope="module")
def market():
    return market_of(view_over())


@pytest.fixture(scope="module")
def returns(market):
    return market_returns(market)


@pytest.fixture(scope="module")
def markov(returns):
    return markov_path(returns)


@pytest.fixture(scope="module")
def hmm(market):
    return hmm_path(*hmm_features(market), SEED)


def hamilton(values, params):
    p00, p10, mu0, mu1, var0, var1 = params
    transition = np.array([[p00, 1 - p00], [p10, 1 - p10]])
    stay = np.array([p10, 1 - p00]) / (p10 + 1 - p00)
    belief, predicted = stay, []
    for value in values:
        predicted.append(belief)
        density = np.array(
            [
                stats.norm.pdf(value, mu0, np.sqrt(var0)),
                stats.norm.pdf(value, mu1, np.sqrt(var1)),
            ]
        )
        posterior = belief * density
        posterior = posterior / posterior.sum()
        belief = posterior @ transition
    return np.array(predicted)


def test_markov_s_predicted_probabilities_are_hamilton_s_filter_by_hand(
    returns, markov
):
    split = FEWEST_RETURNS
    model = markov_model(returns.values[:split])
    params = model.fit(disp=False).params
    expected = hamilton(returns.values, params)
    order = np.argsort(params[4:6])
    stop = split + REFIT_SESSIONS
    assert markov.predicted[split:stop] == pytest.approx(
        expected[split:stop][:, order], abs=1e-9
    )


def test_the_forward_recursion_s_filter_is_the_last_row_of_the_smoother():
    features = np.random.default_rng(3).normal(size=(60, 2))
    features[30:] *= 3
    model = GaussianHMM(n_components=2, covariance_type="full", random_state=1)
    model.fit(features)
    _, filtered = forward(
        model.startprob_, model.transmat_, hmm_densities(model, features)
    )
    for place in (5, 29, 59):
        smoothed = model.predict_proba(features[: place + 1])[-1]
        assert filtered[place] == pytest.approx(smoothed, abs=1e-9)


def test_a_prediction_is_the_day_before_s_filter_through_the_transitions():
    density = np.log(np.array([[0.2, 0.8], [0.9, 0.1], [0.5, 0.5]]))
    transition = np.array([[0.9, 0.1], [0.3, 0.7]])
    predicted, filtered = forward([0.5, 0.5], transition, density)
    assert predicted[0].tolist() == [0.5, 0.5]
    assert filtered[0] == pytest.approx([0.2, 0.8])
    assert predicted[1] == pytest.approx(filtered[0] @ transition)
    assert predicted[2] == pytest.approx(filtered[1] @ transition)


class Relabelled:
    def __init__(self, model):
        self.model, self.param_names = model, model.param_names

    def fit(self, disp):
        found = self.model.fit(disp=disp)
        stay, enter, mean0, mean1, var0, var1 = found.params
        return SimpleNamespace(
            params=np.array([1 - enter, 1 - stay, mean1, mean0, var1, var0]),
            mle_retvals=found.mle_retvals,
            expected_durations=np.asarray(found.expected_durations)[::-1],
        )

    def filter(self, params):
        return self.model.filter(params)


def test_a_fit_whose_regimes_come_out_swapped_gives_the_same_calm_and_turbulent(
    returns, markov, monkeypatch
):
    monkeypatch.setattr(
        "ssp_worker.regimes.markov_model",
        lambda values: Relabelled(markov_model(values)),
    )
    swapped = markov_path(returns)
    assert swapped.fitted["sigma2[0]"] > swapped.fitted["sigma2[1]"]
    np.testing.assert_allclose(swapped.predicted, markov.predicted, atol=1e-9)


def test_a_day_s_own_data_cannot_move_its_markov_label(returns, markov):
    day = 110
    changed = returns.values.copy()
    changed[day] += 25.0
    moved = markov_path(Returns(returns.dates, changed))
    np.testing.assert_array_equal(moved.predicted[day], markov.predicted[day])
    assert not np.array_equal(moved.predicted[day + 1], markov.predicted[day + 1])


def test_a_day_s_own_data_cannot_move_its_hmm_label(market, hmm):
    day = 110
    dates, features = hmm_features(market)
    changed = features.copy()
    changed[day] += [25.0, 6.0]
    moved = hmm_path(dates, changed, SEED)
    np.testing.assert_array_equal(moved.predicted[day], hmm.predicted[day])
    assert not np.array_equal(moved.predicted[day + 1], hmm.predicted[day + 1])


def test_a_fit_collapsed_onto_an_outlier_leaves_its_window_unknown_and_counted(
    market, hmm
):
    dates, features = hmm_features(market)
    changed = features.copy()
    changed[110] += [25.0, 6.0]
    moved = hmm_path(dates, changed, SEED)
    assert moved.failed > hmm.failed
    known = np.isfinite(moved.predicted[:, 0])
    assert known[:120].sum() == 60
    assert not known.all()


def test_the_calm_regime_is_the_one_of_lower_variance_in_every_window(markov, hmm):
    assert markov.fitted["sigma2[0]"] != markov.fitted["sigma2[1]"]
    assert hmm.fitted["return_variance_calm"] < hmm.fitted["return_variance_turbulent"]
    returns = np.array([row["spot_close"] for row in MARKET], dtype=float)
    moves = np.abs(np.diff(np.log(returns)))[FEWEST_RETURNS:]
    chance = markov.predicted[FEWEST_RETURNS:, 1]
    assert moves[chance > 0.5].mean() > moves[chance <= 0.5].mean()


def test_a_label_is_turbulent_when_the_predicted_chance_passes_a_half():
    dates = ("a", "b", "c")
    predicted = np.array([[0.7, 0.3], [0.2, 0.8], [np.nan, np.nan]])
    path = Path(dates, predicted, predicted, 1, 0, None, None)
    assert path.labels() == {"a": CALM, "b": TURBULENT}


def test_nothing_is_labelled_before_the_first_window(markov):
    assert np.isnan(markov.predicted[:FEWEST_RETURNS]).all()
    assert np.isfinite(markov.predicted[FEWEST_RETURNS:]).all()
    assert markov.fits == 7


@pytest.mark.parametrize("cut", [75, 121, 170])
def test_a_markov_label_does_not_change_when_later_days_are_deleted(
    returns, markov, cut
):
    shorter = markov_path(Returns(returns.dates[:cut], returns.values[:cut]))
    np.testing.assert_allclose(shorter.predicted, markov.predicted[:cut], atol=1e-9)


def test_a_markov_label_does_not_change_when_later_days_change(returns, markov):
    changed = returns.values.copy()
    changed[120:] = changed[120:] * 4 + 3
    moved = markov_path(Returns(returns.dates, changed))
    np.testing.assert_allclose(moved.predicted[:121], markov.predicted[:121], atol=1e-9)
    assert not np.allclose(
        moved.predicted[121:], markov.predicted[121:], equal_nan=True
    )


@pytest.mark.parametrize("cut", [75, 121, 170])
def test_an_hmm_label_does_not_change_when_later_days_are_deleted(market, hmm, cut):
    dates, features = hmm_features(market)
    shorter = hmm_path(dates[:cut], features[:cut], SEED)
    np.testing.assert_allclose(shorter.predicted, hmm.predicted[:cut], atol=1e-9)


def test_the_hmm_uses_a_day_s_return_and_log_realised_variance_when_both_are_known():
    rows = [dict(row) for row in MARKET[:6]]
    rows[3]["realised_var_1s"] = None
    rows[4]["spot_close"] = None
    view = daily_view([0], market=rows, start=rows[5]["date"])
    dates, features = hmm_features(market_of(view))
    assert dates == (rows[1]["date"], rows[2]["date"])
    expected = 100 * np.log(rows[1]["spot_close"] / rows[0]["spot_close"])
    assert features[0] == pytest.approx(
        [expected, np.log(rows[1]["realised_var_1s"])], rel=1e-12
    )


def test_the_same_seed_fits_the_same_hmm(market, hmm):
    again = hmm_path(*hmm_features(market), SEED)
    np.testing.assert_array_equal(again.predicted, hmm.predicted)


@pytest.mark.parametrize(
    ("compute", "name"), [(compute_markov, "markov"), (compute_hmm, "hmm")]
)
def test_each_model_s_conditional_rows_add_up_to_its_labelled_days(compute, name):
    output = compute(view_over(), seeded(), {})
    table = f"regimes_{name}"
    found = output.items[f"regimes.{name}"]
    rows = output.tables[f"{table}_conditional"].to_pylist()
    assert sum(row["days"] for row in rows) == found["n"] == len(NETS)
    assert {row["label"] for row in rows} <= {CALM, TURBULENT}
    turbulent = sum(row["days"] for row in rows if row["label"] == TURBULENT)
    assert found["value"] == pytest.approx(turbulent / found["n"])
    assert sum(row["net_pnl"] for row in rows) == sum(NETS)
    assert "predicted from the day before" in found["method"]
    for figure in output.figures.values():
        figure_spec(figure)
    assert set(output.figures) == {f"{table}_equity", f"{table}_probability"}


def test_the_markov_item_has_no_seed_and_the_hmm_item_names_it():
    assert (
        compute_markov(view_over(), seeded(), {}).items["regimes.markov"]["seed"]
        is None
    )
    assert compute_hmm(view_over(), seeded(), {}).items["regimes.hmm"]["seed"] == str(
        SEED
    )


def test_the_legend_says_the_shading_is_not_smoothed():
    output = compute_markov(view_over(), seeded(), {})
    spec = figure_spec(output.figures["regimes_markov_equity"])
    assert spec["data"][0]["name"] == "turbulent days shaded: predicted, not smoothed"


def test_spans_cover_each_run_of_chosen_days():
    days = ["a", "b", "c", "d", "e", "f"]
    chosen = [False, True, True, False, True, True]
    assert spans(days, chosen) == [("b", "d"), ("e", "f")]
    assert spans(days, [False] * 6) == []


@pytest.mark.parametrize(
    ("compute", "name"), [(compute_markov, "markov"), (compute_hmm, "hmm")]
)
def test_without_a_market_table_it_needs_one(compute, name):
    found = compute(daily_view(NETS), seeded(), {}).items[f"regimes.{name}"]
    assert (found["value"], found["needs"]) == (None, "market table")


@pytest.mark.parametrize(
    ("compute", "name"), [(compute_markov, "markov"), (compute_hmm, "hmm")]
)
def test_a_short_market_is_null_and_says_why(compute, name):
    output = compute(view_over(MARKET[:40], NETS[:20], 160), seeded(), {})
    found = output.items[f"regimes.{name}"]
    assert found["value"] is None
    assert "fewer than 61 observations" in found["params"]["reason"]
    assert output.tables == {} and output.figures == {}
