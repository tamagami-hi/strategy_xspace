import math
from dataclasses import replace

import numpy as np
import pytest
from builders import daily_view

from ssp_worker.analyses import FULL
from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.scorecard import (
    CALMAR,
    DRAWDOWN,
    ENOUGH,
    MIN_TRL,
    NAME,
    NET,
    PSR,
    SESSIONS,
    SHARPE,
    compute,
)
from ssp_worker.headline import frame_of, observed

CAPITAL = 5_000_000
PER_YEAR = 248.0
RATE = [{"id": 1, "effective_from": "2025-01-01", "rate_ppb": 55_000_000}]
REPS = {"reps": 2_000}


def seeded(seed=3):
    return Seeded(str(seed), np.random.default_rng(seed))


def nets(days, mean=400.0, spread=1_500.0, seed=11):
    found = np.random.default_rng(seed).normal(mean, spread, size=days)
    return np.round(found).tolist()


def view(days=60, capital=CAPITAL, rates=(), **changed):
    found = nets(days, **changed)
    return daily_view(found, capital=capital, rates=rates, sessions=PER_YEAR)


def rust(**changed):
    figures = {
        "net_pnl": 1_234_500.0,
        "es_95": 99.0,
        "max_drawdown": 456_700.0,
        "sharpe": 1.75,
        "calmar": 3.25,
        "psr_0": 0.91,
        "min_trl": 40.5,
    }
    return figures | changed


def items(found_view, parameters=REPS, seed=3):
    return compute(found_view, seeded(seed), parameters).items


def test_the_scorecard_is_part_of_every_full_analysis():
    assert NAME in FULL


def test_it_states_rust_s_figures_where_the_view_has_its_metrics_json():
    found = items(replace(view(), metrics=rust()))
    assert found[NET]["value"] == 1_234_500.0
    assert found[DRAWDOWN]["value"] == 456_700.0
    assert found[SHARPE]["value"] == 1.75
    assert found[CALMAR]["value"] == 3.25
    assert found[PSR]["value"] == 0.91
    assert found[MIN_TRL]["value"] == 40.5
    assert found[SESSIONS]["value"] == 60


def test_without_a_metrics_json_it_states_the_worker_s_own_figures():
    plain = view()
    found, own = items(plain), observed(frame_of(plain))
    for key, name in ((NET, "net_pnl"), (SHARPE, "sharpe"), (CALMAR, "calmar")):
        assert found[key]["value"] == pytest.approx(own[name], rel=1e-12)
    assert found[PSR]["value"] == pytest.approx(own["psr_0"], rel=1e-12)
    assert found[MIN_TRL]["value"] == pytest.approx(own["min_trl"], rel=1e-12)


def test_sharpe_and_calmar_carry_a_block_bootstrap_interval_around_them():
    found = items(view())
    for key in (SHARPE, CALMAR):
        low, high = found[key]["ci"]
        assert low < found[key]["value"] < high
        assert found[key]["params"]["reps"] == 2_000
        assert found[key]["params"]["block"] >= 1.0
        assert found[key]["seed"] == "3"
    assert found[CALMAR]["params"]["sessions"] == 60


def test_the_interval_is_the_same_for_the_same_seed_and_narrows_with_more_days():
    short, again = items(view(40)), items(view(40))
    assert short[SHARPE]["ci"] == again[SHARPE]["ci"]
    long = items(view(240))
    width = {
        days: found[SHARPE]["ci"][1] - found[SHARPE]["ci"][0]
        for days, found in ((40, short), (240, long))
    }
    assert width[240] < width[40]


def test_a_rust_figure_left_unknown_gives_no_interval_and_says_why():
    found = items(replace(view(), metrics=rust(calmar=math.nan)))
    assert found[CALMAR]["value"] is None
    assert found[CALMAR]["ci"] is None
    assert found[CALMAR]["params"]["reason"]


def test_without_capital_the_figures_on_capital_need_it_and_calmar_does_not():
    found = items(view(capital=None))
    for key in (SHARPE, PSR, MIN_TRL, ENOUGH):
        assert found[key]["value"] is None
        assert found[key]["needs"] == "capital"
    assert found[CALMAR]["ci"] is not None


@pytest.mark.parametrize("days", [60, 8])
def test_with_no_rate_in_force_the_ratio_says_nothing_was_deducted(days):
    params = items(view(days))[SHARPE]["params"]
    assert params.get("label", "").startswith("Sharpe of P&L")


def test_a_ratio_that_deducts_a_rate_or_lacks_its_capital_has_no_such_label():
    assert "label" not in items(view(rates=RATE))[SHARPE]["params"]
    without = items(view(capital=None))
    assert "label" not in without[SHARPE]["params"]
    assert "label" not in items(view())[CALMAR]["params"]


def test_too_few_days_give_values_without_intervals():
    found = items(view(8))
    assert found[SHARPE]["value"] is not None
    assert found[SHARPE]["ci"] is None
    assert "fewer than 11 days" in found[SHARPE]["params"]["reason"]


def test_a_day_of_unknown_p_and_l_gives_no_interval():
    plain = view()
    daily = plain.daily.to_pylist()
    daily[5]["net_pnl"] = None
    unknown = replace(plain, daily=plain.daily.from_pylist(daily, plain.daily.schema))
    found = items(unknown)
    assert found[CALMAR]["ci"] is None
    assert found[CALMAR]["params"]["reason"] == "a day of unknown P&L"


@pytest.mark.parametrize(
    ("trl", "enough"),
    [(40.5, 1.0), (60.0, 1.0), (60.5, 0.0), (300.0, 0.0)],
)
def test_enough_data_once_the_days_run_reach_the_minimum_track_record(trl, enough):
    found = items(replace(view(), metrics=rust(min_trl=trl)))
    assert found[ENOUGH]["value"] == enough
    assert found[ENOUGH]["params"]["days_run"] == 60
    assert "minimum track record" in found[ENOUGH]["params"]["rule"]
    assert found[MIN_TRL]["params"]["days_run"] == 60


def test_a_sharpe_at_or_below_zero_is_never_enough_data():
    found = items(replace(view(), metrics=rust(sharpe=-0.4, min_trl=math.nan)))
    assert found[ENOUGH]["value"] == 0.0
    assert "no positive Sharpe" in found[ENOUGH]["params"]["reading"]


def test_its_table_holds_one_row_a_figure_with_its_interval():
    output = compute(view(), seeded(), REPS)
    rows = {row["metric"]: row for row in output.tables[NAME].to_pylist()}
    assert set(rows) == {
        "net_pnl",
        "sharpe",
        "calmar",
        "max_drawdown",
        "psr_0",
        "min_trl",
        "sessions",
        "enough_data",
    }
    sharpe = output.items[SHARPE]
    assert rows["sharpe"]["value"] == pytest.approx(sharpe["value"])
    assert [rows["sharpe"]["low"], rows["sharpe"]["high"]] == sharpe["ci"]
