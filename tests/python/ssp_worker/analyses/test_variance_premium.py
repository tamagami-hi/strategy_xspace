import math

import numpy as np
import pytest
from builders import daily_view, market_row, session_dates
from scipy.special import gammaln

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.options import LOOKBACK, compute

NONE = Seeded("1", np.random.default_rng(1))
SESSIONS = 248.0
SIGMA = 0.14
OVERNIGHT_SHARE = 0.3
DAYS = 2_000


def simulated(seed=11):
    rng = np.random.default_rng(seed)
    daily = SIGMA / math.sqrt(SESSIONS)
    overnight = rng.normal(0, daily * math.sqrt(OVERNIGHT_SHARE), DAYS)
    session = rng.normal(0, daily * math.sqrt(1 - OVERNIGHT_SHARE), DAYS)
    opens = 2_400_000 * np.exp(np.cumsum(overnight + session) - session)
    closes = opens * np.exp(session)
    rows = [
        market_row(
            when,
            int(round(close)),
            spot_open=int(round(opened)),
            atm_iv_open=SIGMA,
            realised_var_1s=float(moved**2),
        )
        for when, opened, close, moved in zip(
            session_dates(DAYS), opens, closes, session
        )
    ]
    return daily_view(
        [100],
        market=rows,
        start=rows[-1]["date"],
        held_from=rows[0]["date"],
        sessions=SESSIONS,
    )


def test_with_iv_at_the_true_volatility_the_premium_is_zero_within_its_error():
    found = compute(simulated(), NONE, {}).items["options.variance_premium"]
    error = SIGMA**2 * math.sqrt(2 / found["n"])
    assert abs(found["value"]) < 4 * error
    assert OVERNIGHT_SHARE * SIGMA**2 > 8 * error


def mean_root_of_chi_squared_over(k: int) -> float:
    return math.sqrt(2 / k) * math.exp(gammaln((k + 1) / 2) - gammaln(k / 2))


def test_the_realised_leg_carries_the_overnight_move_the_intraday_variance_misses():
    found = compute(simulated(), NONE, {}).items["options.iv_minus_realised"]
    shrunk = mean_root_of_chi_squared_over(LOOKBACK)
    expected = SIGMA * (1 - shrunk)
    error = SIGMA * math.sqrt(1 - shrunk**2) / math.sqrt(found["n"] / LOOKBACK)
    assert abs(found["value"] - expected) < 4 * error
    intraday = SIGMA * (1 - shrunk * math.sqrt(1 - OVERNIGHT_SHARE))
    assert intraday - expected > 8 * error


def priced_exactly(count=40, seed=5):
    rng = np.random.default_rng(seed)
    opens = np.round(2_400_000 * np.exp(np.cumsum(rng.normal(0, 0.01, count))))
    closes = np.round(opens * np.exp(rng.normal(0, 0.006, count)))
    after = np.log(opens[1:] / opens[:-1])
    prices = [*np.sqrt(SESSIONS * after**2), 0.15]
    return [
        market_row(
            when,
            int(close),
            spot_open=int(opened),
            atm_iv_open=float(iv),
        )
        for when, opened, close, iv in zip(session_dates(count), opens, closes, prices)
    ]


def view_of_rows(rows):
    start, held = rows[-1]["date"], rows[0]["date"]
    return daily_view(
        [100], market=rows, start=start, held_from=held, sessions=SESSIONS
    )


def test_iv_that_prices_the_next_open_to_open_exactly_has_no_premium_on_any_day():
    output = compute(view_of_rows(priced_exactly()), NONE, {})
    found = output.items["options.variance_premium"]
    assert found["n"] == 39
    assert abs(found["value"]) < 1e-15
    table = output.tables["options_iv_realised"].to_pylist()
    for row in table[:-1]:
        assert row["realised"] == pytest.approx(row["iv_open"], rel=1e-9)
    assert table[-1]["realised"] is None


def test_the_same_iv_paired_with_the_night_before_reads_a_premium():
    rows = priced_exactly()
    closes = np.array([row["spot_close"] for row in rows])
    before = np.log(closes[1:] / closes[:-1])
    iv = np.array([row["atm_iv_open"] for row in rows])
    old = (iv[1:] ** 2 - SESSIONS * before**2).mean()
    assert abs(old) > 0.005


def test_an_unknown_open_on_either_side_leaves_that_day_unknown():
    rows = priced_exactly()
    rows[10] = rows[10] | {"spot_open": None}
    found = compute(view_of_rows(rows), NONE, {}).items["options.variance_premium"]
    assert found["n"] == 37
