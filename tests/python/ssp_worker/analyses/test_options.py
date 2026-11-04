import math

import numpy as np
import pytest
from builders import daily_view, fixed_market, fixed_series, market_row, session_dates

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.options import (
    ITEMS,
    LOOKBACK,
    PREMIUM,
    RANK_WINDOW,
    SPREAD,
    VIX_PERCENTILE,
    VIX_RANK,
    compute,
    ranks,
    realised_before,
)
from ssp_worker.report import figure_spec
from ssp_worker.series import market_of

MARKET = fixed_market()
NETS = fixed_series()["daily_pnl"]
NONE = Seeded("1", np.random.default_rng(1))
SESSIONS = 248.0


def view_over(rows=MARKET, **record):
    start = rows[-1]["date"]
    settings = {"sessions": SESSIONS} | record
    return daily_view([100], market=rows, start=start, **settings)


def test_rank_and_percentile_are_the_reference_s_over_the_days_before():
    values = np.array([float(n) for n in range(1, 21)] + [15.5, 30.0])
    rank, percentile = ranks(values)
    assert np.isnan(rank[:20]).all()
    assert rank[20] == pytest.approx((15.5 - 1) / 19)
    assert percentile[20] == pytest.approx(15 / 20)
    assert rank[21] == 1.0
    assert percentile[21] == 1.0


def test_the_window_looks_back_only_its_length():
    values = np.concatenate([[1000.0], np.arange(1.0, RANK_WINDOW + 2)])
    rank, _ = ranks(values)
    assert rank[-1] == 1.0
    assert rank[RANK_WINDOW] < 0.5


def test_an_unknown_close_has_no_rank_and_is_no_history():
    values = np.array([float(n) for n in range(20)] + [np.nan, 19.0])
    rank, percentile = ranks(values)
    assert np.isnan(rank[20])
    assert percentile[21] == pytest.approx(19 / 20)


def test_a_flat_history_has_no_rank_but_keeps_its_percentile():
    rank, percentile = ranks(np.full(22, 5.0))
    assert np.isnan(rank[21])
    assert percentile[21] == 0.0


def test_a_rank_is_unchanged_when_later_days_are_deleted():
    values = np.array([row["vix_close"] for row in MARKET], dtype=float)
    whole = ranks(values)
    for cut in (30, 120):
        for found, expected in zip(ranks(values[:cut]), whole):
            np.testing.assert_array_equal(found, expected[:cut])


def test_realised_before_uses_only_the_sessions_before_the_day():
    realised = np.arange(1.0, 11.0) * 1e-4
    found = realised_before(realised, SESSIONS)
    assert np.isnan(found[:LOOKBACK]).all()
    assert found[LOOKBACK] == pytest.approx(math.sqrt(SESSIONS * realised[:5].mean()))
    changed = realised.copy()
    changed[LOOKBACK:] = 1.0
    assert realised_before(changed, SESSIONS)[LOOKBACK] == found[LOOKBACK]


def test_the_spread_and_the_premium_are_their_means_worked_by_hand():
    items = compute(view_over(), NONE, {}).items
    iv = np.array([row["atm_iv_open"] for row in MARKET])
    realised = np.array([row["realised_var_1s"] for row in MARKET])
    lagged = np.array(
        [
            math.sqrt(SESSIONS * realised[place - 5 : place].mean())
            for place in range(5, len(realised))
        ]
    )
    spread = items["options.iv_minus_realised"]
    assert spread["value"] == pytest.approx((iv[5:] - lagged).mean(), rel=1e-12)
    assert spread["n"] == len(MARKET) - 5
    premium = items["options.variance_premium"]
    assert premium["value"] == pytest.approx(
        (iv**2 - SESSIONS * realised).mean(), rel=1e-12
    )
    assert "ex post" in premium["method"]
    assert "sessions per year" in premium["params"]["annualised"]


def test_a_null_day_is_left_out_of_the_means_and_never_filled():
    when = session_dates(3)
    rows = [
        market_row(when[0], 2_400_000, atm_iv_open=0.1, realised_var_1s=1e-4),
        market_row(when[1], 2_400_000, atm_iv_open=None, realised_var_1s=2e-4),
        market_row(when[2], 2_400_000, atm_iv_open=0.2, realised_var_1s=None),
    ]
    found = compute(view_over(rows), NONE, {}).items["options.variance_premium"]
    assert found["n"] == 1
    assert found["value"] == pytest.approx(0.01 - SESSIONS * 1e-4)


def test_the_latest_ranks_are_reported_and_atm_iv_carries_its_warning():
    output = compute(view_over(), NONE, {})
    market = market_of(view_over())
    rank, percentile = ranks(market.vix_close)
    assert output.items["options.vix_rank"]["value"] == rank[-1]
    assert output.items["options.vix_percentile"]["value"] == percentile[-1]
    assert output.items["options.vix_rank"]["n"] == len(MARKET) - 20
    assert "DTE pattern" in output.items["options.atm_iv_rank"]["params"]["reading"]
    rows = output.tables["options_rank"].to_pylist()
    assert rows[-1]["vix_rank"] == rank[-1]
    assert rows[0]["vix_rank"] is None


def test_its_figures_validate():
    output = compute(view_over(), NONE, {})
    assert set(output.figures) == {"options_rank", "options_iv_realised"}
    for figure in output.figures.values():
        figure_spec(figure)


def test_without_a_market_table_every_item_needs_one():
    items = compute(daily_view(NETS), NONE, {}).items
    assert set(items) == set(ITEMS)
    assert {found["needs"] for found in items.values()} == {"market table"}


def test_with_no_sessions_per_year_the_ranks_stand_and_the_premium_says_why():
    output = compute(view_over(sessions=None), NONE, {})
    assert output.items["options.vix_rank"]["value"] is not None
    found = output.items["options.variance_premium"]
    assert found["params"]["reason"] == "the run has no sessions per year"


def test_a_table_too_short_for_the_lag_blames_the_lag_not_a_missing_pair():
    found = compute(view_over(MARKET[:LOOKBACK]), NONE, {}).items
    assert found[PREMIUM]["value"] is not None
    assert found[SPREAD]["value"] is None
    assert found[SPREAD]["params"].get("reason") == (
        f"no day has the ATM IV and {LOOKBACK} sessions of realised variance before it"
    )


def test_no_iv_at_all_says_no_day_has_the_pair():
    rows = [row | {"atm_iv_open": None} for row in MARKET]
    found = compute(view_over(rows), NONE, {}).items
    assert found[PREMIUM]["value"] is None
    assert found[PREMIUM]["params"].get("reason") == (
        "no day has both the ATM IV and the realised variance"
    )


def test_a_rank_with_no_history_counts_known_values_only():
    rows = [row | {"vix_close": None} for row in MARKET]
    found = compute(view_over(rows), NONE, {}).items
    assert found[VIX_PERCENTILE]["params"].get("reason") == (
        "no known value has 20 known sessions before it"
    )
    assert found[VIX_RANK]["params"].get("reason") == (
        "no known value has 20 known sessions before it, or they do not vary"
    )
