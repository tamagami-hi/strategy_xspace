from dataclasses import replace
from datetime import date

import numpy as np
import pytest
from builders import day_row, table_of, trade_row, view_of, with_event_log

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.decisions import holding
from ssp_worker.held_on_inputs import HELD_ON

NONE = Seeded("1", np.random.default_rng(1))
DAY = date(2026, 10, 13)
LATER = date(2026, 10, 14)
R = 6_500
STOP = 3_600
CLOSE = 21_600
ENTRY = 10_000
STOPPED_AT = 10_200
FIRST = "OPT:NFO:NIFTY:2026-10-13:2450000:CE"
SECOND = "OPT:NFO:NIFTY:2026-10-13:2450000:PE"


def at(day, seconds):
    return int(day.strftime("%s")) * 1000 + seconds * 1000


def stopped(day=DAY, trade_id=1, **changed):
    return trade_row(
        day,
        -2 * R,
        trade_id=trade_id,
        leg=0,
        entry_ts=at(day, 60),
        exit_ts=at(day, STOP + 1),
        entry_price=ENTRY,
        exit_price=STOPPED_AT,
        exit_reason="stop_loss",
        **changed,
    )


def other(day=DAY):
    return trade_row(
        day, 2_000, trade_id=2, leg=1, entry_ts=at(day, 60), exit_ts=at(day, CLOSE)
    )


def added(net, trade_id, seconds, leg=2, key=FIRST, day=DAY):
    return trade_row(
        day,
        net,
        trade_id=trade_id,
        leg=leg,
        key=key,
        entry_ts=at(day, seconds),
        exit_ts=at(day, CLOSE),
    )


def logged(kind, day, seconds, leg, key, detail):
    return {
        "ts": at(day, seconds),
        "date": day,
        "kind": kind,
        "leg": leg,
        "key": key,
        "detail": detail,
    }


def armed(on="stop_loss", leg=2, by="ce_short", day=DAY, seconds=STOP):
    return logged("lazy_armed", day, seconds, leg, None, {"by": by, "on": on})


def adjustment(seconds, leg=2, key=FIRST, on="stop_loss", by="ce_short", day=DAY):
    return logged("adjustment", day, seconds, leg, key, {"by": by, "on": on})


def read_of(price=ENTRY, unknown=None, on="stop_loss", day=DAY, trade_id=1):
    return {
        "date": day,
        "stop_ts": at(day, STOP),
        "by": "ce_short",
        "on": on,
        "trade_id": trade_id,
        "held_to_ts": None if unknown else at(day, CLOSE),
        "held_to_price": None if unknown else price,
        "price_basis": None if unknown else "ask",
        "unknown": unknown,
    }


def adjusted_view(trades, events, reads, days=(DAY,)):
    view = view_of([day_row(day, 1) for day in days], trades)
    view = with_event_log(view, events)
    if reads is None:
        return view
    return replace(view, held_on=table_of(reads, HELD_ON))


def one_adjustment(reads=None, stopped_leg=None, on="stop_loss"):
    trades = [stopped_leg or stopped(), other(), added(R // 2, 3, STOP + 2)]
    events = [armed(on=on), adjustment(STOP + 2, on=on)]
    return adjusted_view(trades, events, [read_of(on=on)] if reads is None else reads)


def scored(view):
    return holding.compute(view, NONE, {})


def test_a_stop_that_opens_a_leg_is_scored_against_the_stopped_leg_held_to_its_exit():
    output = scored(one_adjustment())
    found = output.items[holding.OVER]
    assert found["value"] == pytest.approx(-1.5 * R)
    assert (found["n"], found["unit"]) == (1, "paise")
    assert "held to the position's own exit" in found["method"]
    row = output.tables[holding.NAME].to_pylist()[0]
    assert row["added_net_pnl"] == pytest.approx(0.5 * R)
    assert row["stopped_net_pnl"] == pytest.approx(-2 * R)
    assert row["held_net_pnl"] == pytest.approx(0.0)
    assert (row["held_to_price"], row["price_basis"]) == (ENTRY, "ask")
    assert row["stopped_leg"] == "ce_short"


def test_a_target_that_opens_a_leg_is_scored_the_same_way():
    found = scored(one_adjustment(on="target")).items[holding.OVER]
    assert found["value"] == pytest.approx(-1.5 * R)


def test_the_view_s_slippage_on_exits_moves_with_the_price_held_to():
    view = one_adjustment()
    settings = {"slippage_pct_ppb": 10_000_000, "slippage_scope": "every_fill"}
    view = replace(view, record=view.record | {"settings": settings})
    row = scored(view).tables[holding.NAME].to_pylist()[0]
    assert row["held_net_pnl"] == pytest.approx(65 * (STOPPED_AT - ENTRY) / 100)
    assert row["over_holding_on"] == pytest.approx(0.5 * R - 2 * R - 130)


def test_a_slippage_on_entries_only_leaves_the_held_exit_unmoved():
    view = one_adjustment()
    settings = {"slippage_pct_ppb": 10_000_000, "slippage_scope": "entry_only"}
    view = replace(view, record=view.record | {"settings": settings})
    row = scored(view).tables[holding.NAME].to_pylist()[0]
    assert row["held_net_pnl"] == pytest.approx(0.0)


def test_a_price_the_market_read_could_not_give_leaves_the_score_unknown_and_says_why():
    output = scored(one_adjustment([read_of(unknown="no_frame")]))
    found = output.items[holding.OVER]
    assert found["value"] is None
    assert found["n"] == 1
    reason = found["params"]["reason"]
    assert reason.startswith("1 of 1 adjustments unknown: ")
    assert "no frame at the second the position's other legs exited" in reason
    row = output.tables[holding.NAME].to_pylist()[0]
    assert row["over_holding_on"] is None
    assert "no frame" in row["unknown"]


def test_a_stopped_leg_of_unknown_p_l_leaves_the_score_unknown():
    view = one_adjustment(stopped_leg=stopped(net_pnl=None))
    found = scored(view).items[holding.OVER]
    assert found["value"] is None
    assert "the stopped leg's net P&L is unknown" in found["params"]["reason"]


def test_a_stop_the_market_read_did_not_name_is_unknown():
    found = scored(one_adjustment([])).items[holding.OVER]
    assert found["value"] is None
    assert "the market read names no price for its stop" in found["params"]["reason"]


def test_a_stopped_trade_outside_the_view_is_unknown():
    found = scored(one_adjustment([read_of(trade_id=9)])).items[holding.OVER]
    assert found["value"] is None
    assert "the stopped leg is not in this view" in found["params"]["reason"]


def test_one_stop_whose_legs_entered_apart_is_one_adjustment_summing_them():
    trades = [
        stopped(),
        other(),
        added(R // 2, 3, STOP + 2),
        added(R, 4, STOP + 90, leg=3, key=SECOND),
    ]
    events = [
        armed(),
        armed(leg=3),
        adjustment(STOP + 2),
        adjustment(STOP + 90, leg=3, key=SECOND),
    ]
    output = scored(adjusted_view(trades, events, [read_of()]))
    found = output.items[holding.OVER]
    assert found["n"] == 1
    assert found["value"] == pytest.approx(1.5 * R - 2 * R)
    assert output.tables[holding.NAME].to_pylist()[0]["legs_added"] == 2


def test_a_reentry_joins_its_event_by_leg_key_and_date():
    trades = [
        stopped(),
        other(),
        added(R, 4, STOP + 2, key=SECOND),
        added(R // 2, 3, STOP + 5),
    ]
    events = [armed(), adjustment(STOP + 2)]
    output = scored(adjusted_view(trades, events, [read_of()]))
    assert output.items[holding.OVER]["value"] == pytest.approx(0.5 * R - 2 * R)
    row = output.tables[holding.NAME].to_pylist()[0]
    assert (row["legs_added"], row["added_net_pnl"]) == (1, pytest.approx(0.5 * R))


def test_adjustments_on_two_days_give_a_mean_with_its_interval():
    trades = [
        stopped(),
        other(),
        added(R // 2, 3, STOP + 2),
        stopped(LATER, trade_id=4),
        other(LATER) | {"trade_id": 5},
        added(R, 6, STOP + 2, day=LATER),
    ]
    events = [
        armed(),
        adjustment(STOP + 2),
        armed(day=LATER),
        adjustment(STOP + 2, day=LATER),
    ]
    reads = [read_of(), read_of(price=STOPPED_AT, day=LATER, trade_id=4)]
    found = scored(adjusted_view(trades, events, reads, (DAY, LATER))).items[
        holding.OVER
    ]
    assert found["value"] == pytest.approx(np.mean([-1.5 * R, R]))
    assert found["ci"][0] < found["value"] < found["ci"][1]
    assert found["params"]["reading"].startswith("fewer than 30 adjustments:")


def test_no_market_read_beside_the_view_says_to_ask_again():
    view = replace(one_adjustment(), held_on=None)
    found = scored(view).items[holding.OVER]
    assert found["value"] is None
    assert found["params"]["reason"] == holding.NO_READ


def test_a_log_without_lazy_legs_made_no_adjustment():
    view = adjusted_view([other()], [], [])
    found = scored(view).items[holding.OVER]
    assert (found["value"], found["n"]) == (None, 0)
    assert found["params"]["reason"] == "no adjustment was made"


def test_a_run_without_a_decision_log_cannot_name_its_adjustments():
    view = replace(one_adjustment(), event_log=None)
    found = scored(view).items[holding.OVER]
    assert found["value"] is None
    assert found["params"]["reason"] == (
        "the run keeps no decision log to name its adjustments"
    )


def test_a_held_leg_settled_at_expiry_pays_no_slippage_there():
    settings = {"slippage_pct_ppb": 10_000_000, "slippage_scope": "every_fill"}
    read = read_of() | {"price_basis": "settlement"}
    view = one_adjustment([read])
    view = replace(view, record=view.record | {"settings": settings})
    row = scored(view).tables[holding.NAME].to_pylist()[0]
    assert row["held_net_pnl"] == pytest.approx(65 * STOPPED_AT / 100)


@pytest.mark.parametrize(
    "code, words",
    [
        ("no_time_exit", "no intraday time exit"),
        ("not_expiring", "expires on another day"),
        ("no_settlement_spot", "settlement spot"),
    ],
)
def test_a_lone_or_settled_leg_s_cause_reads_in_words(code, words):
    found = scored(one_adjustment([read_of(unknown=code)])).items[holding.OVER]
    assert words in found["params"]["reason"]
    assert code not in found["params"]["reason"]


def test_the_method_names_each_choice_it_is_built_on():
    method = scored(one_adjustment()).items[holding.OVER]["method"]
    for named in (
        "the other legs held at the stop, as run",
        "only leg, the strategy's time exit",
        "the run's own settlement value",
        "charges as run",
        "a target is scored as a stop is",
        "the base view only",
    ):
        assert named in method
