from datetime import date

import numpy as np
import pytest
from decision_views import positions_view, straddle

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.decisions import events
from ssp_worker.event_days import event_rows, read_events
from ssp_worker.inputs import EventDays, InputRefused

NONE = Seeded("1", np.random.default_rng(1))
BUDGET = date(2026, 2, 2)
POLICY = date(2026, 2, 6)
QUIET = date(2026, 2, 3)
OUTSIDE = date(2026, 3, 10)
LISTED = {
    "days": [
        {"date": BUDGET.isoformat(), "kind": "budget"},
        {"date": BUDGET.isoformat(), "kind": "results"},
        {"date": POLICY.isoformat(), "kind": "policy"},
    ],
    "spans": [{"first_day": "2026-02-01", "last_day": "2026-02-28"}],
}


def view_with(held, listed=LISTED):
    return read_events(listed, positions_view(held))


def rows_of(output, breakdown):
    return [
        (row["bucket"], row["positions"], row["mean_net_pnl"])
        for row in output.tables[events.NAME].to_pylist()
        if row["breakdown"] == breakdown
    ]


NIFTY = frozenset({"NIFTY"})


def test_the_job_s_calendar_reads_as_each_day_s_kinds_and_the_spans():
    found = read_events(LISTED, positions_view([])).events
    assert found.kinds_on(BUDGET, NIFTY) == ("budget", "results")
    assert found.kinds_on(QUIET, NIFTY) == ()
    assert found.kinds_on(OUTSIDE, NIFTY) is None
    listed_only = EventDays({OUTSIDE: ("election",)}, ())
    assert listed_only.kinds_on(OUTSIDE, NIFTY) == ("election",)


STOCKS = {
    "days": [
        {"date": BUDGET.isoformat(), "kind": "budget", "underlying": None},
        {"date": POLICY.isoformat(), "kind": "results", "underlying": "TCS"},
        {"date": QUIET.isoformat(), "kind": "results", "underlying": "INFY"},
    ],
    "spans": [{"first_day": "2026-02-01", "last_day": "2026-02-28"}],
}


def test_an_event_with_an_underlying_marks_only_that_underlying_s_positions():
    found = read_events(STOCKS, positions_view([])).events
    assert found.kinds_on(BUDGET, NIFTY) == ("budget",)
    assert found.kinds_on(BUDGET, frozenset({"TCS"})) == ("budget",)
    assert found.kinds_on(POLICY, NIFTY) == ()
    assert found.kinds_on(POLICY, frozenset({"TCS"})) == ("results",)
    assert found.kinds_on(POLICY, frozenset({"TCS", "INFY"})) == ("results",)
    assert found.kinds_on(QUIET, frozenset({"TCS"})) == ()
    assert found.kinds_on(OUTSIDE, frozenset({"TCS"})) is None


def test_a_position_whose_underlying_is_not_known_is_unknown_on_a_stock_s_day():
    found = read_events(STOCKS, positions_view([])).events
    assert found.kinds_on(POLICY, None) is None
    assert found.kinds_on(BUDGET, None) == ("budget",)
    assert found.kinds_on(date(2026, 2, 9), None) == ()


def test_one_stock_s_results_day_leaves_an_index_position_on_it_a_none_day():
    held = [
        straddle(POLICY, 1, 400),
        straddle(POLICY, 2, -100, underlying="TCS"),
    ]
    output = events.compute(view_with(held, STOCKS), NONE, {})
    assert rows_of(output, "event_day") == [("event", 1, -100.0), ("none", 1, 400.0)]
    assert rows_of(output, "kind") == [("results", 1, -100.0)]


def test_no_calendar_in_the_job_leaves_the_view_without_one():
    view = positions_view([])
    assert read_events(None, view) is view


@pytest.mark.parametrize(
    "listed",
    [
        {"days": [{"date": "2026-02-30", "kind": "budget"}], "spans": []},
        {"days": [{"date": "2026-02-02"}], "spans": []},
        {"days": [], "spans": [{"first_day": "2026-02-02"}]},
        {"days": [], "spans": [{"first_day": "2026-02-03", "last_day": "2026-02-02"}]},
        {"days": []},
        [],
    ],
)
def test_a_malformed_calendar_refuses_the_job(listed):
    with pytest.raises(InputRefused, match="event days"):
        read_events(listed, positions_view([]))


def test_positions_split_by_event_day_and_by_each_kind_of_their_day():
    held = [
        straddle(BUDGET, 1, 400),
        straddle(QUIET, 2, -100),
        straddle(POLICY, 3, 200),
        straddle(QUIET, 4, -300),
    ]
    output = events.compute(view_with(held), NONE, {})
    assert rows_of(output, "event_day") == [("event", 2, 300.0), ("none", 2, -200.0)]
    assert rows_of(output, "kind") == [
        ("budget", 1, 400.0),
        ("policy", 1, 200.0),
        ("results", 1, 400.0),
    ]
    day = output.items[events.EVENT_DAY]
    assert (day["value"], day["n"], day["unit"]) == (4, 4, "positions")
    assert "unknown" not in day["params"]
    assert set(output.figures) == {"events_event_day", "events_kind"}


def test_a_day_no_event_lists_outside_every_span_stays_unknown():
    held = [straddle(OUTSIDE, 1, 100), straddle(QUIET, 2, 50)]
    output = events.compute(view_with(held), NONE, {})
    assert rows_of(output, "event_day") == [("none", 1, 50.0)]
    day = output.items[events.EVENT_DAY]
    assert (day["value"], day["n"]) == (1, 2)
    assert day["params"]["unknown"] == (
        "1 of 2 positions entered on a day the event calendar does not cover: "
        "no event lists it and no span holds it"
    )


def test_a_listed_day_outside_every_span_still_reads_as_its_events():
    held = [straddle(OUTSIDE, 1, 100)]
    listed = {"days": [{"date": OUTSIDE.isoformat(), "kind": "election"}], "spans": []}
    output = events.compute(view_with(held, listed), NONE, {})
    assert rows_of(output, "event_day") == [("event", 1, 100.0)]
    assert rows_of(output, "kind") == [("election", 1, 100.0)]


def test_without_a_calendar_every_item_is_unknown_and_says_why():
    output = events.compute(positions_view([straddle(QUIET, 1, 100)]), NONE, {})
    for found in output.items.values():
        assert (found["value"], found["n"]) == (None, 1)
        assert found["params"]["reason"] == events.NO_CALENDAR
    assert output.figures == {}


def test_an_empty_calendar_leaves_every_day_unknown():
    output = events.compute(
        view_with([straddle(QUIET, 1, 100)], {"days": [], "spans": []}), NONE, {}
    )
    assert output.tables[events.NAME].num_rows == 0
    assert output.items[events.EVENT_DAY]["value"] == 0


class Rows:
    def __init__(self, answers):
        self.answers = answers

    def fetchall(self):
        return self.answers


class Connection:
    def __init__(self):
        self.asked = []

    def execute(self, query):
        self.asked.append(query)
        if "market_event_spans" in query:
            return Rows([(date(2026, 2, 1), date(2026, 2, 28))])
        return Rows([(BUDGET, "budget", None), (POLICY, "results", "TCS")])


def test_the_supervisor_lists_the_admin_s_events_and_spans_for_the_job():
    assert event_rows(Connection()) == {
        "days": [
            {"date": "2026-02-02", "kind": "budget", "underlying": None},
            {"date": "2026-02-06", "kind": "results", "underlying": "TCS"},
        ],
        "spans": [{"first_day": "2026-02-01", "last_day": "2026-02-28"}],
    }


def test_an_entry_day_moves_no_other_position_s_bucket():
    held = [straddle(BUDGET, 1, 400), straddle(QUIET, 2, -100)]
    whole = events.compute(view_with(held), NONE, {})
    alone = events.compute(view_with(held[:1]), NONE, {})
    assert rows_of(whole, "kind") == rows_of(alone, "kind")


def test_a_kind_of_event_splits_on_the_run_s_days_not_on_its_own():
    quiet = [date(2026, 2, day) for day in (3, 4, 5, 9, 10, 11, 12, 13, 16, 17)]
    budgets = [date(2026, 2, day) for day in (18, 19, 20, 23, 24)]
    listed = {
        "days": [{"date": day.isoformat(), "kind": "budget"} for day in budgets],
        "spans": [{"first_day": "2026-02-01", "last_day": "2026-02-28"}],
    }
    held = [straddle(day, place + 1, 100) for place, day in enumerate(quiet + budgets)]
    output = events.compute(view_with(held, listed), NONE, {})
    budget = next(
        row
        for row in output.tables[events.NAME].to_pylist()
        if row["breakdown"] == "kind"
    )
    assert (budget["first_half_count"], budget["second_half_count"]) == (0, 5)
    assert budget["sign_holds_in_halves"] is None
