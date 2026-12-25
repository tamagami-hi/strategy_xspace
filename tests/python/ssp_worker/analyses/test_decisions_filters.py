import math
from datetime import date, timedelta

import numpy as np
from builders import session_dates
from decision_views import positions_view, straddle

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.decisions import filters
from ssp_worker.analyses.decisions.filters import percentile_bucket, quarter, tercile

NONE = Seeded("1", np.random.default_rng(1))
HISTORY = 25
START = date(2026, 9, 1)


def market_rows(
    count, iv_open=None, opens=None, closes=None, variances=None, vix_closes=None
):
    rows = []
    for place, day in enumerate(session_dates(count, START)):
        rows.append(
            {
                "date": day,
                "spot_open": (opens or {}).get(place, 2_400_000),
                "spot_close": (closes or {}).get(place, 2_400_000 + place),
                "vix_open": 1200,
                "vix_close": (vix_closes or {}).get(place, 1000 + 10 * place),
                "realised_var_1s": (variances or {}).get(place, 1e-4),
                "atm_iv_open": (iv_open or {}).get(place, 0.10 + place / 1000),
                "atm_iv_close": 0.10 + place / 1000,
            }
        )
    return rows


def test_a_tercile_ranks_against_the_earlier_sessions_as_rust_does():
    history = [float(value) for value in range(1, 21)]
    assert tercile(7.0, history, ("low", "mid", "high")) == "low"
    assert tercile(7.5, history, ("low", "mid", "high")) == "mid"
    assert tercile(14.0, history, ("low", "mid", "high")) == "mid"
    assert tercile(14.5, history, ("low", "mid", "high")) == "high"
    assert tercile(1.0, history[:19], ("low", "mid", "high")) is None


def test_a_percentile_falls_in_its_quarter():
    assert percentile_bucket(0.0) == "0-25"
    assert percentile_bucket(0.25) == "25-50"
    assert percentile_bucket(0.74) == "50-75"
    assert percentile_bucket(1.0) == "75-100"


def test_a_quarter_ranks_against_at_least_twenty_earlier_values():
    history = [float(value) for value in range(1, 21)]
    assert quarter(0.5, history) == "0-25"
    assert quarter(5.0, history) == "25-50"
    assert quarter(14.0, history) == "50-75"
    assert quarter(20.0, history) == "75-100"
    assert quarter(5.0, history[:19]) is None
    assert quarter(math.nan, history) is None


def entry_days(market):
    return [row["date"] for row in market[HISTORY:]]


def vix_rows(output):
    return [
        (row["bucket"], row["mean_net_pnl"])
        for row in output.tables[filters.NAME].to_pylist()
        if row["breakdown"] == "vix_percentile"
    ]


def test_the_vix_percentile_reads_vix_at_entry_against_earlier_closes_only():
    market = market_rows(HISTORY + 2)
    days = entry_days(market)
    held = [straddle(days[0], 1, 400, vix=900), straddle(days[1], 2, -200, vix=1500)]
    output = filters.compute(positions_view(held, market=market), NONE, {})
    assert vix_rows(output) == [("0-25", 400.0), ("75-100", -200.0)]
    found = output.items[filters.VIX]
    assert (found["value"], found["n"]) == (2, 2)
    assert "unknown" not in found["params"]


def test_a_dte_pattern_alone_does_not_move_a_day_s_quarter():
    days = entry_days(market_rows(HISTORY + 2))
    held = [
        straddle(days[0], 1, 400, vix=1110, dte=0),
        straddle(days[1], 2, -200, vix=1110, dte=6),
    ]
    flat = market_rows(HISTORY + 2)
    patterned = market_rows(
        HISTORY + 2,
        iv_open={HISTORY: 0.60, HISTORY + 1: 0.05},
    )
    for place, row in enumerate(patterned):
        row["atm_iv_close"] = 0.60 if place % 5 == 0 else 0.08
    found = [
        vix_rows(filters.compute(positions_view(held, market=market), NONE, {}))
        for market in (flat, patterned)
    ]
    assert found[0] == found[1]
    assert {bucket for bucket, _ in found[0]} == {"25-50"}


def test_an_unknown_vix_at_entry_stays_unknown_and_says_why():
    market = market_rows(HISTORY + 1)
    day = entry_days(market)[0]
    held = [straddle(day, 1, 400), straddle(day, 2, 100, vix=1300)]
    output = filters.compute(positions_view(held, market=market), NONE, {})
    assert vix_rows(output) == [("75-100", 100.0)]
    found = output.items[filters.VIX]
    assert (found["value"], found["n"]) == (1, 2)
    assert found["params"]["unknown"] == (
        "1 of 2 trades could not be placed: India VIX unknown at the entry second (1)"
    )


def test_fewer_than_twenty_earlier_vix_closes_leave_the_position_unknown():
    gaps = {place: None for place in range(HISTORY - 6)}
    market = market_rows(HISTORY + 1, vix_closes=gaps)
    day = entry_days(market)[0]
    output = filters.compute(
        positions_view([straddle(day, 1, 400, vix=1300)], market=market), NONE, {}
    )
    assert vix_rows(output) == []
    assert (
        "fewer than 20 earlier sessions"
        in (output.items[filters.VIX]["params"]["unknown"])
    )


def test_a_later_day_never_moves_an_earlier_bucket():
    market = market_rows(HISTORY + 3)
    days = entry_days(market)
    held = [straddle(days[0], 1, 400, vix=1100)]
    whole = filters.compute(positions_view(held, market=market), NONE, {})
    cut = filters.compute(positions_view(held, market=market[: HISTORY + 1]), NONE, {})
    assert whole.tables[filters.NAME] == cut.tables[filters.NAME]


def test_the_gap_size_takes_its_own_terciles():
    opens = {HISTORY: 2_400_000 + HISTORY - 1 + 50_000}
    closes = {HISTORY: opens[HISTORY]}
    market = market_rows(HISTORY + 1, opens=opens, closes=closes)
    day = entry_days(market)[0]
    output = filters.compute(
        positions_view([straddle(day, 1, 100)], market=market), NONE, {}
    )
    rows = {
        row["breakdown"]: row["bucket"]
        for row in output.tables[filters.NAME].to_pylist()
    }
    assert rows["gap_size"] == "large"


def test_filters_hold_only_what_is_known_at_entry():
    assert filters.ANALYSIS.items == ("filters.vix_percentile", "filters.gap_size")
    market = market_rows(HISTORY + 1)
    day = entry_days(market)[0]
    output = filters.compute(
        positions_view([straddle(day, 1, 100)], market=market), NONE, {}
    )
    assert set(output.items) == set(filters.ANALYSIS.items)
    breakdowns = {row["breakdown"] for row in output.tables[filters.NAME].to_pylist()}
    assert breakdowns <= {"vix_percentile", "gap_size"}
    assert set(output.figures) <= {"filters_vix_percentile", "filters_gap_size"}


def test_without_a_market_table_every_item_needs_it():
    held = [straddle(date(2026, 10, 12), 1, 100)]
    output = filters.compute(positions_view(held), NONE, {})
    assert all(found["needs"] == "market table" for found in output.items.values())
    assert output.figures == {}


def test_a_position_on_a_day_the_table_lacks_falls_in_no_bucket():
    market = market_rows(HISTORY + 1)
    late = market[-1]["date"] + timedelta(days=1)
    output = filters.compute(
        positions_view([straddle(late, 1, 100, vix=1300)], market=market), NONE, {}
    )
    found = output.items[filters.VIX]
    assert found["value"] == 0
    assert "lacks the entry day" in found["params"]["unknown"]


def test_the_corrected_bucket_is_no_longer_left_out():
    market = market_rows(HISTORY + 1)
    day = entry_days(market)[0]
    view = positions_view([straddle(day, 1, 100)], market=market)
    found = filters.compute(view, NONE, {}).items[filters.VIX]
    assert "left_out" not in found["params"]
