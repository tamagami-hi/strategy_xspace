from types import SimpleNamespace

import numpy as np
import pytest
from builders import (
    daily_view,
    day_row,
    fixed_market,
    fixed_series,
    gap_days,
    gap_row,
    session_dates,
    view_of,
)
from hmmlearn.hmm import GaussianHMM

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.regimes import compute_hmm, compute_markov
from ssp_worker.figures.shaded import shaded_equity
from ssp_worker.regimes import markov_model
from ssp_worker.report import figure_spec

NETS = fixed_series()["daily_pnl"]
MARKET = fixed_market()
SESSIONS = 248.0
FIRST = MARKET[-len(NETS)]["date"]
MODELS = [
    (compute_markov, "markov", "Markov switching"),
    (compute_hmm, "hmm", "hidden Markov model"),
]


def seeded():
    return Seeded("123456", np.random.default_rng(1))


def known_view():
    held = MARKET[0]["date"]
    return daily_view(
        NETS, market=MARKET, start=FIRST, held_from=held, sessions=SESSIONS
    )


def view_with_an_unknown_day():
    when = session_dates(len(NETS), FIRST)
    rows = [day_row(day, net) for day, net in zip(when, NETS)]
    rows[0] = day_row(when[0], NETS[0], net_pnl=None)
    rows = [gap_row(day) for day in gap_days(MARKET[0]["date"], FIRST)] + rows
    return view_of(rows, market=MARKET, sessions=SESSIONS)


def equity_layout(compute, name):
    figure = compute(known_view(), seeded(), {}).figures[f"regimes_{name}_equity"]
    return figure_spec(figure)


@pytest.mark.parametrize(("compute", "name", "model"), MODELS)
def test_the_equity_names_its_model_and_says_the_shading_is_not_smoothed(
    compute, name, model
):
    spec = equity_layout(compute, name)
    title = spec["layout"]["title"]["text"]
    assert model in title
    assert "predicted, not smoothed" in title
    assert spec["layout"]["showlegend"] is True


@pytest.mark.parametrize(("compute", "name", "model"), MODELS)
def test_the_legend_names_the_shading_once_and_the_equity_apart(compute, name, model):
    spec = equity_layout(compute, name)
    assert [trace["name"] for trace in spec["data"]] == ["equity"]
    shapes = spec["layout"]["shapes"]
    assert len(shapes) > 1
    assert {shape.get("name") for shape in shapes} == {f"turbulent days, {model}"}
    shown = [shape["showlegend"] for shape in shapes]
    assert shown == [True] + [False] * (len(shapes) - 1)
    assert len({shape["legendgroup"] for shape in shapes}) == 1


def test_the_two_models_figures_never_share_a_title():
    titles = [
        figure_spec(figure)["layout"]["title"]["text"]
        for compute, _, _ in MODELS
        for figure in compute(known_view(), seeded(), {}).figures.values()
    ]
    assert len(titles) == len(set(titles)) == 4


def test_with_no_turbulent_day_only_the_equity_is_in_the_legend():
    figure = shaded_equity(["a", "b"], [1.0, 2.0], [False, False], "Equity", "shade")
    spec = figure_spec(figure)
    assert spec["layout"].get("shapes", []) == []
    assert [trace["name"] for trace in spec["data"]] == ["equity"]


@pytest.mark.parametrize(("compute", "name", "model"), MODELS)
def test_an_unknown_day_leaves_the_equity_out_and_keeps_the_rest(compute, name, model):
    known = compute(known_view(), seeded(), {})
    output = compute(view_with_an_unknown_day(), seeded(), {})
    assert output.items == known.items
    assert set(output.tables) == set(known.tables)
    assert set(output.figures) == {f"regimes_{name}_probability"}


class Unconverged:
    def __init__(self, model):
        self.model = model

    def fit(self, disp):
        found = self.model.fit(disp=disp)
        return SimpleNamespace(params=found.params, mle_retvals={"converged": False})


class Stopped(GaussianHMM):
    def fit(self, features):
        super().fit(features)
        self.monitor_ = SimpleNamespace(converged=False)
        return self


def singular(model, features):
    raise np.linalg.LinAlgError("singular matrix")


def test_a_markov_model_that_never_converges_says_only_that(monkeypatch):
    monkeypatch.setattr(
        "ssp_worker.regimes.markov_model",
        lambda values: Unconverged(markov_model(values)),
    )
    found = compute_markov(known_view(), seeded(), {}).items["regimes.markov"]
    assert found["value"] is None
    assert found["params"]["reason"] == "no fit converged (7 tried)"


def test_an_hmm_that_never_converges_says_only_that(monkeypatch):
    monkeypatch.setattr("ssp_worker.regimes.GaussianHMM", Stopped)
    found = compute_hmm(known_view(), seeded(), {}).items["regimes.hmm"]
    assert found["value"] is None
    assert found["params"]["reason"] == "no fit converged (7 tried)"


def test_an_hmm_whose_covariance_is_singular_says_that_and_not_convergence(monkeypatch):
    monkeypatch.setattr("ssp_worker.regimes.hmm_densities", singular)
    found = compute_hmm(known_view(), seeded(), {}).items["regimes.hmm"]
    assert found["params"]["failed"] == 7
    assert found["params"]["reason"] == (
        "every fit had a singular covariance (7 tried)"
    )
