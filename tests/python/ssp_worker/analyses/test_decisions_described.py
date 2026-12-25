import math
from dataclasses import replace
from datetime import date, time

from builders import with_entry_ivs
from decision_views import positions_view, straddle
from test_decisions_filters import HISTORY, NONE, entry_days, market_rows

from ssp_worker.analyses import FULL, READS_ENTRY_IV
from ssp_worker.analyses.decisions import described
from ssp_worker.analyses.decisions.filters import NO_DAY
from ssp_worker.hold_variance import NO_ENTRY_READ
from ssp_worker.market_hours import Session
from ssp_worker.trading_clock import FEWEST_NIGHTS


def test_the_day_described_after_the_fact_is_its_own_analysis_in_every_run():
    assert described.ANALYSIS.items == (
        "described.day_shape",
        "described.iv_minus_realised",
    )
    assert "described" in FULL
    assert "described" in READS_ENTRY_IV
    assert "filters" not in READS_ENTRY_IV


def test_the_day_shape_takes_its_own_terciles_and_says_it_is_known_at_the_close():
    opens = {HISTORY: 2_400_000 + HISTORY - 1 + 50_000}
    closes = {HISTORY: opens[HISTORY]}
    market = market_rows(HISTORY + 1, opens=opens, closes=closes)
    day = entry_days(market)[0]
    output = described.compute(
        positions_view([straddle(day, 1, 100)], market=market), NONE, {}
    )
    rows = {
        row["breakdown"]: row["bucket"]
        for row in output.tables[described.NAME].to_pylist()
    }
    assert rows["day_shape"] == "range"
    shape = output.items[described.SHAPE]
    assert "at the close" in shape["params"]["reading"]
    assert "event_days" not in shape["params"]


def test_the_day_shape_is_the_move_over_the_day_s_realised_spread():
    assert described.shape_ratio(100.0, 110.0, 0.01) == math.log(1.1) / 0.1


def test_without_a_market_table_every_item_needs_it():
    held = [straddle(date(2026, 10, 12), 1, 100)]
    output = described.compute(positions_view(held), NONE, {})
    assert all(found["needs"] == "market table" for found in output.items.values())
    assert output.figures == {}


HOURS = tuple(
    Session(exchange, time(9, 15), time(15, 30), date(2020, 1, 1))
    for exchange in ("NSE", "BSE")
)
EARLIER = 20
SHORT_SPREAD = (
    "fewer than 20 trades of known implied less actual volatility had ended by its "
    "entry"
)
NO_SHAPE = "the day's open, close or realised variance is unknown or zero"
SHORT_SHAPE = "fewer than 20 earlier sessions of known shape"


def spread_view(last_iv, earlier=EARLIER):
    market = market_rows(FEWEST_NIGHTS + earlier + 1)
    days = [row["date"] for row in market][FEWEST_NIGHTS:]
    ivs = [0.10 + place / 100 for place in range(earlier)] + [last_iv]
    held = [
        straddle(day, place + 1, 100 * (place + 1)) for place, day in enumerate(days)
    ]
    view = replace(positions_view(held, market=market), hours=HOURS, closed=frozenset())
    entries = [
        (entry["entry_date"], entry["entry_ts"], iv)
        for (_, entry), iv in zip(held, ivs)
    ]
    return with_entry_ivs(view, entries)


def spread_rows(view):
    output = described.compute(view, NONE, {})
    rows = output.tables[described.NAME].to_pylist()
    found = [row for row in rows if row["breakdown"] == "iv_minus_realised"]
    return found, output.items[described.SPREAD]


def test_iv_less_realised_ranks_each_hold_against_the_holds_ended_before_its_entry():
    found, counted = spread_rows(spread_view(0.90))
    assert [(row["bucket"], row["positions"]) for row in found] == [("75-100", 1)]
    assert found[0]["mean_net_pnl"] == 100.0 * (EARLIER + 1)
    assert (counted["value"], counted["n"]) == (1, EARLIER + 1)
    assert "exit" in counted["params"]["reading"]
    low, _ = spread_rows(spread_view(0.05))
    assert [row["bucket"] for row in low] == ["0-25"]


def test_iv_less_realised_needs_twenty_earlier_holds_known():
    found, counted = spread_rows(spread_view(0.90, earlier=19))
    assert found == []
    assert counted["value"] == 0


def test_a_hold_whose_iv_less_realised_is_unknown_falls_in_no_bucket_saying_why():
    view = spread_view(0.90)
    view = replace(view, entry_iv=None)
    found, counted = spread_rows(view)
    assert found == []
    every = EARLIER + 1
    said = f"{every} of {every} trades could not be placed: {NO_ENTRY_READ} ({every})"
    assert counted["params"]["unknown"] == said
    assert counted["params"]["reason"] == said


def test_the_holds_placed_leave_the_others_counted_by_cause_and_no_reason():
    _, counted = spread_rows(spread_view(0.90))
    assert counted["value"] == 1
    said = f"{EARLIER} of {EARLIER + 1} trades could not be placed: "
    assert counted["params"]["unknown"] == f"{said}{SHORT_SPREAD} ({EARLIER})"
    assert "reason" not in counted["params"]


def one_trade_shape(market, day):
    view = positions_view([straddle(day, 1, 100)], market=market)
    return described.compute(view, NONE, {}).items[described.SHAPE]


def test_a_day_with_no_realised_variance_is_named_for_that_and_not_for_its_history():
    market = market_rows(HISTORY + 1, variances={HISTORY: None})
    shape = one_trade_shape(market, market[-1]["date"])
    assert shape["value"] == 0
    assert shape["params"]["reason"] == (
        f"1 of 1 trades could not be placed: {NO_SHAPE} (1)"
    )


def test_a_trade_whose_day_the_market_table_lacks_is_named_for_that():
    market = market_rows(HISTORY + 2)
    shape = one_trade_shape(market[:-1], market[-1]["date"])
    assert shape["value"] == 0
    assert shape["params"]["reason"] == (
        f"1 of 1 trades could not be placed: {NO_DAY} (1)"
    )


def test_a_day_with_too_little_history_says_so():
    market = market_rows(HISTORY - 10)
    shape = one_trade_shape(market, market[-1]["date"])
    assert shape["params"]["reason"] == (
        f"1 of 1 trades could not be placed: {SHORT_SHAPE} (1)"
    )
