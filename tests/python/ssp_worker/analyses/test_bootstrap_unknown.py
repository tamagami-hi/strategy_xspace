import json

import numpy as np
import pytest
from builders import daily_view, day_row, session_dates, trade_row, view_of
from conftest import RESULTS

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.bootstrap import METRICS, compute

SERIES = json.loads((RESULTS.parent / "series" / "series.json").read_text())
NETS = SERIES["daily_pnl"]
RATE = [{"id": 1, "effective_from": "2025-01-01", "rate_ppb": 55_000_000}]
HELD = {"capital": 5_000_000, "rates": RATE, "sessions": 248.0}
REPS = {"reps": 299}
UNKNOWN_DAY = "a day of unknown P&L"
NEED_NET = tuple(METRICS)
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
@pytest.mark.parametrize("metric", NEED_NET)
def test_a_metric_that_needs_net_stays_unknown_and_says_so(metric):
    found = items_of(view_with(**NO_NET))[f"bootstrap.{metric}"]
    assert (found["value"], found["ci"], found["seed"]) == (None, None, None)
    assert found["params"] == {"reason": UNKNOWN_DAY}


def test_an_unknown_trade_on_known_days_keeps_every_interval():
    items = items_of(view_with(trade={"net_pnl": None}))
    for metric in METRICS:
        assert items[f"bootstrap.{metric}"]["ci"] is not None, metric


def test_a_ratio_that_needs_capital_says_only_that_past_an_unknown_day():
    found = items_of(view_with(**NO_NET, capital=None))["bootstrap.sharpe"]
    assert (found["value"], found.get("needs")) == (None, "capital")
    assert "reason" not in found["params"]


def test_an_unknown_gross_day_is_an_unknown_day_to_every_metric():
    items = items_of(view_with(day={"net_pnl": None, "gross_pnl": None}))
    for metric in NEED_NET:
        assert items[f"bootstrap.{metric}"]["params"]["reason"] == UNKNOWN_DAY


def test_past_an_unknown_day_there_is_no_table_and_no_figure():
    output = compute(view_with(**NO_NET), seeded(), REPS)
    assert output.tables == {}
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
    found = items_of(daily_view(EVERY_DAY, **HELD))["bootstrap.max_drawdown"]
    assert (found["value"], found["ci"]) == (0, None)
    assert found["params"].get("reason") == "every resample gives the same value"
