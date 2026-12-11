from dataclasses import replace

import numpy as np
import pytest
from builders import VIEW_TRADES, daily_view, fixed_market, table_of, trade_row
from scipy import stats

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.options import compute, ranks
from ssp_worker.analyses.options_buckets import (
    BUCKETS,
    PNL_BY_IV,
    PNL_BY_VIX,
    bucket_of,
)
from ssp_worker.mean_interval import mean_interval
from ssp_worker.report import figure_spec

MARKET = fixed_market()
NONE = Seeded("1", np.random.default_rng(1))
TRADED = 30


def traded_view(nets, rows=MARKET):
    days = [row["date"] for row in rows[-len(nets) :]]
    trades = [
        trade_row(day, net, trade_id=place + 1)
        for place, (day, net) in enumerate(zip(days, nets))
    ]
    return daily_view(
        list(nets),
        trades=trades,
        market=rows,
        start=days[0],
        held_from=rows[0]["date"],
        sessions=248.0,
    )


def nets_of(count):
    return [((place * 37) % 11 - 5) * 1000 for place in range(count)]


def test_a_mean_interval_is_student_s_at_95_percent():
    values = np.array([1.0, 2.0, 4.0, 7.0])
    mean, low, high = mean_interval(values)
    half = stats.t.ppf(0.975, 3) * values.std(ddof=1) / 2
    assert mean == pytest.approx(3.5)
    assert (low, high) == pytest.approx((3.5 - half, 3.5 + half))


def test_one_value_has_a_mean_and_no_interval_and_an_unknown_one_none():
    assert mean_interval(np.array([5.0])) == (5.0, None, None)
    assert mean_interval(np.array([5.0, np.nan])) == (None, None, None)
    assert mean_interval(np.array([])) == (None, None, None)


@pytest.mark.parametrize(
    ("rank", "bucket"),
    [(0.0, 0), (0.2499, 0), (0.25, 1), (0.5, 2), (0.75, 3), (1.0, 3)],
)
def test_a_rank_falls_in_its_quarter(rank, bucket):
    assert bucket_of(rank) == BUCKETS[bucket]


def test_an_unknown_rank_falls_in_the_unknown_bucket():
    assert bucket_of(np.nan) == "unknown"


def test_each_position_is_bucketed_by_the_rank_at_the_close_before_its_entry():
    nets = nets_of(TRADED)
    output = compute(traded_view(nets), NONE, {})
    rows = output.tables["options_rank_buckets"].to_pylist()
    closes = [
        np.nan if row["vix_close"] is None else row["vix_close"] for row in MARKET
    ]
    rank, _ = ranks(np.array(closes, dtype=float))
    before = rank[-TRADED - 1 : -1]
    expected = {}
    for value, net in zip(before, nets):
        expected.setdefault(bucket_of(value), []).append(net)
    vix = [row for row in rows if row["measure"] == "vix_rank"]
    assert {row["bucket"]: row["positions"] for row in vix} == {
        bucket: len(found) for bucket, found in expected.items()
    }
    for row in vix:
        mean, low, high = mean_interval(np.array(expected[row["bucket"]], float))
        assert row["mean_net_pnl"] == pytest.approx(mean)
        assert row["ci_low"] == (None if low is None else pytest.approx(low))
        assert row["ci_high"] == (None if high is None else pytest.approx(high))
        assert row["days"] == row["positions"]
    assert [row["bucket"] for row in vix] == [
        bucket for bucket in (*BUCKETS, "unknown") if bucket in expected
    ]


def test_a_later_session_never_moves_an_earlier_position_s_bucket():
    nets = nets_of(TRADED)
    whole = compute(traded_view(nets), NONE, {}).tables["options_rank_buckets"]
    changed = [
        row | {"vix_close": 1e6, "atm_iv_close": 9.0} if row is MARKET[-1] else row
        for row in MARKET
    ]
    later = compute(traded_view(nets, changed), NONE, {}).tables["options_rank_buckets"]
    assert later.to_pylist() == whole.to_pylist()


def test_the_items_count_the_positions_ranked_and_the_figure_validates():
    output = compute(traded_view(nets_of(TRADED)), NONE, {})
    found = output.items[PNL_BY_VIX]
    assert found["value"] == TRADED
    assert found["unit"] == "legs"
    assert found["params"]["counted"] == "legs"
    assert "previous session's close" in found["method"]
    figure_spec(output.figures["options_rank_buckets"])


def test_a_position_with_no_rank_before_it_is_counted_unknown_saying_why():
    rows = [row | {"atm_iv_close": None} for row in MARKET]
    found = compute(traded_view(nets_of(3), rows), NONE, {}).items[PNL_BY_IV]
    assert found["value"] is None
    assert found["params"]["reason"] == (
        "no position has a rank at the session before its entry: 3 of 3 legs"
    )
    assert found["params"]["unknown"] == 3


def test_an_unknown_net_leaves_its_bucket_s_mean_unknown_saying_so():
    nets = nets_of(4)
    view = traded_view(nets)
    trades = view.trades.to_pylist()
    trades[0]["net_pnl"] = None
    view = replace(view, trades=table_of(trades, VIEW_TRADES))
    rows = compute(view, NONE, {}).tables["options_rank_buckets"].to_pylist()
    unknown = [row for row in rows if row["unknown"]]
    assert unknown and all(row["mean_net_pnl"] is None for row in unknown)
    assert unknown[0]["unknown"].startswith("net P&L unknown on 1 of")
