import numpy as np
import pytest
from builders import daily_view, fixed_market, fixed_series, with_fills

from ssp_worker.analyses import breaks, conditioning, options
from ssp_worker.analyses.base import Seeded

MARKET = fixed_market()
NETS = fixed_series()["daily_pnl"][:63]
FIRST = MARKET[-63]["date"]
NONE = Seeded("1", np.random.default_rng(1))
HELD = {"capital": 5_000_000, "sessions": 248.0}


def run_view(market=MARKET, nets=NETS, start=FIRST):
    return with_fills(daily_view(nets, market=market, start=start, **HELD))


def test_a_63_session_run_has_garch_forecasts_and_terciles_from_its_first_day():
    tables = conditioning.compute(run_view(), NONE, {}).tables
    assert tables["conditioning_target"].column("date").to_pylist()[0] == FIRST
    terciles = tables["conditioning_terciles"]
    assert sum(terciles.column("days").to_pylist()) == len(NETS)


def test_no_day_before_the_run_s_first_is_reported():
    view = run_view()
    tables = conditioning.compute(view, NONE, {}).tables
    tables |= options.compute(view, NONE, {}).tables
    for name, table in tables.items():
        if "date" in table.column_names:
            assert min(table.column("date").to_pylist()) >= FIRST, name


def market_items(view):
    items = conditioning.compute(view, NONE, {}).items
    items |= options.compute(view, NONE, {}).items
    items |= breaks.compute(view, NONE, {}).items
    return items


MARKET_ITEMS = (
    "conditioning.low",
    "options.variance_premium_hold",
    "breaks.bocpd.underlying",
)


@pytest.mark.parametrize(("held", "warmed"), [(len(MARKET), 120), (93, 30)])
def test_each_market_item_says_how_many_sessions_warmed_it_up(held, warmed):
    items = market_items(run_view(MARKET[-held:]))
    for key in MARKET_ITEMS:
        assert items[key]["params"].get("warm_up_sessions") == warmed, key
    assert "warm_up_sessions" not in items["breaks.bocpd.pnl"]["params"]


def test_no_row_after_a_day_is_read_for_that_day_s_forecast():
    whole = conditioning.compute(run_view(), NONE, {}).tables.get("conditioning_target")
    cut = run_view(MARKET[:-10], NETS[:-10])
    shorter = conditioning.compute(cut, NONE, {}).tables.get("conditioning_target")
    assert whole is not None and shorter is not None
    size = shorter.num_rows
    assert shorter.to_pylist() == whole.to_pylist()[:size]
