from collections import Counter

import numpy as np
from builders import daily_view

from ssp_worker.analyses import ANALYSES, FULL, RUN_KINDS, SWEEP_FULL
from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.snooped import ANALYSIS as SNOOPING

MISLEADING = ("permutation", "sign_tests", "sharpe_difference")
ONE_FIGURE = {"final_pnl": "net_pnl"}
HEADLINE = {
    "net_pnl": "bootstrap.net_pnl",
    "es_95": "bootstrap.es_95",
    "sharpe": "scorecard.sharpe",
    "calmar": "scorecard.calmar",
    "max_drawdown": "montecarlo.days.max_drawdown",
}


def ranged_items() -> list[str]:
    nets = np.round(np.random.default_rng(5).normal(300, 1500, size=80)).tolist()
    view = daily_view(nets, capital=5_000_000, sessions=248.0)
    found = {}
    for name in FULL:
        seeded = Seeded("1", np.random.default_rng(1))
        found |= ANALYSES[name].compute(view, seeded, {"reps": 200}).items
    return [
        key
        for key, item in found.items()
        if item["ci"] is not None or "bounds" in item["params"]
    ]


def figure_of(key: str) -> str:
    last = key.rsplit(".", 1)[-1]
    return ONE_FIGURE.get(last, last)


def test_no_size_is_advised_from_the_trades_as_they_came():
    assert "sizing" not in ANALYSES and "sizing" not in FULL


def test_the_tests_that_call_a_premium_seller_significant_are_not_run():
    assert [name for name in MISLEADING if name in ANALYSES] == []
    assert [name for name in MISLEADING if name in FULL + SWEEP_FULL] == []


def test_a_sweep_s_snooping_keeps_spa_and_the_confidence_set_alone():
    assert SNOOPING.items == ("snooping.spa", "snooping.mcs")
    assert SNOOPING.tables == ("snooping",)


def test_a_run_s_validation_is_the_scorecard_the_bootstrap_and_the_monte_carlo():
    assert RUN_KINDS["validation"] == ("scorecard", "bootstrap", "montecarlo")


def test_the_worker_draws_no_chart_that_the_run_page_draws_itself():
    drawn = {name for analysis in ANALYSES.values() for name in analysis.figures}
    page = {f"charts_{name}" for name in ("equity", "equity_percent", "underwater")}
    page |= {"charts_calendar", "charts_monthly", "distribution_histogram"}
    assert drawn & page == set()
    assert "exits_mae" not in drawn
    assert "distribution" not in ANALYSES


def test_each_headline_figure_has_one_range_across_the_analyses_of_a_run():
    ranged = ranged_items()
    twice = [
        figure for figure, count in Counter(map(figure_of, ranged)).items() if count > 1
    ]
    assert twice == []
    homes = {figure_of(key): key for key in ranged}
    assert {figure: homes.get(figure) for figure in HEADLINE} == HEADLINE


def test_a_run_s_regimes_holds_the_volatility_thirds_beside_the_labels_and_breaks():
    assert RUN_KINDS["regimes"] == ("conditioning", "conditional", "breaks")


def test_p_and_l_by_volatility_rank_gives_way_to_p_and_l_by_vix_percentile():
    options, filters = ANALYSES["options"], ANALYSES["filters"]
    assert [key for key in options.items if "pnl_by" in key] == []
    assert "options_rank_buckets" not in options.tables + options.figures
    assert "filters.vix_percentile" in filters.items
    assert "filters.iv_percentile" not in filters.items
