import math

import numpy as np
import pytest
from builders import daily_view, fixed_market, fixed_series, market_row, session_dates

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.options import (
    ITEMS,
    IV_PERCENTILE,
    IV_RANK,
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
    held = rows[0]["date"]
    return daily_view([100], market=rows, start=start, held_from=held, **settings)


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
    closes = np.array([row["spot_close"] for row in MARKET], dtype=float)
    returns = np.log(closes[1:] / closes[:-1])
    lagged = np.array(
        [
            math.sqrt(SESSIONS * (returns[place - 6 : place - 1] ** 2).mean())
            for place in range(6, len(closes))
        ]
    )
    spread = items["options.iv_minus_realised"]
    assert spread["value"] == pytest.approx((iv[6:] - lagged).mean(), rel=1e-12)
    assert spread["n"] == len(MARKET) - 6
    premium = items["options.variance_premium"]
    opens = np.array([row["spot_open"] for row in MARKET], dtype=float)
    after = np.log(opens[1:] / opens[:-1])
    expected = (iv[:-1] ** 2 - SESSIONS * after**2).mean()
    assert premium["value"] == pytest.approx(expected, rel=1e-12)
    assert premium["n"] == len(MARKET) - 1
    assert "ex post" in premium["method"]
    assert "the next session's open" in premium["method"]
    assert "night after" in premium["params"]["annualised"]
    assert "sessions per year" in premium["params"]["annualised"]
    assert "close-to-close" in spread["params"]["annualised"]


def test_a_null_day_is_left_out_of_the_means_and_never_filled():
    when = session_dates(4)
    rows = [
        market_row(when[0], 2_400_000, atm_iv_open=0.1),
        market_row(when[1], 2_424_000, atm_iv_open=None),
        market_row(when[2], 2_448_240, atm_iv_open=0.2),
        market_row(when[3], 2_472_722, atm_iv_open=0.3, spot_open=None),
    ]
    found = compute(view_over(rows), NONE, {}).items["options.variance_premium"]
    assert found["n"] == 1
    assert found["value"] == pytest.approx(0.01 - SESSIONS * math.log(1.01) ** 2)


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
        f"no day has the ATM IV and {LOOKBACK} close-to-close returns before it"
    )


NEEDED = "an ATM IV needs a risk-free rate in force and a quote"
NO_HISTORY = "no known value has 20 known sessions before it"
SESSIONS_KNOWN = "the ATM IV at the {} is known on {} of 200 sessions: " + NEEDED


def reason_over(rows, key):
    found = compute(view_over(rows), NONE, {}).items[key]
    assert found["value"] is None
    return found["params"].get("reason")


def knowing(column, count):
    return [
        row if place < count else row | {column: None}
        for place, row in enumerate(MARKET)
    ]


@pytest.mark.parametrize("key", [SPREAD, PREMIUM])
def test_no_iv_at_the_open_counts_the_sessions_and_says_what_one_needs(key):
    assert len(MARKET) == 200
    rows = knowing("atm_iv_open", 0)
    assert reason_over(rows, key) == SESSIONS_KNOWN.format("open", 0)


@pytest.mark.parametrize("key", [IV_RANK, IV_PERCENTILE])
def test_no_iv_at_the_close_counts_the_sessions_and_says_what_one_needs(key):
    rows = knowing("atm_iv_close", 0)
    assert reason_over(rows, key) == SESSIONS_KNOWN.format("close", 0)


@pytest.mark.parametrize("key", [IV_RANK, IV_PERCENTILE])
def test_too_few_ivs_at_the_close_count_the_sessions_and_the_history(key):
    rows = knowing("atm_iv_close", 20)
    counted = SESSIONS_KNOWN.format("close", 20)
    assert reason_over(rows, key) == f"{NO_HISTORY}; {counted}"


def test_a_short_table_whose_every_iv_is_known_blames_the_history_alone():
    assert reason_over(MARKET[:5], IV_RANK) == NO_HISTORY


def test_a_few_ivs_with_no_lag_say_both_what_is_short_and_what_is_known():
    rows = knowing("atm_iv_open", LOOKBACK)
    counted = SESSIONS_KNOWN.format("open", LOOKBACK)
    assert reason_over(rows, SPREAD) == (
        f"no day has the ATM IV and {LOOKBACK} close-to-close returns before "
        f"it; {counted}"
    )


def test_ivs_with_no_close_do_not_blame_the_rate():
    rows = [row | {"spot_open": None} for row in MARKET]
    assert reason_over(rows, PREMIUM) == (
        "no day has both the ATM IV and the return to the next session's open"
    )


def test_a_rank_with_no_history_counts_known_values_only():
    rows = [row | {"vix_close": None} for row in MARKET]
    assert reason_over(rows, VIX_PERCENTILE) == NO_HISTORY
    assert reason_over(rows, VIX_RANK) == NO_HISTORY


@pytest.mark.parametrize(
    ("key", "column"), [(VIX_RANK, "vix_close"), (IV_RANK, "atm_iv_close")]
)
def test_a_rank_over_values_that_do_not_vary_says_only_that(key, column):
    rows = [row | {column: 1500} for row in MARKET]
    assert reason_over(rows, key) == "the sessions ranked do not vary"


@pytest.mark.parametrize("key", [VIX_RANK, VIX_PERCENTILE, IV_RANK, IV_PERCENTILE])
def test_a_rank_names_the_day_it_is_for(key):
    last = MARKET[-1]["date"].isoformat()
    found = compute(view_over(), NONE, {}).items[key]
    assert found["params"].get("date") == last
    rows = [*MARKET[:-1], MARKET[-1] | {"vix_close": None, "atm_iv_close": None}]
    earlier = compute(view_over(rows), NONE, {}).items[key]
    assert earlier["params"].get("date") == MARKET[-2]["date"].isoformat()


def test_an_unknown_rank_names_no_day():
    rows = knowing("atm_iv_close", 0)
    found = compute(view_over(rows), NONE, {}).items[IV_RANK]
    assert "date" not in found["params"]


def test_without_a_market_table_an_item_keeps_its_method_and_unit():
    known = compute(view_over(), NONE, {}).items
    missing = compute(daily_view(NETS), NONE, {}).items
    for key in ITEMS:
        assert missing[key]["method"] == known[key]["method"]
        assert missing[key]["unit"] == known[key]["unit"]


def names_in(output, figure):
    return [trace["name"] for trace in figure_spec(output.figures[figure])["data"]]


def title_of(output, figure):
    return figure_spec(output.figures[figure])["layout"]["title"]["text"]


def test_the_legends_are_names_a_reader_knows():
    output = compute(view_over(), NONE, {})
    assert names_in(output, "options_rank") == [
        "India VIX rank",
        "India VIX percentile",
        "ATM IV rank",
        "ATM IV percentile",
    ]
    assert names_in(output, "options_iv_realised") == [
        "ATM IV at the open",
        "Realised, open to the next open",
    ]
    assert output.tables["options_rank"].column_names == [
        "date",
        "vix_rank",
        "vix_percentile",
        "atm_iv_rank",
        "atm_iv_percentile",
    ]


def test_a_series_with_no_known_value_is_not_drawn_nor_named_in_the_title():
    rows = [row | {"atm_iv_open": None, "atm_iv_close": None} for row in MARKET]
    output = compute(view_over(rows), NONE, {})
    assert names_in(output, "options_rank") == [
        "India VIX rank",
        "India VIX percentile",
    ]
    assert names_in(output, "options_iv_realised") == [
        "Realised, open to the next open"
    ]
    assert "ATM IV" not in title_of(output, "options_iv_realised")
    unread = [row | {"spot_open": None} for row in MARKET]
    output = compute(view_over(unread), NONE, {})
    assert names_in(output, "options_iv_realised") == ["ATM IV at the open"]
    assert "realised" not in title_of(output, "options_iv_realised")


def test_a_figure_with_nothing_known_is_not_drawn():
    nothing = {name: None for name in ("vix_close", "atm_iv_open", "atm_iv_close")}
    rows = [row | nothing | {"spot_open": None} for row in MARKET]
    output = compute(view_over(rows), NONE, {})
    assert output.figures == {}
    assert set(output.tables) == {"options_rank", "options_iv_realised"}
