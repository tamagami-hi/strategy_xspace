from datetime import date

import numpy as np
import pytest
from builders import day_row, trade_row, view_of

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.decisions import triggers
from ssp_worker.report import figure_spec

NONE = Seeded("1", np.random.default_rng(1))
DAYS = [date(2026, 10, 12), date(2026, 10, 13)]


def legs_view(rows):
    trades = [
        trade_row(DAYS[place % 2], net, trade_id=place + 1, **changed)
        for place, (net, changed) in enumerate(rows)
    ]
    return view_of([day_row(day, 1) for day in DAYS], trades)


def rows_of(output, breakdown):
    table = output.tables[triggers.NAME].to_pylist()
    return {row["bucket"]: row for row in table if row["breakdown"] == breakdown}


def test_each_exit_reason_counts_its_legs_and_what_they_earned_after_costs():
    view = legs_view(
        [
            (-300, {"exit_reason": "stop_loss"}),
            (-100, {"exit_reason": "stop_loss"}),
            (500, {"exit_reason": "target"}),
        ]
    )
    rows = rows_of(triggers.compute(view, NONE, {}), "exit_reason")
    assert (rows["stop_loss"]["legs"], rows["stop_loss"]["mean_net_pnl"]) == (2, -200.0)
    assert rows["stop_loss"]["total_net_pnl"] == -400.0
    assert rows["stop_loss"]["days"] == 2
    assert rows["target"]["legs"] == 1


def test_re_entries_are_split_by_their_count_from_first_entries():
    view = legs_view(
        [
            (100, {}),
            (-50, {"re_entry_count": 1}),
            (-70, {"re_entry_count": 1}),
            (30, {"re_entry_count": 4}),
        ]
    )
    output = triggers.compute(view, NONE, {})
    rows = rows_of(output, "re_entry")
    assert list(rows) == ["first entry", "re-entry 1", "re-entry 3+"]
    assert rows["re-entry 1"]["mean_net_pnl"] == -60.0
    count = output.items[triggers.RE_ENTRIES]
    assert (count["value"], count["n"]) == (3, 4)
    earned = output.items[triggers.RE_ENTRY_NET]
    assert earned["value"] == pytest.approx(np.mean([-50, -70, 30]))
    assert earned["ci"][0] < earned["value"] < earned["ci"][1]
    assert earned["params"]["reading"].startswith("fewer than 30 re-entered legs:")


def test_without_a_re_entry_its_earnings_say_so():
    output = triggers.compute(legs_view([(100, {})]), NONE, {})
    assert output.items[triggers.RE_ENTRIES]["value"] == 0
    found = output.items[triggers.RE_ENTRY_NET]
    assert found["value"] is None
    assert found["params"]["reason"] == "no leg was re-entered"
    assert "adjustment" in output.items[triggers.RE_ENTRIES]["params"]["reading"]


def test_an_unknown_leg_leaves_the_earnings_unknown():
    view = legs_view([(100, {"re_entry_count": 1}), (0, {"net_pnl": None})])
    found = triggers.compute(view, NONE, {}).items[triggers.RE_ENTRY_NET]
    assert found["value"] is None
    assert found["params"]["reason"] == "legs of unknown P&L: 1 of 2"


def test_the_figures_draw_both_breakdowns():
    view = legs_view([(100, {"exit_reason": "target", "re_entry_count": 1})])
    figures = triggers.compute(view, NONE, {}).figures
    assert sorted(figures) == sorted(triggers.ANALYSIS.figures)
    axes = {
        figure_spec(figure)["layout"]["yaxis"]["title"]["text"]
        for figure in figures.values()
    }
    assert axes == {"₹ per leg, mean with its 95% interval clustered by day"}
