import numpy as np
import pytest
from builders import day_row, session_dates, view_of
from margin_rows import FIRST, FIRST_DAY, SECOND, UNREAD, of

from ssp_worker.analyses import RUN_KINDS, margin
from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.decisions import tail

NONE = Seeded("1", np.random.default_rng(1))
NETS = [500, -900, 200, -300, -50, -700, 100]
LABELS = [[("vix_bucket", "high"), ("trend", "down")]] + [[]] * 6


def tail_view(nets=NETS, losses=None):
    days = session_dates(len(nets), FIRST_DAY)
    rows = [
        day_row(
            day,
            net,
            regime_labels=LABELS[0] if place == 1 else [],
            max_open_loss=(losses or {}).get(place, -abs(net or 0) * 2),
        )
        for place, (day, net) in enumerate(zip(days, nets))
    ]
    return view_of(rows)


def test_the_five_worst_days_are_listed_with_their_regime():
    output = tail.compute(tail_view(), NONE, {})
    rows = output.tables[tail.WORST].to_pylist()
    assert [row["net_pnl"] for row in rows] == [-900, -700, -300, -50, 100]
    assert rows[0]["regime"] == "India VIX band high, trend down"
    assert rows[1]["regime"] is None
    found = output.items[tail.WORST_DAY]
    assert (found["value"], found["n"]) == (-900, 7)
    assert found["params"]["regime_labels"] == {"trend": "down", "vix_bucket": "high"}


def test_an_unknown_day_leaves_the_worst_unknown():
    view = tail_view([500, None, -100])
    found = tail.compute(view, NONE, {}).items[tail.WORST_DAY]
    assert found["value"] is None
    assert found["params"]["reason"] == (
        "days of unknown P&L: 1 of 3; any of them could be worse"
    )


def test_without_margin_the_margin_figures_say_where_they_are():
    output = tail.compute(tail_view(), NONE, {})
    found = output.items[tail.ON_MARGIN]
    assert found["value"] is None
    assert "margin analysis" in found["params"]["reason"]
    assert output.tables[tail.WORST].to_pylist()[0]["margin"] is None


def test_with_margin_the_worst_intraday_fall_is_read_against_that_day_s_margin():
    view = of(
        tail_view([150_000, -60_000], {0: -3_000_000, 1: -1_650_000}), [FIRST, SECOND]
    )
    output = tail.compute(view, NONE, {})
    found = output.items[tail.ON_MARGIN]
    assert found["value"] == pytest.approx(-3_000_000 / FIRST["m_t"])
    assert found["n"] == 2
    row = output.tables[tail.WORST].to_pylist()[0]
    assert (row["margin"], row["mtm_share_of_margin"]) == (
        SECOND["m_t"],
        pytest.approx(-1_650_000 / SECOND["m_t"]),
    )


def test_a_day_of_unknown_margin_is_left_out_and_counted():
    view = of(tail_view([150_000, -60_000]), [FIRST, UNREAD])
    found = tail.compute(view, NONE, {}).items[tail.ON_MARGIN]
    assert found["n"] == 1
    assert found["params"]["days_of_unknown_margin"] == 1


def test_the_margin_job_works_the_tail_out_beside_the_margin():
    assert RUN_KINDS["margin"] == (margin.NAME, tail.NAME)


def test_the_return_on_margin_is_left_to_the_margin_analysis():
    view = of(tail_view([150_000, -60_000]), [FIRST, SECOND])
    output = tail.compute(view, NONE, {})
    assert "tail.return_on_margin" not in output.items
    assert "tail.return_on_margin" not in tail.ANALYSIS.items
