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


def market_rows(count, iv_open=None, opens=None, closes=None, variances=None):
    rows = []
    for place, day in enumerate(session_dates(count, START)):
        rows.append(
            {
                "date": day,
                "spot_open": (opens or {}).get(place, 2_400_000),
                "spot_close": (closes or {}).get(place, 2_400_000 + place),
                "vix_open": 1200,
                "vix_close": 1200,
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


def test_the_iv_percentile_reads_the_open_against_earlier_closes_only():
    market = market_rows(HISTORY + 2, iv_open={HISTORY: 0.0, HISTORY + 1: 1.0})
    days = entry_days(market)
    held = [straddle(days[0], 1, 400), straddle(days[1], 2, -200)]
    output = filters.compute(positions_view(held, market=market), NONE, {})
    rows = [
        row
        for row in output.tables[filters.NAME].to_pylist()
        if row["breakdown"] == "iv_percentile"
    ]
    assert [(row["bucket"], row["mean_net_pnl"]) for row in rows] == [
        ("0-25", 400.0),
        ("75-100", -200.0),
    ]
    found = output.items[filters.IV]
    assert (found["value"], found["n"]) == (2, 2)


def test_a_later_day_never_moves_an_earlier_bucket():
    market = market_rows(HISTORY + 3)
    days = entry_days(market)
    held = [straddle(days[0], 1, 400)]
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
    assert filters.ANALYSIS.items == ("filters.iv_percentile", "filters.gap_size")
    market = market_rows(HISTORY + 1)
    day = entry_days(market)[0]
    output = filters.compute(
        positions_view([straddle(day, 1, 100)], market=market), NONE, {}
    )
    assert set(output.items) == set(filters.ANALYSIS.items)
    breakdowns = {row["breakdown"] for row in output.tables[filters.NAME].to_pylist()}
    assert breakdowns <= {"iv_percentile", "gap_size"}
    assert set(output.figures) <= {"filters_iv_percentile", "filters_gap_size"}


def test_without_a_market_table_every_item_needs_it():
    held = [straddle(date(2026, 10, 12), 1, 100)]
    output = filters.compute(positions_view(held), NONE, {})
    assert all(found["needs"] == "market table" for found in output.items.values())
    assert output.figures == {}


def test_a_position_on_a_day_the_table_lacks_falls_in_no_bucket():
    market = market_rows(HISTORY + 1)
    late = market[-1]["date"] + timedelta(days=1)
    output = filters.compute(
        positions_view([straddle(late, 1, 100)], market=market), NONE, {}
    )
    assert output.items[filters.IV]["value"] == 0


def test_the_corrected_bucket_is_no_longer_left_out():
    market = market_rows(HISTORY + 1)
    day = entry_days(market)[0]
    view = positions_view([straddle(day, 1, 100)], market=market)
    found = filters.compute(view, NONE, {}).items[filters.IV]
    assert "left_out" not in found["params"]
