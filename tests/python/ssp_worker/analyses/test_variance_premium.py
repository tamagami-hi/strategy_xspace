import math

import numpy as np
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
    closes = 2_400_000 * np.exp(np.cumsum(overnight + session))
    rows = [
        market_row(
            when,
            int(round(close)),
            atm_iv_open=SIGMA,
            realised_var_1s=float(moved**2),
        )
        for when, close, moved in zip(session_dates(DAYS), closes, session)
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
