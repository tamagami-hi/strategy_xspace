from dataclasses import replace
from datetime import date

import numpy as np
import pytest
from builders import day_row, trade_row, view_of
from decision_views import at

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.decisions import costs

NONE = Seeded("1", np.random.default_rng(1))
DAY = date(2026, 10, 12)
NEXT = date(2026, 10, 13)
HALF = 5_000_000


def sold(day, trade_id, entry_price, exit_price, **changed):
    return trade_row(
        day,
        0,
        trade_id=trade_id,
        entry_ts=at(day, 9, 20),
        exit_ts=at(day, 15, 0),
        entry_price=entry_price,
        exit_price=exit_price,
        quantity=75,
        **changed,
    )


def settings(ppb=None, scope=None):
    found = {"slippage_pct_ppb": ppb}
    return found if scope is None else found | {"slippage_scope": scope}


def view_with(trades, days, ppb=None, scope=None):
    view = view_of(days, trades)
    view.record["settings"] = settings(ppb, scope)
    return view


def test_each_fill_s_percentage_is_summed_and_rounded_up_by_the_day():
    trades = [sold(DAY, 1, 10_001, 9_003), sold(DAY, 2, 20_003, 0)]
    days = [day_row(DAY, 0, gross_pnl=100_000, charges=1_000, net_pnl=99_000)]
    nano = (10_001 + 9_003 + 20_003 + 0) * HALF * 75
    line = -(-nano // 10**9)
    assert costs.day_lines(view_with(trades, days), HALF, "every_fill") == {DAY: line}


def test_the_scope_leaves_out_exits_or_entries_and_a_settlement_always():
    trades = [
        sold(DAY, 1, 10_000, 8_000),
        sold(DAY, 2, 10_000, 500, exit_reason="expiry"),
    ]
    view = view_with(trades, [day_row(DAY, 0)])
    entries = 2 * 10_000 * HALF * 75 // 10**9
    exits = 8_000 * HALF * 75 // 10**9
    assert costs.day_lines(view, HALF, "entry_only") == {DAY: entries}
    assert costs.day_lines(view, HALF, "exit_only") == {DAY: exits}
    assert costs.day_lines(view, HALF, "every_fill") == {DAY: entries + exits}


def test_an_exit_on_the_next_day_counts_on_that_day():
    trade = sold(DAY, 1, 10_000, 8_000) | {"exit_ts": at(NEXT, 9, 30)}
    view = view_with([trade], [day_row(DAY, 0), day_row(NEXT, 0)])
    lines = costs.day_lines(view, HALF, "every_fill")
    assert lines == {DAY: 10_000 * HALF * 75 // 10**9, NEXT: 8_000 * HALF * 75 // 10**9}


def test_the_view_s_own_percentage_gives_back_its_own_net():
    trades = [sold(DAY, 1, 10_000, 8_000)]
    line = (10_000 + 8_000) * HALF * 75 // 10**9
    days = [
        day_row(
            DAY,
            0,
            gross_pnl=150_000,
            charges=2_000,
            pct_slippage=line,
            net_pnl=150_000 - line - 2_000,
        )
    ]
    output = costs.compute(view_with(trades, days, ppb=HALF), NONE, {})
    found = output.items[costs.KEYS[HALF]]
    assert found["value"] == 150_000 - line - 2_000
    assert found["params"]["agrees_with_view"] is True
    assert output.items[costs.KEYS[0]]["value"] == 150_000 - 2_000
    rows = {row["slippage_pct"]: row for row in output.tables[costs.NAME].to_pylist()}
    assert rows[0.02]["slippage_paise"] == (10_000 + 8_000) * 20_000_000 * 75 // 10**9
    assert rows[0.0]["share_of_zero"] == 1.0


def test_a_fill_s_moved_price_lands_on_its_tick_as_rust_s_view_rounds_it():
    second = sold(DAY, 2, 3, 6, entry_fill_id=3, exit_fill_id=4)
    trades = [sold(DAY, 1, 10_001, 9_003), second]
    view = replace(view_with(trades, [day_row(DAY, 0)]), fill_ticks={1: 5, 2: 5, 3: 5})
    sale, purchase = (10_001 - 9_950) * 75, (9_050 - 9_003) * 75
    floored_sale, unticked = 0, 6 * HALF * 75
    nano = (sale + purchase + floored_sale) * 10**9 + unticked
    assert costs.day_lines(view, HALF, "every_fill") == {DAY: -(-nano // 10**9)}
    assert costs.day_lines(view, 0, "every_fill") == {DAY: 0}


def test_a_future_s_moved_sale_is_rounded_to_its_tick_and_never_floored():
    trades = [sold(DAY, 1, 40, 40, option_type=None, strike=None)]
    view = replace(view_with(trades, [day_row(DAY, 0)]), fill_ticks={1: 15, 2: 15})
    option = replace(view, trades=view_with([sold(DAY, 1, 40, 40)], []).trades)
    most = 900_000_000
    assert costs.day_lines(view, most, "entry_only") == {DAY: 40 * 75}
    assert costs.day_lines(option, most, "entry_only") == {DAY: (40 - 15) * 75}


def test_a_view_with_its_fill_ticks_agrees_with_its_own_ticked_line():
    trades = [sold(DAY, 1, 10_001, 9_003)]
    line = (10_001 - 9_950) * 75 + (9_050 - 9_003) * 75
    days = [
        day_row(
            DAY,
            0,
            gross_pnl=150_000,
            charges=2_000,
            pct_slippage=line,
            net_pnl=150_000 - line - 2_000,
        )
    ]
    plain = view_with(trades, days, ppb=HALF)
    output = costs.compute(plain, NONE, {})
    assert output.items[costs.KEYS[HALF]]["value"] is None
    ticked = replace(plain, fill_ticks={1: 5, 2: 5})
    found = costs.compute(ticked, NONE, {}).items[costs.KEYS[HALF]]
    assert found["value"] == 150_000 - line - 2_000
    assert found["params"]["agrees_with_view"] is True


def test_a_view_whose_own_line_disagrees_is_not_mirrored():
    days = [day_row(DAY, 0, gross_pnl=10, charges=0, pct_slippage=999, net_pnl=-989)]
    output = costs.compute(
        view_with([sold(DAY, 1, 10_000, 8_000)], days, ppb=HALF), NONE, {}
    )
    found = output.items[costs.KEYS[HALF]]
    assert found["value"] is None
    assert "1 day" in found["params"]["reason"]


def test_an_unknown_day_leaves_every_level_unknown():
    days = [day_row(DAY, 0, gross_pnl=None, charges=None, net_pnl=None)]
    output = costs.compute(view_with([sold(DAY, 1, 10_000, 8_000)], days), NONE, {})
    found = output.items[costs.KEYS[0]]
    assert found["value"] is None
    assert found["params"]["reason"] == "days of unknown gross P&L or charges: 1 of 1"


def beside_a_lost_day(**changed):
    entered = {"first_entry_ts": at(DAY, 9, 20), "charges": 1_000, "trades": 0}
    lost = {"status": "no_data", "kept": False, "gross_pnl": None, "net_pnl": None}
    later = date(2026, 10, 14)
    days = [
        day_row(DAY, 100, **(entered | changed)),
        day_row(NEXT, None, charges=None, data_source="candles", **lost),
        day_row(later, 0, trades=1, gross_pnl=150_000, charges=2_000, net_pnl=148_000),
    ]
    return view_with([sold(later, 2, 10_000, 8_000)], days)


@pytest.mark.parametrize(
    "changed",
    [{}, {"first_entry_ts": None, "trades": 1}],
    ids=["its entry", "its exit"],
)
def test_a_kept_day_short_of_a_left_out_position_s_fill_shows_no_level(changed):
    output = costs.compute(beside_a_lost_day(**changed), NONE, {})
    for key in costs.KEYS.values():
        assert output.items[key]["value"] is None
        assert output.items[key]["params"]["reason"] == (
            "a position left out with a lost day has fills on 1 kept day, which are "
            "not among this view's trades, so the levels cannot be worked from them"
        )


def test_an_order_that_never_filled_before_a_lost_day_hides_no_level():
    output = costs.compute(beside_a_lost_day(charges=0), NONE, {})
    assert output.items[costs.KEYS[0]]["value"] is not None


def test_an_absent_scope_is_every_fill_as_rust_reads_it():
    output = costs.compute(
        view_with([sold(DAY, 1, 10_000, 8_000)], [day_row(DAY, 100)]), NONE, {}
    )
    assert output.items[costs.KEYS[0]]["params"]["scope"] == "every_fill"


def test_a_removed_day_counts_nothing():
    days = [day_row(DAY, 0, kept=False, removed_by="dte", gross_pnl=0, charges=0)]
    output = costs.compute(view_with([], days), NONE, {})
    assert output.items[costs.KEYS[20_000_000]]["value"] == 0
    assert output.items[costs.KEYS[20_000_000]]["n"] == 0


def test_the_figure_draws_the_four_levels():
    days = [day_row(DAY, 0, gross_pnl=150_000, charges=2_000, net_pnl=148_000)]
    output = costs.compute(view_with([sold(DAY, 1, 10_000, 8_000)], days), NONE, {})
    assert list(output.figures) == [costs.NAME]
    assert pytest.approx(output.items[costs.KEYS[0]]["value"]) == 148_000


def test_each_level_is_labelled_charges_as_run():
    days = [day_row(DAY, 0, gross_pnl=150_000, charges=2_000, net_pnl=148_000)]
    output = costs.compute(view_with([sold(DAY, 1, 10_000, 8_000)], days), NONE, {})
    for key in costs.KEYS.values():
        assert output.items[key]["params"]["charges"].startswith("charges as run")
        assert "charges as run" in output.items[key]["method"]
    title = output.figures[costs.NAME].layout.title.text
    assert title.endswith("charges as run")


def test_an_unknown_level_is_labelled_charges_as_run_too():
    days = [day_row(DAY, 0, gross_pnl=None, charges=None, net_pnl=None)]
    found = costs.compute(view_with([], days), NONE, {}).items[costs.KEYS[0]]
    assert found["params"]["charges"].startswith("charges as run")
