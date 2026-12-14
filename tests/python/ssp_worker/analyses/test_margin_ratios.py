import math
from dataclasses import replace

import numpy as np
import pytest
from margin_rows import FIRST, NETS, SECOND, UNREAD, computed, viewed

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.margin import FIGURES, ITEMS, compute
from ssp_worker.analyses.margin_ratios import CALMAR, SHARPE
from ssp_worker.analyses.scorecard import compute as scored

PEAK = 16_500_000
PER_YEAR = 250.0
RATE = [{"id": 1, "effective_from": "2025-01-01", "rate_ppb": 55_000_000}]


def excess(nets, rate=0.0):
    return np.asarray(nets, dtype=float) / PEAK - rate / PER_YEAR


def sharpe_of(values):
    return values.mean() / values.std(ddof=1) * math.sqrt(PER_YEAR)


def test_both_are_figures_of_the_margin_report():
    assert {SHARPE, CALMAR} <= set(FIGURES) <= set(ITEMS)


def test_the_sharpe_on_margin_is_of_each_day_s_net_over_the_peak_margin():
    found = computed().items[SHARPE]
    assert found["value"] == pytest.approx(sharpe_of(excess(NETS)), rel=1e-12)
    assert (found["unit"], found["n"]) == ("annualised", 2)
    assert found["params"]["rate_deducted"] is False


def test_the_sharpe_on_margin_takes_the_rate_off_as_the_run_s_sharpe_does():
    view = viewed((FIRST, SECOND))
    view = replace(view, record=view.record | {"risk_free_rates": RATE})
    found = compute(view, Seeded("1", np.random.default_rng(1)), {}).items[SHARPE]
    assert found["value"] == pytest.approx(sharpe_of(excess(NETS, 0.055)), rel=1e-12)
    assert found["params"]["rate_deducted"] is True


def test_the_calmar_on_margin_is_the_annualised_return_over_the_drawdown_on_it():
    items = computed().items
    expected = PER_YEAR * np.mean(NETS) / 60_000
    assert items[CALMAR]["value"] == pytest.approx(expected, rel=1e-12)
    assert items[CALMAR]["unit"] == "annualised"
    view = viewed((FIRST, SECOND))
    run = scored(view, Seeded("1", np.random.default_rng(1)), {"reps": 10}).items
    assert items[CALMAR]["value"] == pytest.approx(run["scorecard.calmar"]["value"])


def test_without_a_drawdown_the_calmar_on_margin_is_unknown_and_says_why():
    found = computed(nets=(150_000, 60_000, 0)).items[CALMAR]
    assert found["value"] is None
    assert found["params"]["reason"] == "the equity never fell below its peak"


def test_days_that_do_not_vary_leave_the_sharpe_on_margin_unknown():
    found = computed(nets=(0, 0, 0)).items[SHARPE]
    assert found["value"] is None
    assert found["params"]["reason"] == "the days do not vary"


def test_a_held_day_of_unknown_margin_leaves_both_unknown():
    items = computed([FIRST, UNREAD]).items
    for name in (SHARPE, CALMAR):
        assert items[name]["value"] is None
        assert items[name]["needs"] == "every held day's margin"


def test_without_sessions_per_year_both_are_unknown():
    items = computed(sessions=None).items
    for name in (SHARPE, CALMAR):
        assert items[name]["value"] is None
        assert items[name]["params"]["reason"] == "the run has no sessions per year"
