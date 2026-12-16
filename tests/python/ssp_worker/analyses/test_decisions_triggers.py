from datetime import date

import numpy as np
import pytest
from builders import day_row, trade_row, view_of, with_event_log

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.decisions import triggers
from ssp_worker.report import figure_spec

NONE = Seeded("1", np.random.default_rng(1))
DAYS = [date(2026, 10, 12), date(2026, 10, 13)]
FIRST = "OPT:NFO:NIFTY:2026-10-13:2450000:CE"
SECOND = "OPT:NFO:NIFTY:2026-10-13:2450000:PE"
THIRD = "OPT:NFO:NIFTY:2026-10-13:2460000:CE"


def legs_view(rows):
    trades = [
        trade_row(DAYS[place % 2], net, trade_id=place + 1, **changed)
        for place, (net, changed) in enumerate(rows)
    ]
    return view_of([day_row(day, 1) for day in DAYS], trades)


def at(day, seconds):
    return int(day.strftime("%s")) * 1000 + seconds * 1000


def lazy(day, seconds, leg, key):
    return {
        "leg": leg,
        "key": key,
        "entry_ts": at(day, seconds),
        "entry_date": day,
    }


def logged(kind, day, seconds, leg, key, detail):
    return {
        "ts": at(day, seconds),
        "date": day,
        "kind": kind,
        "leg": leg,
        "key": key,
        "detail": detail,
    }


def armed(day, seconds, on, leg=2, by="ce_short"):
    return logged("lazy_armed", day, seconds, leg, None, {"by": by, "on": on})


def adjustment(day, seconds, leg, key, on, by="ce_short"):
    return logged("adjustment", day, seconds, leg, key, {"by": by, "on": on})


def adjusted_view(rows, events):
    return with_event_log(legs_view(rows), events)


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


def test_an_unknown_leg_leaves_the_earnings_unknown():
    view = legs_view([(100, {"re_entry_count": 1}), (0, {"net_pnl": None})])
    found = triggers.compute(view, NONE, {}).items[triggers.RE_ENTRY_NET]
    assert found["value"] is None
    assert found["params"]["reason"] == "legs of unknown P&L: 1 of 2"


def test_the_figures_draw_every_breakdown():
    view = adjusted_view(
        [
            (100, {"exit_reason": "target", "re_entry_count": 1}),
            (-40, lazy(DAYS[1], 5, 2, FIRST)),
        ],
        [armed(DAYS[1], 4, "stop_loss"), adjustment(DAYS[1], 4, 2, FIRST, "stop_loss")],
    )
    figures = triggers.compute(view, NONE, {}).figures
    assert sorted(figures) == sorted(triggers.ANALYSIS.figures)
    axes = {
        figure_spec(figure)["layout"]["yaxis"]["title"]["text"]
        for figure in figures.values()
    }
    assert axes == {"₹ per leg, mean with its 95% interval clustered by day"}


def two_adjustments(third=None):
    return adjusted_view(
        [
            (100, {}),
            (-300, lazy(DAYS[1], 61, 2, FIRST)),
            (500, lazy(DAYS[0], 31, 2, SECOND)),
            (
                -100,
                lazy(DAYS[0], 32, 3, THIRD) | (third or {}),
            ),
        ],
        [
            armed(DAYS[1], 59, "stop_loss"),
            adjustment(DAYS[1], 60, 2, FIRST, "stop_loss"),
            armed(DAYS[0], 29, "target", by="pe_short"),
            armed(DAYS[0], 29, "target", leg=3, by="pe_short"),
            adjustment(DAYS[0], 30, 2, SECOND, "target", by="pe_short"),
            adjustment(DAYS[0], 30, 3, THIRD, "target", by="pe_short"),
        ],
    )


def test_each_adjustment_is_scored_by_the_net_p_l_of_the_legs_it_added():
    output = triggers.compute(two_adjustments(), NONE, {})
    count = output.items[triggers.ADJUSTMENTS]
    assert (count["value"], count["n"], count["unit"]) == (2, 3, "adjustments")
    earned = output.items[triggers.ADJUSTMENT_NET]
    assert earned["value"] == pytest.approx(np.mean([400, -300]))
    assert earned["n"] == 2
    assert earned["ci"][0] < earned["value"] < earned["ci"][1]
    assert earned["params"]["reading"].startswith("fewer than 30 adjustments:")
    assert "the added legs' net P&L" in earned["method"]
    assert "holding on" not in earned["method"]


def test_each_adjusted_leg_is_counted_under_the_rule_that_opened_it():
    rows = rows_of(triggers.compute(two_adjustments(), NONE, {}), "adjustment")
    assert list(rows) == ["after ce_short's stop loss", "after pe_short's target"]
    assert rows["after ce_short's stop loss"]["legs"] == 1
    assert rows["after pe_short's target"]["legs"] == 2
    assert rows["after pe_short's target"]["mean_net_pnl"] == 200.0


def test_an_adjustment_matches_its_own_leg_entered_at_or_after_its_decision():
    view = adjusted_view(
        [
            (-50, lazy(DAYS[0], 10, 2, FIRST)),
            (70, lazy(DAYS[0], 21, 2, FIRST)),
            (90, lazy(DAYS[0], 40, 2, FIRST)),
        ],
        [
            armed(DAYS[0], 19, "stop_loss"),
            adjustment(DAYS[0], 20, 2, FIRST, "stop_loss"),
        ],
    )
    output = triggers.compute(view, NONE, {})
    assert output.items[triggers.ADJUSTMENT_NET]["value"] == 70.0
    assert output.items[triggers.ADJUSTMENTS]["n"] == 1


def test_one_stop_whose_lazy_legs_entered_at_different_seconds_is_one_adjustment():
    view = adjusted_view(
        [(-50, lazy(DAYS[0], 21, 2, FIRST)), (90, lazy(DAYS[0], 80, 3, SECOND))],
        [
            armed(DAYS[0], 19, "stop_loss"),
            armed(DAYS[0], 19, "stop_loss", leg=3),
            adjustment(DAYS[0], 20, 2, FIRST, "stop_loss"),
            adjustment(DAYS[0], 79, 3, SECOND, "stop_loss"),
        ],
    )
    output = triggers.compute(view, NONE, {})
    count = output.items[triggers.ADJUSTMENTS]
    assert (count["value"], count["n"]) == (1, 2)
    assert output.items[triggers.ADJUSTMENT_NET]["value"] == 40.0


def test_an_adjusted_leg_of_unknown_p_l_leaves_the_score_unknown():
    output = triggers.compute(two_adjustments({"net_pnl": None}), NONE, {})
    found = output.items[triggers.ADJUSTMENT_NET]
    assert found["value"] is None
    assert found["params"]["reason"] == "adjustments of unknown P&L: 1 of 2"
    assert output.items[triggers.ADJUSTMENTS]["value"] == 2


def test_a_log_without_lazy_legs_made_no_adjustment():
    view = adjusted_view([(100, {})], [])
    output = triggers.compute(view, NONE, {})
    assert output.items[triggers.ADJUSTMENTS]["value"] == 0
    found = output.items[triggers.ADJUSTMENT_NET]
    assert found["value"] is None
    assert found["params"]["reason"] == "no adjustment was made"
    assert "adjustment" not in {
        row["breakdown"] for row in output.tables["triggers"].to_pylist()
    }


UNNAMED = {
    "no log": (None, "the run keeps no decision log to name its adjustments"),
    "older engine": (
        [logged("lazy_armed", DAYS[0], 1, 2, None, {"by": "ce_short"})],
        "the run's engine did not name adjustments: run it again to score them",
    ),
}


@pytest.mark.parametrize("name", UNNAMED)
def test_a_log_that_cannot_name_every_adjustment_leaves_them_unknown(name):
    events, reason = UNNAMED[name]
    view = legs_view([(100, {})])
    if events is not None:
        view = with_event_log(view, events)
    output = triggers.compute(view, NONE, {})
    for key in (triggers.ADJUSTMENTS, triggers.ADJUSTMENT_NET):
        assert output.items[key]["value"] is None
        assert output.items[key]["params"]["reason"] == reason
