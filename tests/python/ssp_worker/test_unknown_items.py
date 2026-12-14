from dataclasses import replace
from datetime import date, datetime, time

import numpy as np
import pytest
from builders import (
    daily_view,
    day_row,
    every_entry_at,
    fixed_market,
    fixed_series,
    gap_days,
    gap_row,
    session_dates,
    table_of,
    trade_row,
    view_of,
    with_event_log,
    with_fills,
)

from ssp_worker.analyses import ANALYSES, FULL
from ssp_worker.analyses.base import Seeded
from ssp_worker.event_days import read_events
from ssp_worker.inputs import VIEW_TRADES
from ssp_worker.market_hours import IST, Session

NETS = fixed_series()["daily_pnl"]
MARKET = fixed_market()
FIRST = MARKET[-len(NETS)]["date"]
RATES = [{"effective_from": "2020-01-01", "rate_ppb": 65_000_000}]
HELD = {"capital": 5_000_000, "rates": RATES, "sessions": 248.0}
REPS = {"reps": 99}
ENTRY_IV = 0.12
TRADED = next(place for place, net in enumerate(NETS) if net)
SWEPT = 200_000
NEEDS_NO_NET = {
    "scorecard.sessions",
    "breaks.bocpd.underlying",
    "options.iv_minus_realised_hold",
    "options.variance_premium_hold",
    "entry.positions",
    "filters.vix_percentile",
    "filters.gap_size",
    "described.day_shape",
    "described.iv_minus_realised",
    "exits.mae_share",
    "exits.mfe_share",
    "exits.premium_captured",
    "triggers.re_entries",
    "triggers.adjustments",
    "events.event_day",
    "events.kind",
}


HISTORY = MARKET[0]["date"]
HOURS = tuple(
    Session(exchange, time(9, 15), time(15, 30), date(2020, 1, 1))
    for exchange in ("NSE", "BSE")
)
CALENDAR = {
    "days": [{"date": FIRST.isoformat(), "kind": "policy"}],
    "spans": [{"first_day": HISTORY.isoformat(), "last_day": "2099-12-31"}],
}


def in_session(view):
    rows = view.trades.to_pylist()
    for row in rows:
        entry = datetime.combine(row["entry_date"], time(10), IST)
        row["entry_ts"] = int(entry.timestamp() * 1000)
        row["exit_ts"] = row["entry_ts"] + 3_600_000
        row["mae"], row["mfe"] = -SWEPT, SWEPT
    view = replace(view, trades=table_of(rows, VIEW_TRADES))
    return replace(view, hours=HOURS, closed=frozenset())


def known_view():
    view = daily_view(NETS, market=MARKET, start=FIRST, held_from=HISTORY, **HELD)
    view = every_entry_at(in_session(view), ENTRY_IV)
    return with_event_log(read_events(CALENDAR, with_fills(view)), [])


def view_with_an_unknown_day():
    when = session_dates(len(NETS), FIRST)
    rows = [day_row(day, net) for day, net in zip(when, NETS)]
    trades = [
        trade_row(day, net, trade_id=place + 1)
        for place, (day, net) in enumerate(zip(when, NETS))
        if net
    ]
    rows[TRADED] = rows[TRADED] | {"net_pnl": None, "charges": None}
    trades[0] = trades[0] | {"net_pnl": None, "charges": None}
    rows = [gap_row(day) for day in gap_days(HISTORY, FIRST)] + rows
    view = in_session(view_of(rows, trades, MARKET, **HELD))
    return with_event_log(read_events(CALENDAR, every_entry_at(view, ENTRY_IV)), [])


VIEWS = {
    "an unknown day": view_with_an_unknown_day,
    "no market table": lambda: daily_view(NETS, start=FIRST, **HELD),
    "no capital": lambda: daily_view(
        NETS, market=MARKET, start=FIRST, held_from=HISTORY
    ),
    "three days": lambda: daily_view(NETS[:3], market=MARKET[:40], **HELD),
    "flat days": lambda: daily_view(
        [0] * 30, market=MARKET, start=FIRST, held_from=HISTORY, **HELD
    ),
}


def items_of(view):
    seeded = Seeded("7", np.random.default_rng(7))
    found = {}
    for name in FULL:
        found |= ANALYSES[name].compute(view, seeded, REPS).items
    return found


@pytest.fixture(scope="module")
def known():
    return items_of(known_view())


@pytest.fixture(scope="module")
def found():
    return {name: items_of(view()) for name, view in VIEWS.items()}


def test_the_known_view_knows_all_but_its_rule_regimes_and_an_empty_tercile(known):
    assert {key for key, item in known.items() if item["value"] is None} == {
        "conditional.regimes",
        "conditioning.high",
        "entry.dte0_less_dte1",
        "exits.mtm_path",
        "triggers.re_entry_net_pnl",
        "triggers.adjustment_net_pnl",
        "tail.worst_intraday_on_margin",
    }


@pytest.mark.parametrize("name", VIEWS)
def test_an_item_has_the_same_method_whether_known_or_not(known, found, name):
    methods = {key: item["method"] for key, item in found[name].items()}
    assert methods == {key: known[key]["method"] for key in methods}


@pytest.mark.parametrize("name", ["an unknown day", "no market table"])
def test_an_item_has_the_same_unit_whether_known_or_not(known, found, name):
    units = {key: item["unit"] for key, item in found[name].items()}
    assert units == {key: known[key]["unit"] for key in units}


def test_an_unknown_day_leaves_every_number_that_needs_no_net_known(known, found):
    items = found["an unknown day"]
    assert {
        key for key, item in items.items() if item["value"] is not None
    } == NEEDS_NO_NET
    for key in NEEDS_NO_NET:
        assert items[key]["value"] == known[key]["value"]


@pytest.mark.parametrize("name", VIEWS)
def test_no_reason_lists_alternatives(found, name):
    for key, item in found[name].items():
        assert ", or " not in item["params"].get("reason", ""), key


@pytest.mark.parametrize("name", VIEWS)
def test_every_null_says_why(found, name):
    silent = [
        key
        for key, item in found[name].items()
        if item["value"] is None
        and "needs" not in item
        and not item["params"].get("reason")
    ]
    assert silent == []
