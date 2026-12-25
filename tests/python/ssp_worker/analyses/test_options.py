import numpy as np
import pytest
from builders import daily_view, every_entry_at, fixed_market, fixed_series

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.options import (
    ITEMS,
    PREMIUM_HOLD,
    RANK_WINDOW,
    SPREAD_HOLD,
    compute,
    ranks,
)
from ssp_worker.hold_variance import NO_HOURS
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


LAST_DAY_RANKS = (
    "options.vix_rank",
    "options.vix_percentile",
    "options.atm_iv_rank",
    "options.atm_iv_percentile",
)


def test_no_item_reports_the_last_day_s_rank_or_percentile():
    output = compute(view_over(), NONE, {})
    assert set(output.items) == {PREMIUM_HOLD, SPREAD_HOLD}
    assert set(ITEMS) == {PREMIUM_HOLD, SPREAD_HOLD}
    assert [key for key in LAST_DAY_RANKS if key in output.items] == []


def test_the_rank_table_keeps_each_session_s_rank_from_the_sessions_before():
    output = compute(view_over(), NONE, {})
    rank, percentile = ranks(market_of(view_over()).vix_close)
    rows = output.tables["options_rank"].to_pylist()
    assert rows[-1]["vix_rank"] == rank[-1]
    assert rows[-1]["vix_percentile"] == percentile[-1]
    assert rows[0]["vix_rank"] is None


def test_its_figures_validate():
    output = compute(view_over(), NONE, {})
    assert set(output.figures) == {"options_rank"}
    for figure in output.figures.values():
        figure_spec(figure)


def test_without_a_market_table_every_item_needs_one():
    items = compute(daily_view(NETS), NONE, {}).items
    assert set(items) == set(ITEMS)
    assert {found["needs"] for found in items.values()} == {"market table"}


@pytest.mark.parametrize("key", [PREMIUM_HOLD, SPREAD_HOLD])
def test_a_job_with_no_session_hours_leaves_the_premium_unknown_saying_why(key):
    found = compute(every_entry_at(view_over(), 0.12), NONE, {}).items[key]
    assert found["value"] is None
    assert found["params"]["reason"] == f"on 1 day, 1 of 1 legs: {NO_HOURS}"
    assert found["params"]["counted"] == "legs"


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
        "India VIX, its place from its lowest to its highest",
        "India VIX, the share of earlier days below it",
        "option volatility, its place from its lowest to its highest",
        "option volatility, the share of earlier days below it",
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
        "India VIX, its place from its lowest to its highest",
        "India VIX, the share of earlier days below it",
    ]


def test_a_figure_with_nothing_known_is_not_drawn():
    nothing = {name: None for name in ("vix_close", "atm_iv_open", "atm_iv_close")}
    rows = [row | nothing | {"spot_open": None} for row in MARKET]
    output = compute(view_over(rows), NONE, {})
    assert output.figures == {}
    assert set(output.tables) == {"options_rank", "options_variance_premium"}
