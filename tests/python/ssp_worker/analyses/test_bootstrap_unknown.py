import json

import numpy as np
import pytest
from builders import daily_view, day_row, session_dates, trade_row, view_of
from conftest import RESULTS

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.bootstrap import METRICS, block_length, compute

SERIES = json.loads((RESULTS.parent / "series" / "series.json").read_text())
NETS = SERIES["daily_pnl"]
RATE = [{"id": 1, "effective_from": "2025-01-01", "rate_ppb": 55_000_000}]
HELD = {"capital": 5_000_000, "rates": RATE, "sessions": 248.0}
REPS = {"reps": 299}
UNKNOWN_DAY = "a day of unknown P&L"
UNKNOWN_TRADE = "a trade of unknown P&L"
UNKNOWN_GROSS = "a day of unknown gross P&L"
NEED_NO_NET = ("gross_pnl", "trades", "days_traded", "pi")
BY_TRADE = ("win_rate", "avg_win", "avg_loss", "profit_factor", "expectancy_trade")
NEED_NET = tuple(set(METRICS) - set(NEED_NO_NET) - set(BY_TRADE))
TRADED = next(place for place, net in enumerate(NETS) if net)


def seeded():
    return Seeded("42", np.random.default_rng(7))


def items_of(view):
    return compute(view, seeded(), REPS).items


def view_with(day=None, trade=None, grosses=NETS, **record):
    rows, trades = [], []
    for place, when in enumerate(session_dates(len(NETS))):
        changed = {"gross_pnl": grosses[place]}
        if place == TRADED:
            changed |= day or {}
        rows.append(day_row(when, NETS[place], **changed))
        if NETS[place]:
            known = (trade or {}) if place == TRADED else {}
            trades.append(trade_row(when, NETS[place], trade_id=place + 1, **known))
    return view_of(rows, trades, **(HELD | record))


NO_NET = {"day": {"net_pnl": None}, "trade": {"net_pnl": None}}
PERSISTENT = [
    1000 + sum(0.9**lag * NETS[place - lag] for lag in range(place + 1))
    for place in range(len(NETS))
]


@pytest.mark.parametrize("metric", NEED_NO_NET)
def test_a_metric_that_needs_no_net_keeps_its_interval_past_an_unknown_day(metric):
    key = f"bootstrap.{metric}"
    known = items_of(view_with())[key]
    found = items_of(view_with(**NO_NET))[key]
    assert found["value"] == known["value"]
    assert found["ci"] == known["ci"]
    assert found["ci"] is not None
    assert found["seed"] == "42"
    assert found["params"]["interval"] == known["params"]["interval"]


def test_with_an_unknown_day_the_block_length_is_the_gross_series_and_says_so():
    grosses = [round(gross) for gross in PERSISTENT]
    expected = block_length(np.array(grosses, dtype=float))
    assert expected > 1.0
    found = items_of(view_with(grosses=grosses, **NO_NET))["bootstrap.gross_pnl"]
    assert found["params"].get("block") == expected
    assert found["params"].get("reading") == (
        "block length from the daily gross P&L: a day's net P&L is unknown"
    )
    known = items_of(view_with(grosses=grosses))["bootstrap.gross_pnl"]
    assert known["params"]["block"] == 1.0
    assert "reading" not in known["params"]


@pytest.mark.parametrize("metric", NEED_NET)
def test_a_metric_that_needs_net_stays_unknown_and_says_so(metric):
    found = items_of(view_with(**NO_NET))[f"bootstrap.{metric}"]
    assert (found["value"], found["ci"], found["seed"]) == (None, None, None)
    assert found["params"] == {"reason": UNKNOWN_DAY}


@pytest.mark.parametrize("metric", BY_TRADE)
def test_a_metric_by_trade_blames_the_trade(metric):
    found = items_of(view_with(**NO_NET))[f"bootstrap.{metric}"]
    assert (found["value"], found["ci"]) == (None, None)
    assert found["params"] == {"reason": UNKNOWN_TRADE, "counted": "legs"}


def test_a_metric_by_trade_is_known_when_every_trade_is():
    items = items_of(view_with(day={"net_pnl": None}))
    for metric in BY_TRADE:
        assert items[f"bootstrap.{metric}"]["ci"] is not None
    assert items["bootstrap.net_pnl"]["params"]["reason"] == UNKNOWN_DAY


def test_an_unknown_trade_on_known_days_is_not_called_no_trades():
    items = items_of(view_with(trade={"net_pnl": None}))
    assert items["bootstrap.net_pnl"]["ci"] is not None
    for metric in BY_TRADE:
        assert items[f"bootstrap.{metric}"]["value"] is None
        assert items[f"bootstrap.{metric}"]["params"] == {
            "reason": UNKNOWN_TRADE,
            "counted": "legs",
        }


def test_a_ratio_that_needs_capital_says_only_that_past_an_unknown_day():
    found = items_of(view_with(**NO_NET, capital=None))["bootstrap.sharpe"]
    assert (found["value"], found.get("needs")) == (None, "capital")
    assert "reason" not in found["params"]


def test_an_unknown_gross_day_leaves_no_block_length_and_says_so():
    view = view_with(day={"net_pnl": None, "gross_pnl": None})
    items = items_of(view)
    traded = items["bootstrap.days_traded"]
    assert traded["value"] is not None
    assert traded["ci"] is None
    assert traded["params"]["reason"] == f"no block length: {UNKNOWN_GROSS}"
    assert items["bootstrap.gross_pnl"]["params"]["reason"] == UNKNOWN_GROSS
    assert items["bootstrap.net_pnl"]["params"]["reason"] == UNKNOWN_DAY


def test_a_flat_gross_series_is_named_as_what_does_not_vary():
    items = items_of(view_with(grosses=[0] * len(NETS), **NO_NET))
    found = items["bootstrap.days_traded"]
    assert found["ci"] is None
    assert found["params"]["reason"] == "the daily gross P&L does not vary"


def test_the_table_past_an_unknown_day_holds_the_known_intervals_only():
    output = compute(view_with(**NO_NET), seeded(), REPS)
    rows = {row["metric"]: row for row in output.tables["bootstrap"].to_pylist()}
    assert list(rows) == list(METRICS)
    assert [name for name, row in rows.items() if row["low"] is not None] == [
        name for name in METRICS if name in NEED_NO_NET
    ]
    assert rows["net_pnl"]["value"] is None
    assert rows["net_pnl"]["replicates"] == 0
    assert rows["gross_pnl"]["replicates"] == 299
    assert output.figures == {}


EVERY_DAY = [100 + day for day in range(30)]
VIEWS = {
    "known": lambda: view_with(),
    "an unknown day": lambda: view_with(**NO_NET),
    "an unknown trade": lambda: view_with(trade={"net_pnl": None}),
    "an unknown gross": lambda: view_with(day={"net_pnl": None, "gross_pnl": None}),
    "every day traded": lambda: daily_view(EVERY_DAY, **HELD),
    "a short view": lambda: daily_view([100, -50, 25], **HELD),
    "a flat view": lambda: daily_view([0] * 30, **HELD),
}


@pytest.mark.parametrize("view", VIEWS.values(), ids=VIEWS)
def test_no_item_lacks_both_an_interval_and_a_reason(view):
    for key, found in items_of(view()).items():
        bounded = found["ci"] or found["params"].get("bounds")
        assert bounded or found["params"].get("reason") or found.get("needs"), key


def test_a_metric_the_same_in_every_resample_says_it_has_no_interval():
    found = items_of(daily_view(EVERY_DAY, **HELD))["bootstrap.pi"]
    assert (found["value"], found["ci"]) == (1.0, None)
    assert found["params"].get("reason") == "every resample gives the same value"
